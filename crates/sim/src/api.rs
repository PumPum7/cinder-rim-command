//! What goes into a battle and what comes out. See docs/architecture.md.
use crate::situations::{Consequence, Exit, Prize, SettledDecision};
use crate::types::{Decision, Order, Pos, Side, SquadId, Traits, UnitKind};

pub const TICKS_PER_SECOND: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitStats {
    pub soldiers: u32,
    /// Per soldier.
    pub health: f32,
    /// Metres per second.
    pub speed: f32,
    pub sight: f32,
    pub range: f32,
    pub damage: f32,
    /// Hit chance at half range against a target in the open.
    pub accuracy: f32,
    /// Seconds between shots for one soldier.
    pub fire_interval: f32,
    /// Suppression added to the target squad by each shot.
    pub suppression: f32,
    /// Share of damage ignored, from 0 to 1.
    pub armour: f32,
    /// Body radius in metres.
    pub radius: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Officer {
    pub name: String,
    pub traits: Traits,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SquadSetup {
    /// Unique in the battle.
    pub id: SquadId,
    pub side: Side,
    pub kind: UnitKind,
    pub stats: UnitStats,
    pub officer: Officer,
    pub pos: Pos,
    pub order: Order,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub pos: Pos,
    pub radius: f32,
    /// Tall obstacles block sight and movement. Low ones give cover; infantry walk around
    /// them and walkers step over.
    pub tall: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Objective {
    pub pos: Pos,
    pub radius: f32,
    pub owner: Option<Side>,
}

/// The field is centred on the origin.
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    pub half_size: Pos,
    pub obstacles: Vec<Obstacle>,
}

/// Per-battle effects. Empty operations leave ordinary battles unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Operations {
    /// Staged objectives, heavy chassis and close air support.
    pub highwater: bool,
    /// Infantry (also vehicles at Highwater) landing at their setup positions, at absolute battle ticks.
    pub arrivals: Vec<(SquadId, u32)>,
    /// Permission for orbital fire: League, then Synod.
    pub orbital: [bool; 2],
    /// Original terrain indices of destructible tall structures.
    pub structures: Vec<usize>,
    /// Original terrain indices of already destroyed cover and structures.
    pub ruins: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BattleSetup {
    pub name: String,
    /// Breakwater's scheduled flights and orbital fire. False for ordinary battles.
    pub descent: bool,
    pub operations: Operations,
    /// Plain name of the world, for its scenery. `None` for standalone battles and lanes.
    pub world: Option<String>,
    pub terrain: Terrain,
    pub objectives: Vec<Objective>,
    pub squads: Vec<SquadSetup>,
    pub time_limit_seconds: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Soldier {
    pub pos: Pos,
    /// Position one tick earlier, for interpolation.
    pub prev_pos: Pos,
    /// Unit vector.
    pub facing: Pos,
    /// Zero or less means dead. Indices never change.
    pub health: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Squad {
    pub setup: SquadSetup,
    /// Staged at the landing site but off the field until the given tick.
    pub(crate) arrival: Option<u32>,
    pub order: Order,
    pub decision: Option<Decision>,
    pub morale: f32,
    pub suppression: f32,
    pub routed: bool,
    /// The carrier the squad rides in. Its soldiers are then off the field: hide them.
    pub carrier: Option<SquadId>,
    /// Set once the squad has left the battle alive. It can't act, be hit or take orders.
    pub exit: Option<Exit>,
    /// Index 0 is the officer.
    pub soldiers: Vec<Soldier>,
}

impl Squad {
    pub fn alive(&self) -> usize {
        self.soldiers.iter().filter(|s| s.health > 0.0).count()
    }
    /// Mean position of the living, or of everyone once the squad is gone.
    pub fn centre(&self) -> Pos {
        let all = self.alive() == 0;
        let mut sum = Pos::default();
        let mut n = 0.0;
        for s in self.soldiers.iter().filter(|s| all || s.health > 0.0) {
            sum = sum + s.pos;
            n += 1.0;
        }
        if n > 0.0 { sum * (1.0 / n) } else { self.setup.pos }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub tick: u32,
    pub kind: EventKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    Reinforced { squad: SquadId, pos: Pos },
    /// Linear close air pass; see GUNSHIP_DURATION and GUNSHIP_IMPACTS for tick timing.
    GunshipRun { side: Side, from: Pos, to: Pos },
    /// The side calling in the strike. Anyone within the radius can be hit.
    OrbitalWarning { side: Side, pos: Pos, lands: u32, radius: f32 },
    OrbitalImpact { side: Side, pos: Pos, radius: f32 },
    /// Index into the original terrain's obstacle list, unchanged by destruction.
    CoverDestroyed { index: u32, pos: Pos },
    Shot { squad: SquadId, soldier: u32, target: SquadId, from: Pos, to: Pos, hit: bool },
    Casualty { squad: SquadId, soldier: u32, pos: Pos },
    /// Sent when stance, target or reason changes and for the first decision after a new
    /// order or a rally, not on every decision.
    Decided { squad: SquadId, decision: Decision },
    Routed { squad: SquadId },
    Rallied { squad: SquadId },
    /// A support soldier restored some health.
    Healed { squad: SquadId, target: SquadId, soldier: u32, pos: Pos },
    /// Siege fires no `Shot`. The shell comes down near `to` at tick `lands`.
    ShellLaunched { squad: SquadId, soldier: u32, from: Pos, to: Pos, lands: u32 },
    ShellLanded { squad: SquadId, pos: Pos, radius: f32 },
    /// The squad got into the carrier.
    Loaded { carrier: SquadId, squad: SquadId },
    /// The squad got out, or was thrown out of a wreck.
    Unloaded { carrier: SquadId, squad: SquadId, pos: Pos },
    /// The battle now waits for `Battle::answer`. See `Battle::pending`.
    Asked { decision: u32 },
    /// Someone chose. The outcome is still open.
    Settled(SettledDecision),
    /// The outcome is known.
    Concluded(SettledDecision),
    Surrendered { squad: SquadId, to: Side },
    PrizeExposed(Prize),
    /// Taken, or the chance has passed.
    PrizeClosed { prize: Prize, taken: bool },
    ObjectiveTaken { objective: u32, side: Side },
    /// Always the last event. `None` is a draw.
    Ended { winner: Option<Side> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EndReason {
    /// One side held more than half the objective points long enough.
    Objectives,
    /// The other side had no squad left fit and willing to fight.
    Collapse,
    /// Time ran out. The side holding more objective points wins; otherwise a draw.
    TimeLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OfficerFate {
    Unhurt,
    Wounded,
    Captured,
    Killed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadResult {
    pub id: SquadId,
    pub side: Side,
    pub started: u32,
    pub survivors: u32,
    /// Share of the survivors' full health that remains, from 0 to 1.
    pub health: f32,
    pub kills: u32,
    /// Fleeing when the battle ended.
    pub routed: bool,
    pub officer: OfficerFate,
    /// Soldiers in enemy hands. They don't count as survivors.
    pub captured: u32,
    /// The officer left the order and it decided an objective or a squad: whether it worked.
    pub departed: Option<bool>,
    /// Most of its hits came from outside the target's front.
    pub flanked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BattleResult {
    /// `None` is a draw.
    pub winner: Option<Side>,
    pub end: EndReason,
    pub seconds: u32,
    /// Both sides, sorted by id.
    pub squads: Vec<SquadResult>,
    /// Newly destroyed obstacles in index order. Does not include pre-existing ruins.
    pub destroyed: Vec<usize>,
    /// Squads still inbound on the final tick, sorted by id. Do not award experience.
    pub unlanded: Vec<SquadId>,
    /// In the order they were settled.
    pub decisions: Vec<SettledDecision>,
    /// Everything that outlasts the battle. Apply each entry once; the decisions above only
    /// explain them.
    pub consequences: Vec<Consequence>,
}
