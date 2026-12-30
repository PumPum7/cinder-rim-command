//! Shared contract. See docs/architecture.md before changing anything here.
use crate::api::Objective;
use std::ops::{Add, Mul, Sub};

/// Ground position in metres. The game maps `x, y` to Bevy's `x, z`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pos {
    pub x: f32,
    pub y: f32,
}

impl Pos {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn distance(self, other: Self) -> f32 {
        (self - other).length()
    }
    /// Zero stays zero.
    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 1e-6 { self * (1.0 / len) } else { Self::default() }
    }
}
impl Add for Pos {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Pos {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for Pos {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SquadId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    League,
    Synod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnitKind {
    /// Balanced infantry.
    Line,
    /// Fast, fragile, good at flanking.
    Skirmisher,
    /// Slow, long range, suppresses.
    Heavy,
    /// Single large machine.
    Walker,
    /// Patches up nearby soldiers and steadies nearby squads.
    Support,
    /// Assault infantry: short range, tough from the front, ignores the target's cover.
    Breacher,
    /// Crewed launcher: lobs shells over obstacles at what its side can see.
    Siege,
    /// Light transport for one infantry squad.
    Carrier,
}

impl UnitKind {
    pub const ALL: [Self; 8] = [
        Self::Line,
        Self::Skirmisher,
        Self::Heavy,
        Self::Walker,
        Self::Support,
        Self::Breacher,
        Self::Siege,
        Self::Carrier,
    ];

    /// Vehicles never rout, ignore suppression, turn slowly and can't take objectives,
    /// use cover or ride in a carrier.
    pub const fn is_vehicle(self) -> bool {
        matches!(self, Self::Walker | Self::Siege | Self::Carrier)
    }
}

/// Each value runs from 0 to 1; 0.5 is unremarkable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traits {
    pub aggression: f32,
    pub caution: f32,
    pub loyalty: f32,
    pub cunning: f32,
}

/// The player's intent. Officers choose how to carry it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Take(Pos),
    Hold(Pos),
    Harass(Pos),
    FallBack(Pos),
}

impl Order {
    pub fn pos(self) -> Pos {
        match self {
            Self::Take(p) | Self::Hold(p) | Self::Harass(p) | Self::FallBack(p) => p,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Advance,
    Hold,
    Flank,
    Retreat,
}

/// Shown to the player, so every decision needs an honest reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    FollowingOrder,
    BetterCover,
    OpenFlank,
    Outnumbered,
    MoraleBroken,
    HeavyLosses,
    SupportingAlly,
    PressingAdvantage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decision {
    pub stance: Stance,
    pub move_to: Option<Pos>,
    pub target: Option<SquadId>,
    /// The allied carrier to board or stay in. Infantry only; it replaces `move_to`. `None`
    /// means on foot, so a passenger gets out.
    pub board: Option<SquadId>,
    pub reason: Reason,
}

/// What a squad knows about another squad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub id: SquadId,
    pub kind: UnitKind,
    pub pos: Pos,
    /// Unit vector.
    pub facing: Pos,
    /// Share of the squad's full health that remains, from 0 to 1.
    pub strength: f32,
    pub stance: Stance,
}

/// An allied carrier with room that no other squad is about to board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    pub carrier: SquadId,
    pub pos: Pos,
    /// The point in the carrier's own order.
    pub goal: Pos,
}

/// Everything the AI may use. It holds only what the squad can perceive.
#[derive(Clone, Debug)]
pub struct SquadView {
    pub me: Contact,
    pub side: Side,
    pub traits: Traits,
    pub order: Order,
    /// The last decision under the current order. `None` after a new order or a rally.
    /// Its `move_to` is the reachable destination, or `None` once the squad has arrived.
    pub previous: Option<Decision>,
    /// Safe ground at the squad's own edge of the field.
    pub home: Pos,
    /// From 0 (broken) to 1.
    pub morale: f32,
    /// From 0 to 1 (pinned).
    pub suppression: f32,
    pub weapon_range: f32,
    /// Targets nearer than this can't be hit. Zero except for siege.
    pub min_range: f32,
    /// The carrier this squad rides in.
    pub carrier: Option<SquadId>,
    /// The squad this carrier holds, and that squad's order.
    pub passenger: Option<(SquadId, Order)>,
    /// For infantry on foot: allied carriers with room, nearest first.
    pub rides: Vec<Ride>,
    /// Every objective and its current owner, which both sides always know.
    pub objectives: Vec<Objective>,
    /// Sorted by id.
    pub allies: Vec<Contact>,
    /// Visible enemies, sorted by id.
    pub enemies: Vec<Contact>,
    /// For siege: enemies that only other squads of its side see, sorted by id. They are
    /// valid targets.
    pub spotted: Vec<Contact>,
    /// Free positions behind nearby low obstacles, away from the nearest visible enemy.
    /// Nearest first. Empty for walkers.
    pub cover: Vec<Pos>,
}
