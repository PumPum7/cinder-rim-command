use crate::content;
use crate::rules::*;
use crate::types::*;
use sim::rng::Rng;
use sim::{Side, SquadId, Traits, UnitKind};

/// A whole campaign. The same seed, commands and battle results give the same campaign.
#[derive(Clone, Debug, PartialEq)]
pub struct Campaign {
    pub(crate) seed: u64,
    pub(crate) player: Option<Side>,
    pub(crate) difficulty: Difficulty,
    pub(crate) turn: u32,
    pub(crate) phase: Phase,
    /// League, Synod.
    pub(crate) materiel: [u32; 2],
    /// Turns the enemy has held each side's capital.
    pub(crate) capital_lost: [u32; 2],
    pub(crate) next_squad: u32,
    /// Squads ever raised by side and kind, for their names.
    pub(crate) raised: [[u32; UnitKind::ALL.len()]; 2],
    pub(crate) next_fleet: u32,
    pub(crate) next_battle: u32,
    pub(crate) worlds: Vec<World>,
    pub(crate) lanes: Vec<Lane>,
    pub(crate) fleets: Vec<Fleet>,
    pub(crate) officers: Vec<Officer>,
    /// Sorted by both ids.
    pub(crate) relationships: Vec<Relationship>,
    pub(crate) pending: Vec<PendingBattle>,
    pub(crate) dilemmas: Vec<Dilemma>,
    pub(crate) next_dilemma: u32,
    /// League, Synod: from -2 to 2, how they are known to treat the beaten.
    pub(crate) mercy: [i8; 2],
    /// Turn from which short rations may come up again.
    pub(crate) rations_from: [u32; 2],
    pub(crate) industry: crate::industry::Industry,
    pub(crate) intelligence: crate::intelligence::Intelligence,
    pub(crate) stories: crate::stories::Stories,
    pub(crate) council: crate::council::Council,
    pub(crate) theatre: crate::theatre::Theatre,
    pub(crate) orbit: crate::orbit::Orbit,
    pub(crate) compact: crate::compact::Compact,
    pub(crate) homefront: crate::homefront::Homefront,
    pub(crate) events: Vec<CampaignEvent>,
}

/// What a random draw is for. Draws depend only on the seed, turn, purpose and id, so a
/// loaded game continues exactly as the original would.
#[derive(Clone, Copy)]
pub(crate) enum Draw {
    Battle,
    Meeting,
    Wounds,
    Officer,
    Forecast,
    Bond,
    Quarrel,
    Captivity,
}

impl Campaign {
    /// Sides other than `player` plan their own turns; with `None` both do.
    pub fn new(seed: u64, player: Option<Side>) -> Self {
        let worlds: Vec<World> = content::worlds()
            .into_iter()
            .enumerate()
            .map(|(i, w)| {
                let id = WorldId(i as u32);
                World {
                    id,
                    name: w.name.into(),
                    kind: w.kind,
                    pos: w.pos,
                    owner: w.owner,
                    output: w.output,
                    yard: w.yard,
                    capital_of: match id {
                        content::LEAGUE_CAPITAL => Some(Side::League),
                        content::SYNOD_CAPITAL => Some(Side::Synod),
                        _ => None,
                    },
                    garrison: vec![],
                    building: vec![],
                    unrest: 0,
                    occupation: None,
                    wrecked: 0,
                    damage: 0,
                    allegiance: if w.owner.is_some() { STARTING_ALLEGIANCE } else { 0 },
                    fortified: false,
                    project_turn: 0,
                }
            })
            .collect();
        let mut c = Self {
            seed,
            player,
            difficulty: Difficulty::default(),
            turn: 1,
            phase: Phase::Orders,
            materiel: [STARTING_MATERIEL; 2],
            capital_lost: [0; 2],
            next_squad: 1,
            raised: [[0; UnitKind::ALL.len()]; 2],
            next_fleet: 1,
            next_battle: 1,
            worlds,
            lanes: content::lanes(),
            fleets: vec![],
            officers: vec![],
            relationships: vec![],
            pending: vec![],
            dilemmas: vec![],
            next_dilemma: 1,
            mercy: [0; 2],
            rations_from: [1; 2],
            industry: Default::default(),
            intelligence: Default::default(),
            stories: Default::default(),
            council: Default::default(),
            theatre: Default::default(),
            orbit: Default::default(),
            compact: Default::default(),
            homefront: Default::default(),
            events: vec![],
        };
        for side in [Side::League, Side::Synod] {
            for (at, kinds) in content::fleets(side) {
                let at = if side == Side::League { at } else { content::WORLD_COUNT - 1 - at };
                c.add_fleet(side, WorldId(at), vec![]);
                for &kind in kinds {
                    let squad = c.new_squad(side, kind);
                    c.fleets.last_mut().expect("just added").squads.push(squad);
                }
            }
            for (at, kind) in content::garrisons() {
                let at = if side == Side::League { at } else { content::WORLD_COUNT - 1 - at };
                let squad = c.new_squad(side, kind);
                c.worlds[at as usize].garrison.push(squad);
            }
        }
        c.events.clear();
        c
    }

    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }
    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.difficulty = difficulty;
    }
    pub fn turn(&self) -> u32 {
        self.turn
    }
    pub fn player(&self) -> Option<Side> {
        self.player
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn materiel(&self, side: Side) -> u32 {
        self.materiel[side as usize]
    }
    /// Indexed by id.
    pub fn worlds(&self) -> &[World] {
        &self.worlds
    }
    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }
    /// Sorted by id.
    pub fn fleets(&self) -> &[Fleet] {
        &self.fleets
    }
    /// Indexed by id. Includes the dead.
    pub fn officers(&self) -> &[Officer] {
        &self.officers
    }
    pub fn world(&self, id: WorldId) -> Option<&World> {
        self.worlds.get(id.0 as usize)
    }
    pub fn fleet(&self, id: FleetId) -> Option<&Fleet> {
        self.fleets.iter().find(|f| f.id == id)
    }
    pub fn officer(&self, id: OfficerId) -> Option<&Officer> {
        self.officers.get(id.0 as usize)
    }
    /// Every squad in play: fleets first, then garrisons.
    pub fn squads(&self) -> impl Iterator<Item = &Squad> {
        self.fleets.iter().flat_map(|f| &f.squads).chain(self.worlds.iter().flat_map(|w| &w.garrison))
    }
    /// The most experienced officer aboard.
    pub fn commander(&self, fleet: &Fleet) -> Option<&Officer> {
        fleet
            .squads
            .iter()
            .filter_map(|s| self.officer(s.officer?))
            .max_by_key(|o| (o.experience, std::cmp::Reverse(o.id)))
    }
    pub fn pending_battles(&self) -> &[PendingBattle] {
        &self.pending
    }
    /// Everything since the last call. Not part of a save.
    pub fn drain_events(&mut self) -> Vec<CampaignEvent> {
        std::mem::take(&mut self.events)
    }

    /// Sorted by id.
    pub fn neighbours(&self, id: WorldId) -> Vec<WorldId> {
        let mut out: Vec<_> = self
            .lanes
            .iter()
            .filter_map(|l| if l.a == id { Some(l.b) } else if l.b == id { Some(l.a) } else { None })
            .collect();
        out.sort();
        out
    }

    /// The route a fleet of `side` would take, without `from`. Prefers worlds `side` owns
    /// when the detour is short.
    pub fn route(&self, side: Side, from: WorldId, to: WorldId) -> Option<Vec<WorldId>> {
        self.world(from)?;
        self.world(to)?;
        let n = self.worlds.len();
        let mut cost = vec![u32::MAX; n];
        let mut previous = vec![None; n];
        let mut open = vec![true; n];
        cost[from.0 as usize] = 0;
        while let Some(at) =
            (0..n).filter(|&i| open[i] && cost[i] < u32::MAX).min_by_key(|&i| (cost[i], i))
        {
            open[at] = false;
            for next in self.neighbours(WorldId(at as u32)) {
                let i = next.0 as usize;
                let step = if self.worlds[i].owner == Some(side) { 2 } else { 3 };
                if cost[at] + step < cost[i] {
                    cost[i] = cost[at] + step;
                    previous[i] = Some(WorldId(at as u32));
                }
            }
        }
        let mut path = vec![];
        let mut at = to;
        while at != from {
            path.push(at);
            at = previous[at.0 as usize]?;
        }
        path.reverse();
        Some(path)
    }

    /// Own worlds and fleets see everything up to one lane away.
    pub fn sees(&self, side: Side, id: WorldId) -> bool {
        let watched = |w: WorldId| {
            self.world(w).is_some_and(|w| w.owner == Some(side))
                || self.fleets.iter().any(|f| f.side == side && f.at == w)
        };
        watched(id) || self.neighbours(id).into_iter().any(watched)
    }

    /// Worlds connected to the capital through own unoccupied worlds, by world id. While the
    /// capital is lost, muster yards take its place.
    pub fn supply_network(&self, side: Side) -> Vec<bool> {
        let mut inside = vec![false; self.worlds.len()];
        let owned = |w: &World| w.owner == Some(side);
        let open = |w: &World| owned(w) && w.occupation.is_none();
        let mut queue: Vec<WorldId> =
            self.worlds.iter().filter(|w| owned(w) && w.capital_of == Some(side)).map(|w| w.id).collect();
        if queue.is_empty() {
            queue = self.worlds.iter().filter(|w| owned(w) && w.yard_works()).map(|w| w.id).collect();
        }
        while let Some(id) = queue.pop() {
            if std::mem::replace(&mut inside[id.0 as usize], true) {
                continue;
            }
            queue.extend(
                self.neighbours(id)
                    .into_iter()
                    .filter(|n| open(&self.worlds[n.0 as usize]) && !inside[n.0 as usize]),
            );
        }
        inside
    }

    /// Fleets draw supply on or next to the network.
    pub fn in_supply(&self, side: Side, at: WorldId) -> bool {
        let network = self.supply_network(side);
        std::iter::once(at).chain(self.neighbours(at)).any(|w| network.get(w.0 as usize) == Some(&true))
    }

    /// Materiel per turn before upkeep.
    pub fn output(&self, side: Side) -> u32 {
        let network = self.supply_network(side);
        self.worlds.iter().filter(|w| network[w.id.0 as usize]).map(World::local_output).sum()
    }
    pub fn upkeep(&self, side: Side) -> u32 {
        self.squads().filter(|s| s.side == side).map(|s| upkeep(side, s.kind)).sum()
    }

    // Commands

    pub(crate) fn orders_phase(&self) -> Result<(), CommandError> {
        if self.phase == Phase::Orders { Ok(()) } else { Err(CommandError::WrongPhase) }
    }

    pub fn order_fleet(&mut self, side: Side, id: FleetId, order: FleetOrder) -> Result<(), CommandError> {
        self.orders_phase()?;
        let fleet = self.fleet(id).ok_or(CommandError::UnknownId)?;
        if fleet.side != side {
            return Err(CommandError::NotYours);
        }
        let order = match order {
            FleetOrder::Move(to) if to == fleet.at => FleetOrder::Hold,
            FleetOrder::Move(to) => {
                self.route(side, fleet.at, to).ok_or(CommandError::NoRoute)?;
                order
            }
            _ => order,
        };
        self.cancel_feint(side, id);
        self.fleets.iter_mut().filter(|f| f.id == id).for_each(|f| f.order = order);
        Ok(())
    }

    /// Starts raising a squad. It joins the garrison when ready.
    pub fn raise_squad(&mut self, side: Side, at: WorldId, kind: UnitKind) -> Result<(), CommandError> {
        self.orders_phase()?;
        let (cost, turns_left) = build_cost(side, kind);
        let funds = self.materiel[side as usize];
        let world = self.worlds.get_mut(at.0 as usize).ok_or(CommandError::UnknownId)?;
        if world.owner != Some(side) {
            return Err(CommandError::NotYours);
        }
        if !world.yard_works() {
            return Err(CommandError::NoYard);
        }
        if world.building.len() >= MAX_BUILDS || world.garrison.len() + world.building.len() >= MAX_GARRISON {
            return Err(CommandError::QueueFull);
        }
        if funds < cost {
            return Err(CommandError::NotEnoughMateriel);
        }
        world.building.push(Build { kind, turns_left });
        self.materiel[side as usize] -= cost;
        Ok(())
    }

    /// Moves a squad between fleets and the garrison of the same world.
    /// A fleet that loses its last squad is disbanded.
    pub fn transfer(&mut self, side: Side, squad: SquadId, to: Station) -> Result<(), CommandError> {
        self.orders_phase()?;
        let found = self.squads().find(|s| s.id == squad).ok_or(CommandError::UnknownId)?;
        if found.side != side {
            return Err(CommandError::NotYours);
        }
        let from = self.station(squad).ok_or(CommandError::UnknownId)?;
        if from == to {
            return Ok(());
        }
        let (at, full) = match to {
            Station::Fleet(id) => {
                let f = self.fleet(id).ok_or(CommandError::UnknownId)?;
                if f.side != side {
                    return Err(CommandError::NotYours);
                }
                (f.at, f.squads.len() >= MAX_FLEET_SQUADS)
            }
            Station::World(id) => {
                let w = self.world(id).ok_or(CommandError::UnknownId)?;
                if w.owner != Some(side) {
                    return Err(CommandError::NotYours);
                }
                (id, w.garrison.len() + w.building.len() >= MAX_GARRISON)
            }
        };
        if self.place(from) != Some(at) {
            return Err(CommandError::NotTogether);
        }
        if full {
            return Err(CommandError::FleetFull);
        }
        let moved = self.take_squad(squad).ok_or(CommandError::UnknownId)?;
        match to {
            Station::Fleet(id) => {
                self.fleets.iter_mut().find(|f| f.id == id).ok_or(CommandError::UnknownId)?.squads.push(moved)
            }
            Station::World(id) => self.worlds[id.0 as usize].garrison.push(moved),
        }
        self.fleets.retain(|f| !f.squads.is_empty());
        // A disbanded fleet cannot draw rations or be referenced by a saved offer.
        if let Station::Fleet(id) = from && self.fleet(id).is_none() {
            self.dilemmas.retain(|d| !matches!(d.situation,
                CampaignSituation::ShortRations { fleet, other } if fleet == id || other == id
            ));
        }
        Ok(())
    }

    /// Forms a fleet from squads in the garrison of `at`.
    pub fn form_fleet(&mut self, side: Side, at: WorldId, squads: &[SquadId]) -> Result<FleetId, CommandError> {
        self.orders_phase()?;
        let world = self.world(at).ok_or(CommandError::UnknownId)?;
        if world.owner != Some(side) {
            return Err(CommandError::NotYours);
        }
        if squads.is_empty() || squads.iter().any(|id| !world.garrison.iter().any(|s| s.id == *id)) {
            return Err(CommandError::UnknownId);
        }
        if squads.len() > MAX_FLEET_SQUADS {
            return Err(CommandError::FleetFull);
        }
        if self.fleets.iter().filter(|f| f.side == side).count() >= MAX_FLEETS {
            return Err(CommandError::TooManyFleets);
        }
        let taken = squads.iter().filter_map(|id| self.take_squad(*id)).collect();
        Ok(self.add_fleet(side, at, taken))
    }

    /// Where a squad is.
    pub fn station(&self, squad: SquadId) -> Option<Station> {
        let has = |squads: &[Squad]| squads.iter().any(|s| s.id == squad);
        self.fleets
            .iter()
            .find(|f| has(&f.squads))
            .map(|f| Station::Fleet(f.id))
            .or_else(|| self.worlds.iter().find(|w| has(&w.garrison)).map(|w| Station::World(w.id)))
    }

    // Helpers

    pub(crate) fn place(&self, station: Station) -> Option<WorldId> {
        match station {
            Station::World(id) => Some(id),
            Station::Fleet(id) => self.fleet(id).map(|f| f.at),
        }
    }

    fn take_squad(&mut self, id: SquadId) -> Option<Squad> {
        let lists = self
            .fleets
            .iter_mut()
            .map(|f| &mut f.squads)
            .chain(self.worlds.iter_mut().map(|w| &mut w.garrison));
        for list in lists {
            if let Some(i) = list.iter().position(|s| s.id == id) {
                return Some(list.remove(i));
            }
        }
        None
    }

    pub(crate) fn add_fleet(&mut self, side: Side, at: WorldId, squads: Vec<Squad>) -> FleetId {
        let id = FleetId(self.next_fleet);
        self.next_fleet += 1;
        let names = content::fleet_names(side);
        // At most MAX_FLEETS exist, so one of the names is free.
        let name = names
            .iter()
            .find(|n| !self.fleets.iter().any(|f| f.name == **n))
            .map_or_else(|| format!("Fleet {}", id.0), |n| n.to_string());
        self.fleets.push(Fleet { id, side, name, at, order: FleetOrder::Hold, squads, supply: MAX_SUPPLY, hungry: 0, stalled: false });
        id
    }

    /// Place the squad before raising the next one, or both get the same officer.
    pub(crate) fn new_squad(&mut self, side: Side, kind: UnitKind) -> Squad {
        let id = SquadId(self.next_squad);
        self.next_squad += 1;
        let officer = Some(self.assign_officer(side, kind));
        let soldiers = sim::data::stats(side, kind).soldiers;
        let n = &mut self.raised[side as usize][kind as usize];
        *n += 1;
        let name = content::squad_name(side, kind, *n);
        Squad { id, side, kind, name, soldiers, condition: 1.0, experience: 0, officer, shaken: false }
    }

    /// The most experienced reserve officer of the right branch, a named newcomer, or a
    /// replacement from the ranks.
    pub(crate) fn assign_officer(&mut self, side: Side, kind: UnitKind) -> OfficerId {
        let reserve = self
            .officers
            .iter()
            .filter(|o| o.side == side && o.branch == kind && o.status == OfficerStatus::Active)
            .filter(|o| !self.squads().any(|s| s.officer == Some(o.id)))
            .max_by_key(|o| (o.experience, std::cmp::Reverse(o.id)))
            .map(|o| o.id);
        if let Some(id) = reserve {
            return id;
        }
        let id = OfficerId(self.officers.len() as u32);
        let newcomer = content::officers(side)
            .into_iter()
            .find(|new| new.branch == kind && !self.officers.iter().any(|o| o.name == new.name));
        let (title, name, traits) = match newcomer {
            Some(o) => (o.title, o.name, o.traits),
            None => {
                let mut rng = self.draw(Draw::Officer, id.0);
                let mut value = || 0.25 + 0.5 * rng.unit();
                let traits =
                    Traits { aggression: value(), caution: value(), loyalty: value(), cunning: value() };
                let (title, name) = content::replacement(side, id.0);
                (title, name, traits)
            }
        };
        let status = OfficerStatus::Active;
        self.officers.push(Officer {
            id,
            side,
            title: title.into(),
            name,
            branch: kind,
            traits,
            experience: 0,
            status,
            origin: traits,
            raised_at: None,
            marks: vec![],
            history: vec![],
            defiant: false,
        });
        self.remember(id, Deed::Commissioned, None, None);
        self.tie_to_past(id);
        self.events.push(CampaignEvent::OfficerCommissioned { officer: id });
        id
    }

    pub(crate) fn draw(&self, purpose: Draw, id: u32) -> Rng {
        let mut mix = Rng::new(self.seed ^ ((self.turn as u64) << 40 | (purpose as u64) << 32 | id as u64));
        Rng::new(mix.next_u64())
    }
}

pub(crate) fn capital(side: Side) -> WorldId {
    match side {
        Side::League => content::LEAGUE_CAPITAL,
        Side::Synod => content::SYNOD_CAPITAL,
    }
}
