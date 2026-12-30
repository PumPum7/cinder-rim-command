//! Civilian casualties and displacement follow a world through changes of control.
use crate::content::WORLD_COUNT;
use crate::{Campaign, CampaignEvent, CommandError, Directive, World, WorldId, WorldKind};
use sim::Side;

#[cfg(test)]
mod tests;

pub const RELIEF_COST: u32 = 3;
const SIDES: [Side; 2] = [Side::League, Side::Synod];

// Opening civilian census, indexed by WorldId. Counts are independent of
// strategic output and military garrison.
const STARTING_POPULATIONS: [u32; WORLD_COUNT as usize] = [
    228_000, // Ombrel Sound
    104_000, // Low Vessary
    64_000,  // Kelpmarch
    3_800,   // Drumlin Shoals
    42_000,  // Ullow Deep
    14_500,  // Saltlick Moons
    81_000,  // Graving Reef
    6_200,   // Tessel Reach
    27_000,  // Ostrel
    210,     // Farrow Light
    740,     // Fen Carrow
    380,     // Saltern Nine
    11,      // Wick: eleven beacon keepers
    5_800,   // Parley Crossing
    34_000,  // Ledger
    2_400,   // Midden
    3_200,   // Orewater Shelf
    37,      // Quietus Bar
    2_800,   // Emberlow
    72_000,  // Brazenhythe
    660,     // Slagmoor
    116_000, // Cauterhal: 26,000 in the Stay Rows, plus the furnace city
    12_500,  // Korrowin
    8_100,   // Quenchwater
    2_200,   // Long Anneal
    78_000,  // Sootfall
    31_000,  // The Bellows
    211_000, // Hearthseat
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Civil {
    /// Civilian deaths since the beginning of the war.
    pub losses: u32,
    /// People still living in temporary shelters.
    pub displaced: u32,
    pub pressure: u32,
    /// One full orders phase to bring pressure back below 100.
    pub warned: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Homefront {
    worlds: [Civil; WORLD_COUNT as usize],
    exhaustion: [u32; 2],
    relief_turn: [u32; 2],
}

impl Homefront {
    /// Keep local grievances, but give a new government its own warning turn.
    pub(crate) fn handover(&mut self, at: WorldId) {
        self.worlds[at.0 as usize].warned = false;
    }

    pub(crate) fn encode(&self) -> String {
        let mut fields = self.exhaustion.to_vec();
        fields.extend(self.relief_turn);
        for w in self.worlds {
            fields.extend([w.losses, w.displaced, w.pressure]);
        }
        fields.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        let mut fields = text.split(',');
        let mut next = || fields.next().and_then(|s| s.parse::<u32>().ok()).ok_or("invalid homefront record");
        let mut h =
            Self { exhaustion: [next()?, next()?], relief_turn: [next()?, next()?], ..Self::default() };
        for w in &mut h.worlds {
            w.losses = next()?;
            w.displaced = next()?;
            w.pressure = next()?;
            w.warned = w.pressure == 100;
        }
        if fields.next().is_some() {
            return Err("long homefront record".into());
        }
        Ok(h)
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        if self.exhaustion.iter().any(|&v| v > 100) || self.relief_turn.iter().any(|&t| t > c.turn) {
            return Err("invalid exhaustion or relief turn");
        }
        // At most one ground engagement per world each turn, including pending turns.
        for (w, starting) in self.worlds.iter().zip(STARTING_POPULATIONS) {
            if w.pressure > 100
                || w.warned != (w.pressure == 100)
                || w.losses > c.turn.saturating_mul(80)
                || w.losses > starting
                || w.displaced > w.losses.saturating_mul(20)
                || w.displaced > starting.saturating_sub(w.losses)
                || (w.losses == starting && w.pressure != 0)
            {
                return Err("invalid civilian record");
            }
        }
        Ok(())
    }
}

impl Campaign {
    pub fn civil(&self, at: WorldId) -> Civil {
        self.homefront.worlds.get(at.0 as usize).copied().unwrap_or_default()
    }

    /// Surviving civilians, including those still displaced. Unknown worlds return zero.
    pub fn population(&self, at: WorldId) -> u32 {
        STARTING_POPULATIONS
            .get(at.0 as usize)
            .map_or(0, |&starting| starting.saturating_sub(self.civil(at).losses))
    }

    pub fn exhaustion(&self, side: Side) -> u32 {
        self.homefront.exhaustion[side as usize]
    }

    /// Only actual ground combat, never a withdrawal. Count each strike even at the
    /// damage cap or after an intervening repair. Both belligerents bear the cost.
    pub(crate) fn civilian_harm(&mut self, at: WorldId) {
        let i = at.0 as usize;
        let w = &self.worlds[i];
        let density = match w.kind {
            WorldKind::Ocean | WorldKind::Colony | WorldKind::Furnace => 4,
            WorldKind::Mine => 2,
            WorldKind::Relay | WorldKind::Ruin => 1,
        };
        let quiet = self.council.active == Some(Directive::SafePassage);
        let population = self.population(at);
        let killed = (density * (8 + 4 * w.damage) / if quiet { 2 } else { 1 }).min(population);
        let survivors = population - killed;
        let civil = &mut self.homefront.worlds[i];
        civil.losses += killed;
        // If losses leave fewer people than were sheltered, some of the dead were
        // already displaced. Only survivors not in shelters can be newly displaced.
        civil.displaced = civil.displaced.min(survivors);
        let displaced = (killed * 20).min(survivors - civil.displaced);
        civil.displaced += displaced;
        if survivors == 0 {
            civil.pressure = 0;
            civil.warned = false;
        }
        for side in SIDES {
            let fatigue = &mut self.homefront.exhaustion[side as usize];
            let before = *fatigue;
            *fatigue = (*fatigue + if quiet { 3 } else { 5 }).min(100);
            self.events.push(CampaignEvent::Bulletin {
                side,
                text: format!(
                    "{}: {killed} civilians lost, {displaced} displaced.{}",
                    w.name,
                    if before < 50 && *fatigue >= 50 { " War exhaustion fuels unrest." } else { "" }
                ),
            });
        }
    }

    fn relief_check(&self, side: Side, at: WorldId) -> Result<(), (CommandError, &'static str)> {
        use CommandError::*;
        let w = self.world(at).ok_or((UnknownId, "Unknown world"))?;
        if w.owner != Some(side) {
            return Err((NotYours, "Not under your command"));
        }
        if w.occupation.is_some() {
            return Err((UnderOccupation, "Drive out the occupying fleet first"));
        }
        if self.homefront.relief_turn[side as usize] == self.turn {
            return Err((NoSuchChoice, "Relief convoy dispatched this turn"));
        }
        let civil = self.civil(at);
        if self.population(at) == 0 {
            return Err((NothingToRebuild, "No surviving civilians"));
        }
        if civil.displaced == 0 && civil.pressure == 0 && !w.resisting() {
            return Err((NothingToRebuild, "No displacement, pressure or resistance"));
        }
        if self.materiel(side) < RELIEF_COST {
            return Err((NotEnoughMateriel, "Not enough materiel"));
        }
        Ok(())
    }

    fn player_relief(&self, at: WorldId) -> Result<Side, (CommandError, &'static str)> {
        self.orders_phase().map_err(|e| (e, "Only available during orders"))?;
        let side = self.player.ok_or((CommandError::NotYours, "No player command"))?;
        self.relief_check(side, at)?;
        Ok(side)
    }

    pub fn relief_blocked(&self, at: WorldId) -> Option<&'static str> {
        self.player_relief(at).err().map(|(_, reason)| reason)
    }

    pub fn relieve(&mut self, at: WorldId) -> Result<(), CommandError> {
        let side = self.player_relief(at).map_err(|(err, _)| err)?;
        self.send_relief(side, at);
        Ok(())
    }

    fn send_relief(&mut self, side: Side, at: WorldId) {
        let s = side as usize;
        let i = at.0 as usize;
        self.materiel[s] -= RELIEF_COST;
        self.homefront.relief_turn[s] = self.turn;
        self.homefront.exhaustion[s] = self.homefront.exhaustion[s].saturating_sub(6);
        let w = &mut self.worlds[i];
        w.allegiance = (w.allegiance + 12).min(100);
        let civil = &mut self.homefront.worlds[i];
        let returned = civil.displaced.min(600);
        civil.displaced -= returned;
        civil.pressure = civil.pressure.saturating_sub(45);
        civil.warned = false;
        self.events.push(CampaignEvent::Bulletin {
            side,
            text: format!("Relief at {}: {returned} resettled, pressure now {}.", w.name, civil.pressure),
        });
    }

    pub(crate) fn settle_homefront(&mut self) {
        for side in SIDES {
            let s = side as usize;
            if self.player != Some(side) {
                // Prioritise a warning; otherwise leave a reserve for the next levy.
                let target = self
                    .worlds
                    .iter()
                    .filter(|w| self.relief_check(side, w.id).is_ok())
                    .filter(|w| {
                        let c = self.civil(w.id);
                        c.warned || (self.materiel[s] >= RELIEF_COST + 4 && c.pressure >= 60)
                    })
                    .max_by_key(|w| (self.civil(w.id).pressure, w.output))
                    .map(|w| w.id);
                if let Some(at) = target {
                    self.send_relief(side, at);
                }
            }
            let network = self.supply_network(side);
            let fatigue = self.exhaustion(side);
            let mut camps = 0;
            for w in self.worlds.iter_mut().filter(|w| w.owner == Some(side)) {
                let i = w.id.0 as usize;
                let civil = &mut self.homefront.worlds[i];
                if civil.losses == STARTING_POPULATIONS[i] {
                    continue;
                }
                // The occupant blocks relief. Never resolve a warning against a new
                // administration before it has had a chance to respond.
                if w.occupation.is_some() {
                    civil.pressure = civil.pressure.min(99);
                    civil.warned = false;
                    continue;
                }
                if let Some(text) = civil.settle(w, network[i], fatigue) {
                    self.events.push(CampaignEvent::Bulletin { side, text });
                }
                camps += u32::from(civil.displaced >= 400);
            }
            // Quiet turns ease fatigue. Two or more large camps prevent recovery.
            self.homefront.exhaustion[s] = fatigue.saturating_sub(2u32.saturating_sub(camps));
        }
    }
}

impl Civil {
    fn settle(&mut self, w: &mut World, supplied: bool, fatigue: u32) -> Option<String> {
        let staffed = !w.garrison.is_empty();
        let mut change = if w.resisting() { 12 } else { -5 };
        change += 4 * w.damage as i32;
        if self.displaced > 0 {
            change += if self.displaced >= 400 { 9 } else { 4 };
        }
        if w.resisting() || self.displaced > 0 || w.damage > 0 {
            change += if supplied { -5 } else { 5 };
            change += match fatigue {
                80.. => 8,
                50.. => 4,
                _ => 0,
            };
        }
        if staffed {
            change -= 8;
        }
        let before = self.pressure;
        self.pressure = (before as i32 + change).clamp(0, 100) as u32;
        let rising = self.warned && self.pressure == 100;
        self.warned = self.pressure == 100;
        if rising {
            // Local councils seize the works. Delay, don't destroy, paid builds;
            // supply and build timers both tick immediately after this phase.
            w.unrest = w.unrest.max(3);
            w.fortified = false;
            for b in &mut w.building {
                b.turns_left = b.turns_left.saturating_add(1);
            }
            self.warned = false;
            self.pressure = 0;
            return Some(format!(
                "Uprising at {}! Output halted for 3 turns, forts lost, builds delayed.",
                w.name
            ));
        }
        if supplied && w.unrest == 0 && w.wrecked == 0 {
            self.displaced = self.displaced.saturating_sub(if staffed { 200 } else { 100 });
        }
        if self.warned {
            Some(format!("{}: uprising next turn unless pressure falls. Send relief now.", w.name))
        } else if before < 60 && self.pressure >= 60 {
            Some(format!("{}: pressure at {}. Garrison, rebuild or send relief.", w.name, self.pressure))
        } else {
            None
        }
    }
}
