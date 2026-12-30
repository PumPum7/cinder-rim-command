//! Warships, their lasting damage, and the clashes fleets settle before anyone lands.
//! A save keeps only the initial conditions of a clash; `clash` rebuilds the rest.
use crate::*;
use sim::{Side, rng::Rng};
use std::collections::BTreeMap;

mod clash;
mod codec;
mod pose;
#[cfg(test)]
mod tests;

pub use pose::ShipPose;

/// Ships in every fleet, in this order.
const ROSTER: [ShipClass; 6] = [
    ShipClass::Flagship, ShipClass::Frigate, ShipClass::Frigate,
    ShipClass::Escort, ShipClass::Fighters, ShipClass::Bombers,
];
/// Fleets a side can bring into one clash. The rest stay in reserve, unharmed.
const LINE_FLEETS: usize = 3;
/// Clashes the Synod remembers when it judges the League's habits.
const MEMORY: usize = 4;
/// Percent of a ship's full hull repaired per turn.
const YARD_REPAIR: u32 = 25;
const FIELD_REPAIR: u32 = 10;
/// Percent of full hull a newly formed fleet starts with, so that splitting off a new
/// fleet is no substitute for repairs.
const COMMISSIONED: u32 = 60;
const SIDES: [Side; 2] = [Side::League, Side::Synod];

type Hulls = [u16; ROSTER.len()];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stance {
    #[default]
    Line,
    Press,
    Screen,
    Standoff,
}

impl Stance {
    pub const ALL: [Stance; 4] = [Self::Line, Self::Press, Self::Screen, Self::Standoff];

    pub fn label(self) -> &'static str {
        match self {
            Self::Line => "Hold the line",
            Self::Press => "Press",
            Self::Screen => "Screen",
            Self::Standoff => "Stand off",
        }
    }
    pub fn summary(self) -> &'static str {
        match self {
            Self::Line => "Steady fire at every range. No strength, no weakness.",
            Self::Press => "Close fast, hit hard and board cripples. Takes more damage. Beats Stand off.",
            Self::Screen => "Escorts forward. Takes less damage and stops more torpedoes, but deals less. Beats Press.",
            Self::Standoff => "Strongest at long range, weaker close in. Damaged ships leave early. Beats Screen.",
        }
    }
    pub fn beats(self) -> Option<Stance> {
        match self {
            Self::Line => None,
            Self::Press => Some(Self::Standoff),
            Self::Screen => Some(Self::Press),
            Self::Standoff => Some(Self::Screen),
        }
    }
    fn countered_by(self) -> Option<Stance> {
        Self::ALL.into_iter().find(|s| s.beats() == Some(self))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipClass {
    Flagship,
    Frigate,
    Escort,
    Fighters,
    Bombers,
}

impl ShipClass {
    pub fn label(self) -> &'static str {
        match self {
            Self::Flagship => "Flagship",
            Self::Frigate => "Frigate",
            Self::Escort => "Escort",
            Self::Fighters => "Fighter wing",
            Self::Bombers => "Bomber wing",
        }
    }
    /// Synod hulls are heavier, but their guns load slower.
    pub fn hull(self, side: Side) -> u16 {
        let hull = match self {
            Self::Flagship => 480,
            Self::Frigate => 220,
            Self::Escort => 160,
            Self::Fighters | Self::Bombers => 90,
        };
        match side {
            Side::League => hull,
            Side::Synod => hull + hull / 10,
        }
    }
    /// A wing of small craft, not a ship.
    pub fn is_wing(self) -> bool {
        matches!(self, Self::Fighters | Self::Bombers)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ship {
    pub class: ShipClass,
    pub name: String,
    /// 0 is lost; a muster yard builds a replacement.
    pub hull: u16,
    pub max: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipRepair {
    /// Fast, and replaces lost ships.
    Yard,
    /// Slow, and only ships still in service.
    Field,
    None,
}

/// All times are milliseconds from the start of the replay.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitReport {
    pub battle: BattleId,
    pub site: Site,
    pub turn: u32,
    /// League, Synod.
    pub stances: [Stance; 2],
    /// League first.
    pub fleets: Vec<OrbitFleet>,
    pub ships: Vec<OrbitShip>,
    /// Sorted by `at`.
    pub strikes: Vec<Strike>,
    pub moments: Vec<Moment>,
    pub duration: u32,
    /// `None` is contested: neither side is denied orbital fire.
    pub control: Option<Side>,
    seed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrbitFleet {
    pub id: FleetId,
    pub side: Side,
    pub name: String,
    pub admiral: Option<OfficerId>,
    pub admiral_name: String,
    /// Percent.
    aggression: u8,
    caution: u8,
    cunning: u8,
    rank: u8,
    supplied: bool,
    hulls: Hulls,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrbitShip {
    pub fleet: FleetId,
    pub side: Side,
    pub class: ShipClass,
    pub name: String,
    pub max: u16,
    pub before: u16,
    /// Includes spares taken from captured ships, so it can exceed the last `hull_at`.
    pub after: u16,
    pub fate: ShipFate,
    /// When it left the fight.
    pub left: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipFate {
    Fighting,
    Withdrew,
    /// Only flagships: out of the fight, but towed home.
    Crippled,
    Destroyed,
    Captured,
    /// Lost before this clash and not yet replaced.
    Absent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrikeKind {
    Lance,
    Broadside,
    Flak,
    Guns,
    Torpedo,
    Boarding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Impact {
    Miss,
    Hit,
    /// Escorts shot the torpedoes down.
    Intercepted,
    Crippled,
    Destroyed,
    Captured,
    /// The boarders were thrown back.
    Repelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strike {
    pub at: u32,
    pub impact: u32,
    pub kind: StrikeKind,
    /// Indexes into `OrbitReport::ships`.
    pub from: usize,
    pub to: usize,
    pub shots: u8,
    /// What the hull actually lost.
    pub damage: u16,
    pub result: Impact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    pub at: u32,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbitStage {
    Approach,
    Exchange,
    Melee,
    Breakoff,
}

impl OrbitStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Approach => "Approach",
            Self::Exchange => "Long-range exchange",
            Self::Melee => "Close action",
            Self::Breakoff => "Breaking off",
        }
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::League => "League",
        Side::Synod => "Synod",
    }
}

impl OrbitReport {
    /// Destroyed and captured.
    pub fn losses(&self, side: Side) -> usize {
        self.ships.iter()
            .filter(|s| s.side == side && matches!(s.fate, ShipFate::Destroyed | ShipFate::Captured))
            .count()
    }

    pub fn hull_at(&self, ship: usize, ms: f32) -> u16 {
        let Some(s) = self.ships.get(ship) else { return 0 };
        let lost: u16 = self.strikes.iter().filter(|k| k.to == ship && k.impact as f32 <= ms).map(|k| k.damage).sum();
        s.before.saturating_sub(lost)
    }

    /// Percent of the hull that `side` brought and still has in the fight.
    pub fn strength(&self, side: Side, ms: f32) -> u32 {
        let (mut now, mut full) = (0, 0);
        for (i, s) in self.ships.iter().enumerate().filter(|(_, s)| s.side == side) {
            full += s.before as u32;
            if s.left.is_none_or(|left| ms < left as f32) {
                now += self.hull_at(i, ms) as u32;
            }
        }
        now * 100 / full.max(1)
    }

    pub fn stage(&self, ms: f32) -> OrbitStage {
        if ms >= self.duration.saturating_sub(clash::BREAKOFF) as f32 {
            OrbitStage::Breakoff
        } else if ms >= clash::MELEE as f32 {
            OrbitStage::Melee
        } else if ms >= clash::EXCHANGE as f32 {
            OrbitStage::Exchange
        } else {
            OrbitStage::Approach
        }
    }

    pub fn headline(&self) -> String {
        let losses = format!(
            "Ships lost: League {}, Synod {}.", self.losses(Side::League), self.losses(Side::Synod)
        );
        match self.control {
            Some(side) => format!("{} fleets control the orbit. {losses}", side_name(side)),
            None => format!("The orbit is contested. {losses}"),
        }
    }

    pub fn effects(&self) -> String {
        let Some(winner) = self.control else {
            return "Neither side is cut off. Damaged ships need a yard, or a post in supply range.".into();
        };
        let loser = side_name(enemy_of(winner));
        let fire = match self.site {
            Site::World(_) => format!("{loser} ground forces get no orbital fire. "),
            Site::Lane { .. } => String::new(),
        };
        format!("{fire}Blockaded {loser} fleets lose supply and get no ship repairs this turn.")
    }
}

/// Everything about warships that a campaign has to keep.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Orbit {
    stance: Stance,
    /// The League's stances in recent clashes, oldest first.
    seen: Vec<Stance>,
    /// A fleet without a record has not been damaged or inspected yet.
    hulls: BTreeMap<FleetId, Hulls>,
    /// The clashes of the last turn that had any.
    reports: Vec<OrbitReport>,
}

fn share(max: u16, percent: u32) -> u16 {
    (max as u32 * percent).div_ceil(100) as u16
}

/// Fleet ids count from 1, starting with the fleets that began the war.
fn founding(id: FleetId) -> bool {
    id.0 as usize <= SIDES.iter().map(|&s| content::fleets(s).len()).sum()
}

fn ship_name(side: Side, fleet: FleetId, slot: usize) -> String {
    const LEAGUE: [[&str; 8]; 4] = [
        ["Slow Arrival", "Common Tide", "Open Hand", "Seventh Bell", "Harbour Oath", "Far Lantern", "Plain Dealing", "Mother of Pilots"],
        ["Quick Ebb", "Gannet's Due", "Loose Shingle", "Bright Halyard", "Fair Warning", "Salt Reckoning", "Petrel's Luck", "Windfall"],
        ["Second Wind", "Cold Mooring", "Kittiwake", "Lee Shore", "Small Mercy", "Sounding Lead", "Night Ferry", "Rope's End"],
        ["Breakwater", "Good Neighbour", "Stormglass", "Kelp Warden", "Steady On", "Harbour Dog", "Seawall", "Last Buoy"],
    ];
    const SYNOD: [[&str; 8]; 4] = [
        ["Unspent Heat", "First Kindling", "Weight of Office", "Tenth Furnace", "Solemn Alloy", "Crown of Slag", "Iron Liturgy", "Perpetual Ember"],
        ["Tempered Will", "Hammerfall", "Ash Decree", "Quenching", "Bright Anvil", "Red Measure", "Ingot of Faith", "Bellows Psalm"],
        ["Stern Casting", "Crucible Vow", "Black Assay", "Cinder Writ", "Drawn Wire", "True Mould", "Clinker's Rest", "White Heat"],
        ["Firebrick", "Hearth Guard", "Damper", "Grate of Mercy", "Ward of Coals", "Iron Lintel", "Banked Fire", "Kiln Door"],
    ];
    let i = fleet.0 as usize;
    let names = match side { Side::League => &LEAGUE, Side::Synod => &SYNOD };
    match slot {
        0..4 => names[slot][i % 8].into(),
        4 => format!("{} fighters", names[0][i % 8]),
        _ => format!("{} bombers", names[0][i % 8]),
    }
}

impl Campaign {
    pub fn stance(&self) -> Stance {
        self.orbit.stance
    }

    /// How League fleets fight every clash until this changes.
    pub fn set_stance(&mut self, stance: Stance) -> Result<(), CommandError> {
        self.orders_phase()?;
        if self.player != Some(Side::League) {
            return Err(CommandError::NotYours);
        }
        self.orbit.stance = stance;
        Ok(())
    }

    /// The stance Synod commanders expect from the League after its recent clashes.
    pub fn stance_habit(&self) -> Option<Stance> {
        let seen = &self.orbit.seen;
        let count = |s| seen.iter().filter(|&&x| x == s).count();
        // The most recent wins a tie.
        seen.iter().copied().max_by_key(|&s| count(s)).filter(|&s| count(s) >= 2)
    }

    fn hulls(&self, fleet: &Fleet) -> Hulls {
        self.orbit.hulls.get(&fleet.id).copied().unwrap_or_else(|| {
            let percent = if founding(fleet.id) { 100 } else { COMMISSIONED };
            ROSTER.map(|c| share(c.hull(fleet.side), percent))
        })
    }

    /// Does not hide enemy fleets; callers must.
    pub fn ships(&self, fleet: FleetId) -> Vec<Ship> {
        let Some(f) = self.fleet(fleet) else { return vec![] };
        let hulls = self.hulls(f);
        ROSTER.iter().enumerate()
            .map(|(i, &class)| Ship { class, name: ship_name(f.side, f.id, i), hull: hulls[i], max: class.hull(f.side) })
            .collect()
    }

    /// Percent of the full hull of all ships.
    pub fn readiness(&self, fleet: FleetId) -> u32 {
        let ships = self.ships(fleet);
        let full: u32 = ships.iter().map(|s| s.max as u32).sum();
        ships.iter().map(|s| s.hull as u32).sum::<u32>() * 100 / full.max(1)
    }

    pub(crate) fn blockaded(&self, fleet: &Fleet) -> bool {
        self.orbit.reports.iter().any(|r| {
            r.turn == self.turn && r.control == Some(enemy_of(fleet.side)) && r.fleets.iter().any(|x| x.id == fleet.id)
        })
    }

    /// What a fleet gets at the end of this turn if it stays where it is.
    pub fn ship_repair(&self, fleet: FleetId) -> ShipRepair {
        let Some(f) = self.fleet(fleet) else { return ShipRepair::None };
        let world = &self.worlds[f.at.0 as usize];
        if self.blockaded(f) {
            ShipRepair::None
        } else if world.owner == Some(f.side) && world.occupation.is_none() && world.yard_works() {
            ShipRepair::Yard
        } else if self.in_supply(f.side, f.at) {
            ShipRepair::Field
        } else {
            ShipRepair::None
        }
    }

    pub fn orbit_report(&self) -> Option<&OrbitReport> {
        self.orbit.reports.last()
    }
    pub fn orbit_for(&self, id: BattleId) -> Option<&OrbitReport> {
        self.orbit.reports.iter().find(|r| r.battle == id)
    }
    /// The enemy won the orbit over this battle, so `side` can't fire from it.
    pub fn orbit_denied(&self, id: BattleId, side: Side) -> bool {
        self.orbit_for(id).is_some_and(|r| r.control == Some(enemy_of(side)))
    }

    /// Settles one clash for every pending battle in which both sides have fleets.
    pub(crate) fn fight_orbits(&mut self) {
        let mut reports = vec![];
        for battle in &self.pending {
            let mut fleets = vec![];
            for side in SIDES {
                let mut mine: Vec<&Fleet> =
                    self.fleets.iter().filter(|f| f.side == side && battle.fleets.contains(&f.id)).collect();
                mine.sort_by_key(|f| (std::cmp::Reverse(self.readiness(f.id)), f.id));
                mine.truncate(LINE_FLEETS);
                fleets.extend(mine.into_iter().map(|f| self.orbit_fleet(f)));
            }
            if SIDES.iter().any(|&s| !fleets.iter().any(|f| f.side == s)) {
                continue;
            }
            let mix = (self.turn as u64) << 40 | 0x0B17 << 24 | battle.id.0 as u64;
            let mut rng = Rng::new(Rng::new(self.seed ^ mix).next_u64());
            let stances = SIDES.map(|side| {
                if side == Side::League && self.player == Some(side) {
                    self.orbit.stance
                } else {
                    self.commander_stance(side, &fleets, &mut rng)
                }
            });
            reports.push(clash::fight(battle.id, battle.site, self.turn, rng.next_u64(), stances, fleets));
        }
        if reports.is_empty() {
            return;
        }
        for r in &reports {
            for fleet in &r.fleets {
                let mut after = fleet.hulls;
                for (hull, ship) in after.iter_mut().zip(r.ships.iter().filter(|s| s.fleet == fleet.id)) {
                    *hull = ship.after;
                }
                self.orbit.hulls.insert(fleet.id, after);
                if r.control == Some(enemy_of(fleet.side)) {
                    for f in self.fleets.iter_mut().filter(|f| f.id == fleet.id && f.supply > 1) {
                        f.supply -= 1;
                    }
                }
            }
            let place = match r.site {
                Site::World(at) => format!("Orbit of {}", self.world_name(at)),
                Site::Lane { from, to } => format!("Lane from {} to {}", self.world_name(from), self.world_name(to)),
            };
            let text = format!("{place}: {} {}", r.headline(), r.effects());
            for side in SIDES {
                self.events.push(CampaignEvent::Bulletin { side, text: text.clone() });
            }
            self.orbit.seen.push(r.stances[Side::League as usize]);
        }
        let old = self.orbit.seen.len().saturating_sub(MEMORY);
        self.orbit.seen.drain(..old);
        self.orbit.reports = reports;
    }

    fn orbit_fleet(&self, f: &Fleet) -> OrbitFleet {
        let admiral = self.commander(f);
        let percent = |v: Option<f32>| (v.unwrap_or(0.5).clamp(0.0, 1.0) * 100.0).round() as u8;
        OrbitFleet {
            id: f.id,
            side: f.side,
            name: f.name.clone(),
            admiral: admiral.map(|o| o.id),
            admiral_name: admiral.map_or_else(|| "Acting commander".into(), |o| format!("{} {}", o.title, o.name)),
            aggression: percent(admiral.map(|o| o.traits.aggression)),
            caution: percent(admiral.map(|o| o.traits.caution)),
            cunning: percent(admiral.map(|o| o.traits.cunning)),
            rank: admiral.map_or(0, |o| o.rank() as u8),
            supplied: f.supply > 0 && f.hungry == 0,
            hulls: self.hulls(f),
        }
    }

    /// Commanders follow their nature. Cunning Synod ones may instead answer the stance the
    /// League has shown in past clashes; they never see its current order.
    fn commander_stance(&self, side: Side, fleets: &[OrbitFleet], rng: &mut Rng) -> Stance {
        let Some(lead) = clash::leader(fleets, side) else { return Stance::Line };
        let insight = match self.difficulty {
            Difficulty::Cadet => 0.0,
            Difficulty::Standard => 0.2 + lead.cunning as f32 / 200.0,
            Difficulty::Veteran => 0.4 + lead.cunning as f32 / 200.0,
        };
        // Always drawn, so the clash seed doesn't depend on the difficulty.
        let reads = rng.chance(insight);
        let counter = self.stance_habit().and_then(Stance::countered_by);
        if side == Side::Synod && reads && let Some(counter) = counter {
            return counter;
        }
        let nature = [
            (lead.aggression, Stance::Press), (lead.caution, Stance::Screen), (lead.cunning, Stance::Standoff),
        ];
        nature.into_iter().filter(|n| n.0 >= 55).max_by_key(|n| n.0).map_or(Stance::Line, |n| n.1)
    }

    /// Repairs at the end of a turn, once the battles are over.
    pub(crate) fn repair_ships(&mut self) {
        let mut hulls = BTreeMap::new();
        let mut ready = vec![];
        for f in &self.fleets {
            let (before, repair) = (self.hulls(f), self.ship_repair(f.id));
            let mut after = before;
            for (hull, class) in after.iter_mut().zip(ROSTER) {
                let max = class.hull(f.side);
                let gain = match repair {
                    ShipRepair::Yard => share(max, YARD_REPAIR),
                    ShipRepair::Field if *hull > 0 => share(max, FIELD_REPAIR),
                    _ => 0,
                };
                *hull = (*hull + gain).min(max);
            }
            if after != before && after == ROSTER.map(|c| c.hull(f.side)) {
                ready.push((f.side, format!("{}: all ships are repaired and ready.", f.name)));
            }
            hulls.insert(f.id, after);
        }
        // Disbanded fleets drop out here.
        self.orbit.hulls = hulls;
        self.events.extend(ready.into_iter().map(|(side, text)| CampaignEvent::Bulletin { side, text }));
    }

    /// A practice clash. Only its report matters; nothing else in the campaign has moved.
    pub fn orbit_exercise(seed: u64) -> Self {
        let mut c = Self::new(seed, Some(Side::League));
        let mut rng = Rng::new(seed ^ 0x0EC5);
        c.orbit.stance = Stance::ALL[(rng.next_u64() % 4) as usize];
        let at = WorldId((rng.next_u64() % c.worlds.len() as u64) as u32);
        let mut fleets: Vec<FleetId> =
            SIDES.iter().flat_map(|&s| c.fleets.iter().filter(move |f| f.side == s).take(2)).map(|f| f.id).collect();
        fleets.sort();
        let id = BattleId(c.next_battle);
        c.next_battle += 1;
        c.pending.push(PendingBattle { id, site: Site::World(at), attacker: Side::League, fleets });
        let supply: Vec<u32> = c.fleets.iter().map(|f| f.supply).collect();
        c.fight_orbits();
        for (f, supply) in c.fleets.iter_mut().zip(supply) {
            f.supply = supply;
        }
        c.orbit.hulls.clear();
        c.pending.clear();
        c.events.clear();
        c
    }
}
