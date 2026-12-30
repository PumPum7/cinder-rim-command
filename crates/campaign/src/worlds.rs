//! Local conditions persist through conquest. Network access, a permanent garrison and
//! paid works are different ways to keep a contested world productive.
use crate::campaign::Campaign;
use crate::rules::*;
use crate::types::*;
use sim::Side;

impl Project {
    pub fn cost(self) -> u32 {
        match self {
            Self::Fortify => FORT_COST,
            Self::Rebuild => REBUILD_COST,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Fortify => "+1 turn to capture, +5% defence accuracy, -10 allegiance",
            Self::Rebuild => "-2 damage, +20 allegiance, -1 unrest turn. Restore cover",
        }
    }
}

impl World {
    pub fn occupation_duration(&self) -> u32 {
        if self.owner.is_none() {
            OCCUPY_NEUTRAL
        } else {
            let base = if self.capital_of.is_some() { OCCUPY_CAPITAL } else { OCCUPY_OWNED };
            base + u32::from(self.fortified)
        }
    }

    pub fn resisting(&self) -> bool {
        self.owner.is_some() && self.allegiance < RESISTANCE_BELOW
    }

    /// Current yield before supply connectivity. Damage and resistance don't stack.
    pub fn local_output(&self) -> u32 {
        if self.owner.is_none() || self.unrest > 0 || self.wrecked > 0 || self.occupation.is_some() {
            return 0;
        }
        self.output
            .saturating_sub(u32::from(self.damage >= 2 || self.resisting()))
    }

    pub fn specialty(&self) -> &'static str {
        match self.kind {
            WorldKind::Ocean => "Harbour crews",
            WorldKind::Furnace => "Forge crews",
            WorldKind::Mine => "Works gangs",
            WorldKind::Ruin => "Salvage crews",
            WorldKind::Colony => "Town councils",
            WorldKind::Relay => "News exchange",
        }
    }

    pub fn specialty_hint(&self) -> &'static str {
        match self.kind {
            WorldKind::Ocean | WorldKind::Furnace => "+2 extra allegiance per supplied turn with a garrison",
            WorldKind::Mine | WorldKind::Ruin => "Supplied garrisons repair damage every second turn instead of fourth",
            WorldKind::Colony | WorldKind::Relay => "+2 extra allegiance per supplied turn",
        }
    }

    pub(crate) fn fought_over(&mut self) {
        self.damage = (self.damage + 1).min(MAX_DAMAGE);
        self.allegiance = self.allegiance.saturating_sub(10);
    }

    /// After income, before unrest ticks down. Only a permanent garrison keeps the local
    /// works running; a passing fleet doesn't count. Repairs use the campaign calendar.
    pub(crate) fn settle_population(&mut self, turn: u32, connected: bool) {
        if self.occupation.is_some() || self.unrest > 0 || self.wrecked > 0 {
            return;
        }
        let staffed = !self.garrison.is_empty();
        if !connected {
            if !staffed {
                self.allegiance = self.allegiance.saturating_sub(2);
            }
            return;
        }
        let extra = match self.kind {
            WorldKind::Ocean | WorldKind::Furnace if staffed => 2,
            WorldKind::Colony | WorldKind::Relay => 2,
            _ => 0,
        };
        self.allegiance = (self.allegiance + 3 + 2 * u32::from(staffed) + extra).min(100);
        let interval = if matches!(self.kind, WorldKind::Mine | WorldKind::Ruin) {
            2
        } else {
            4
        };
        if staffed && turn.is_multiple_of(interval) {
            self.damage = self.damage.saturating_sub(1);
        }
    }
}

impl Campaign {
    pub fn world_output(&self, at: WorldId) -> u32 {
        let Some(world) = self.world(at) else { return 0 };
        let Some(owner) = world.owner else { return 0 };
        if self.supply_network(owner)[at.0 as usize] {
            world.local_output()
        } else {
            0
        }
    }

    /// Projects and industrial works share one local crew, even off the supply network.
    pub(crate) fn local_labour(&self, side: Side, at: WorldId) -> Result<&World, CommandError> {
        self.orders_phase()?;
        let w = self.world(at).ok_or(CommandError::UnknownId)?;
        if w.owner != Some(side) {
            return Err(CommandError::NotYours);
        }
        if w.occupation.is_some() {
            return Err(CommandError::UnderOccupation);
        }
        if w.project_turn == self.turn {
            return Err(CommandError::ProjectDone);
        }
        Ok(w)
    }

    pub fn can_project(&self, side: Side, at: WorldId, project: Project) -> Result<(), CommandError> {
        let w = self.local_labour(side, at)?;
        match project {
            Project::Fortify if w.fortified => return Err(CommandError::AlreadyFortified),
            Project::Rebuild if w.damage == 0 && w.unrest == 0 && !w.on_strike() && !self.has_ruins(at) => {
                return Err(CommandError::NothingToRebuild);
            }
            _ => {}
        }
        if self.materiel(side) < project.cost() {
            return Err(CommandError::NotEnoughMateriel);
        }
        Ok(())
    }

    pub fn project(&mut self, side: Side, at: WorldId, project: Project) -> Result<(), CommandError> {
        self.can_project(side, at, project)?;
        self.materiel[side as usize] -= project.cost();
        let w = &mut self.worlds[at.0 as usize];
        w.project_turn = self.turn;
        match project {
            Project::Fortify => {
                w.fortified = true;
                w.allegiance = w.allegiance.saturating_sub(10);
            }
            Project::Rebuild => {
                w.damage = w.damage.saturating_sub(2);
                w.allegiance = (w.allegiance + 20).min(100);
                w.unrest = w.unrest.saturating_sub(1);
                self.repair_battlefield(at);
            }
        }
        self.events.push(CampaignEvent::ProjectCompleted {
            side,
            world: at,
            project,
        });
        Ok(())
    }

    /// Repair at most one productive world, keeping enough in hand for a line squad.
    pub(crate) fn maintain_worlds(&mut self, side: Side) {
        if self.materiel(side) < REBUILD_COST + build_cost(side, sim::UnitKind::Line).0 {
            return;
        }
        let network = self.supply_network(side);
        let target = self
            .worlds
            .iter()
            .filter(|w| network[w.id.0 as usize] && w.damage >= 2 && w.wrecked == 0)
            .filter(|w| self.can_project(side, w.id, Project::Rebuild).is_ok())
            .max_by_key(|w| (w.output, w.damage, std::cmp::Reverse(w.id)))
            .map(|w| w.id);
        if let Some(at) = target {
            self.project(side, at, Project::Rebuild).expect("checked project");
        }
    }
}
