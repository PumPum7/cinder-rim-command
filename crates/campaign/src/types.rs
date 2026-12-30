use sim::{Choice, Mark, OfficerFate, Pos, Side, SquadId, Traits, UnitKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Cadet,
    #[default]
    Standard,
    Veteran,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Project {
    Fortify,
    Rebuild,
}

/// Also the index into `Campaign::worlds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorldId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FleetId(pub u32);
/// Also the index into `Campaign::officers`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OfficerId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BattleId(pub u32);

pub fn enemy_of(side: Side) -> Side {
    match side {
        Side::League => Side::Synod,
        Side::Synod => Side::League,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorldKind {
    Ocean,
    Furnace,
    Colony,
    Mine,
    Relay,
    Ruin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub id: WorldId,
    pub name: String,
    pub kind: WorldKind,
    /// Map units: x from -100 to 100, y from -60 to 60.
    pub pos: Pos,
    pub owner: Option<Side>,
    /// Materiel per turn while connected to the owner's supply network.
    pub output: u32,
    /// Squads can be raised here.
    pub yard: bool,
    /// The side whose home this is. Losing it for long loses the war.
    pub capital_of: Option<Side>,
    /// Always belongs to the owner.
    pub garrison: Vec<Squad>,
    pub building: Vec<Build>,
    /// Turns until a newly taken world produces again.
    pub unrest: u32,
    /// Enemy fleets alone at the world. It is cut off meanwhile.
    pub occupation: Option<Occupation>,
    /// Turns until a wrecked yard and its output come back.
    pub wrecked: u32,
    /// Civil damage, 0 to 3. Separate from a deliberately wrecked yard.
    pub damage: u32,
    /// Local support for the current owner, 0 to 100. Zero when unclaimed.
    pub allegiance: u32,
    pub fortified: bool,
    pub(crate) project_turn: u32,
}

impl World {
    /// Whether squads can be raised and repaired here now.
    pub fn yard_works(&self) -> bool {
        self.yard && self.wrecked == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occupation {
    pub by: Side,
    /// Turns until the world changes hands.
    pub turns_left: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    pub kind: UnitKind,
    pub turns_left: u32,
}

/// Undirected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lane {
    pub a: WorldId,
    pub b: WorldId,
}

/// A lasting squad. Its id is also its id in battle.
#[derive(Clone, Debug, PartialEq)]
pub struct Squad {
    pub id: SquadId,
    pub side: Side,
    pub kind: UnitKind,
    pub name: String,
    pub soldiers: u32,
    /// Hull condition of a vehicle from 0 to 1. Always 1 for infantry.
    pub condition: f32,
    pub experience: u32,
    pub officer: Option<OfficerId>,
    /// Fights its next battle badly, after losing its officer to a decision.
    pub shaken: bool,
}

impl Squad {
    pub fn full_soldiers(&self) -> u32 {
        sim::data::stats(self.side, self.kind).soldiers.max(1)
    }
    /// From 0 to 1.
    pub fn strength(&self) -> f32 {
        self.soldiers as f32 / self.full_soldiers() as f32 * self.condition
    }
    /// From 0 (green) to 3 (veteran).
    pub fn rank(&self) -> u32 {
        crate::rules::rank(self.experience)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetOrder {
    /// Stay and defend this world.
    Hold,
    /// Stay, but join the defence of an adjacent friendly world when it is attacked.
    Patrol,
    /// Travel one lane per turn, taking worlds on the way.
    Move(WorldId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fleet {
    pub id: FleetId,
    pub side: Side,
    pub name: String,
    pub at: WorldId,
    pub order: FleetOrder,
    pub squads: Vec<Squad>,
    /// Turns the fleet can stay out of supply before it starves. Full is `rules::MAX_SUPPLY`.
    pub supply: u32,
    /// Turns on short rations: it shoots worse and gets no replacements.
    pub hungry: u32,
    /// Its command post is gone: it can't move this turn.
    pub stalled: bool,
}

impl Fleet {
    /// Sum of squad strengths; a full squad counts as 1.
    pub fn strength(&self) -> f32 {
        self.squads.iter().map(Squad::strength).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficerStatus {
    /// Leading a squad, or waiting in reserve for one.
    Active,
    Wounded { turns: u32 },
    Captive { turns: u32 },
    Dead,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Officer {
    pub id: OfficerId,
    pub side: Side,
    pub title: String,
    pub name: String,
    /// Leads squads of this kind.
    pub branch: UnitKind,
    pub traits: Traits,
    pub experience: u32,
    pub status: OfficerStatus,
    /// Traits at the start, to show how the war changed them.
    pub origin: Traits,
    /// Where they were commissioned; `None` for those who began the war.
    pub raised_at: Option<WorldId>,
    /// At most `rules::MAX_MARKS`, oldest first.
    pub marks: Vec<Mark>,
    /// Oldest first. `Campaign::tell` turns an entry into a sentence.
    pub history: Vec<Memory>,
    /// Won't listen well in the next battle.
    pub defiant: bool,
}

impl Officer {
    /// From 0 to 3.
    pub fn rank(&self) -> u32 {
        crate::rules::rank(self.experience)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    World(WorldId),
    /// Fleets met between two worlds and fight over the lane's waystation.
    /// `from` is where the attacker came from.
    Lane { from: WorldId, to: WorldId },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PendingBattle {
    pub id: BattleId,
    pub site: Site,
    pub attacker: Side,
    /// Both sides, sorted by id. A garrison may fight without a fleet.
    pub fleets: Vec<FleetId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Accepts commands and `end_turn`.
    Orders,
    /// Every pending battle needs a result; the last one finishes the turn.
    Battles,
    Over(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// `None` is a stalemate.
    pub winner: Option<Side>,
    pub cause: EndCause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndCause {
    CapitalHeld,
    /// Holds most of the worlds.
    Dominion,
    /// The loser has no squads left and none on the way.
    ArmyDestroyed,
    /// The turn limit passed; the stronger economy wins if the lead is clear.
    Exhaustion,
    /// Civil powers ratified a negotiated peace.
    Concord,
}

/// Where a squad is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station {
    World(WorldId),
    Fleet(FleetId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    WrongPhase,
    UnknownId,
    NotYours,
    NoRoute,
    NoYard,
    UnderOccupation,
    ProjectDone,
    AlreadyFortified,
    NothingToRebuild,
    QueueFull,
    NotEnoughMateriel,
    FleetFull,
    /// Both stations must be at the same world.
    NotTogether,
    TooManyFleets,
    /// The officer is away, or leads another branch.
    Unfit,
    /// That answer isn't available.
    NoSuchChoice,
    /// Only squads aboard a fleet can withdraw.
    GarrisonOnly,
    /// Every adjacent world is hostile.
    NoEscape,
    /// The result doesn't list the squads of this battle.
    ResultMismatch,
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::WrongPhase => "Not possible in this phase",
            Self::UnknownId => "No longer exists",
            Self::NotYours => "Not under your command",
            Self::NoRoute => "No lane leads there",
            Self::NoYard => "This world has no muster yard",
            Self::UnderOccupation => "Drive out the occupying fleet first",
            Self::ProjectDone => "This world has already completed a project this turn",
            Self::AlreadyFortified => "Defences are already in place",
            Self::NothingToRebuild => "No damage, unrest or resistance to repair",
            Self::QueueFull => "The muster yard is busy",
            Self::NotEnoughMateriel => "Not enough materiel",
            Self::FleetFull => "The fleet is full",
            Self::NotTogether => "The squads are not at the same world",
            Self::TooManyFleets => "No more fleets can be supported",
            Self::Unfit => "This officer can't take that squad",
            Self::NoSuchChoice => "That is not possible now",
            Self::GarrisonOnly => "A garrison has no ships to leave with",
            Self::NoEscape => "There is no safe world to withdraw to",
            Self::ResultMismatch => "The result belongs to another battle",
        })
    }
}
impl std::error::Error for CommandError {}

/// One entry in an officer's history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub turn: u32,
    pub deed: Deed,
    pub site: Option<Site>,
    /// The other officer it was about.
    pub other: Option<OfficerId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deed {
    Commissioned,
    Won,
    Lost,
    Drawn,
    /// Came out with less than half the squad.
    Decimated,
    Routed,
    /// Defended a world and kept it.
    HeldGround,
    Promoted,
    Wounded,
    Captured,
    Killed,
    CameHome,
    ExchangeRefused,
    ChangedSides,
    Vanished,
    FriendKilled,
    FriendCaptured,
    FriendCameHome,
    /// Command refused to bring a friend home.
    FriendAbandoned,
    RivalKilled,
    /// Our side killed someone they knew on the other side.
    OtherSideKilled,
    MetAcross,
    GrewCloser,
    FellOut,
    WentHungry,
    Transferred,
    PutInCharge,
    PassedOver,
    /// Their home yard was wrecked on command's order.
    HomeWrecked,
    WentToHelp,
    RefusedToHelp,
    /// A rival nearby did not come.
    LeftAlone,
    WonFromTheFlank,
    /// Left the order, and it worked.
    StrayedWell,
    StrayedBadly,
    Commended,
    Reprimanded,
    /// Reprimanded although it had worked.
    ReprimandedAnyway,
    Relieved,
    FriendRelieved,
    FiredClose,
    HitByAlly,
    HeldFire,
    MachineScuttled,
    ScuttleInterrupted,
    MachineRecovered,
    RecoveryFailed,
    GuardedMachine,
    LostMachine,
    MachineAbandoned,
    Marked(Mark),
    Mentored,
    LearnedFrom,
    ReliefDelivered,
    DrilledWith,
    OpenedWorks,
    KeptLedger,
    RaisedShelters,
    ReadTheRoll,
}

/// How two officers stand, on the same side or across the lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Bond {
    Rival,
    Strained,
    Neutral,
    Trusted,
    Sworn,
}

impl Bond {
    pub const ALL: [Self; 5] = [Self::Rival, Self::Strained, Self::Neutral, Self::Trusted, Self::Sworn];
    pub fn is_friend(self) -> bool {
        self >= Self::Trusted
    }
}

/// Only pairs that aren't neutral are kept. `a` has the lower id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relationship {
    pub a: OfficerId,
    pub b: OfficerId,
    pub bond: Bond,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DilemmaId(pub u32);

/// A question for the player between turns. Texts are under `decision.<id>` in
/// assets/text/decisions.txt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dilemma {
    pub id: DilemmaId,
    pub side: Side,
    pub situation: CampaignSituation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampaignSituation {
    /// The enemy holds `officer`. A: give back `prisoner`. B: pay `price`. C: refuse.
    Exchange { officer: OfficerId, prisoner: Option<OfficerId>, price: u32 },
    /// A: feed `fleet`. B: feed `other`. C: split.
    ShortRations { fleet: FleetId, other: FleetId },
    /// The yard at `world` falls next turn. A: wreck it. B: leave it. C: send `relief`.
    HoldOrBurn { world: WorldId, relief: Option<FleetId> },
    /// Rivals in one fleet after a defeat at `site`. A: transfer `other`. B: tell them to get on
    /// with it. C: put `officer` in charge.
    TwoCommanders { officer: OfficerId, other: OfficerId, site: Site },
    /// `officer` left an order at `site` and it decided something. A: commend. B: reprimand.
    /// C: relieve of command.
    Disobedience { officer: OfficerId, worked: bool, site: Site },
}

impl CampaignSituation {
    /// The name shared with battles; its `id()` leads to the texts.
    pub fn kind(self) -> sim::Situation {
        match self {
            Self::Exchange { .. } => sim::Situation::Exchange,
            Self::ShortRations { .. } => sim::Situation::ShortRations,
            Self::HoldOrBurn { .. } => sim::Situation::HoldOrBurn,
            Self::TwoCommanders { .. } => sim::Situation::TwoCommanders,
            Self::Disobedience { .. } => sim::Situation::Disobedience,
        }
    }
}

/// What happened, in order. Read with `Campaign::drain_events`.
#[derive(Clone, Debug, PartialEq)]
pub enum CampaignEvent {
    Bulletin { side: Side, text: String },
    TurnStarted { turn: u32 },
    FleetMoved { fleet: FleetId, from: WorldId, to: WorldId },
    /// A patrol left its post to join a neighbour's defence.
    PatrolResponded { fleet: FleetId, from: WorldId, to: WorldId },
    BattleJoined { battle: BattleId, site: Site, attacker: Side },
    BattleEnded { battle: BattleId, site: Site, winner: Option<Side> },
    /// Fleets hold the sky; the world falls in `turns_left` turns unless they are driven off.
    WorldOccupied { world: WorldId, by: Side, turns_left: u32 },
    WorldTaken { world: WorldId, by: Side, from: Option<Side> },
    FleetRetreated { fleet: FleetId, from: WorldId, to: WorldId },
    FleetLost { side: Side, name: String },
    FleetStarving { fleet: FleetId },
    SquadLost { side: Side, name: String },
    /// A recovered walker couldn't retreat normally. `fleet: None` means the garrison at `to`.
    WalkerRerouted {
        battle: BattleId,
        squad: SquadId,
        side: Side,
        name: String,
        from: WorldId,
        to: WorldId,
        fleet: Option<FleetId>,
    },
    /// The lift succeeded but no safe berth remained. Immediately followed by `SquadLost`.
    WalkerUnberthed { battle: BattleId, squad: SquadId, side: Side, name: String, from: WorldId },
    /// Too few were left; they joined other squads.
    SquadDisbanded { side: Side, name: String },
    SquadRaised { squad: SquadId, world: WorldId },
    OfficerWounded { officer: OfficerId },
    OfficerCaptured { officer: OfficerId },
    OfficerKilled { officer: OfficerId },
    /// Recovered from wounds.
    OfficerReturned { officer: OfficerId },
    /// A new officer took over a squad.
    OfficerCommissioned { officer: OfficerId },
    /// Reached a new rank, 1 to 3.
    OfficerPromoted { officer: OfficerId, rank: u32 },
    OfficerMarked { officer: OfficerId, mark: Mark },
    /// Went over to the enemy as a prisoner; `Officer::side` has already changed.
    OfficerTurned { officer: OfficerId, from: Side },
    /// Never seen again after an exchange was refused.
    OfficerVanished { officer: OfficerId },
    /// `a` has the lower id.
    BondChanged { a: OfficerId, b: OfficerId, bond: Bond },
    /// Friends on opposite sides of one battle. Texts: `pair.<x>_<y>.meet`.
    MetAcross { league: OfficerId, synod: OfficerId },
    /// A patrol stayed put because its commander won't cover a rival.
    HelpRefused { fleet: FleetId, officer: OfficerId, rival: OfficerId },
    /// A commander left a holding order to help a friend.
    LeftToHelp { fleet: FleetId, from: WorldId, to: WorldId, officer: OfficerId, friend: OfficerId },
    /// Answer with `decide` before ending the turn.
    DecisionRaised { dilemma: DilemmaId },
    /// `alone`: settled without the player. `result` completes the text key
    /// `decision.<id>.`, or is empty when there is no line for it.
    DecisionSettled { side: Side, situation: CampaignSituation, choice: Choice, alone: bool, result: &'static str },
    YardWrecked { world: WorldId, by: Side },
    ProjectCompleted { side: Side, world: WorldId, project: Project },
    /// Materiel from prisoners, prizes and salvage after a battle.
    SuppliesTaken { side: Side, amount: u32 },
    /// Lost its command post and can't move next turn.
    FleetStalled { fleet: FleetId },
    PrisonersExchanged { league: OfficerId, synod: OfficerId },
    /// `side` loses the war in `turns_left` turns unless it retakes its capital.
    CapitalFallen { side: Side, turns_left: u32 },
    Ended(Outcome),
}

/// How trial runs of a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forecast {
    pub league: u32,
    pub synod: u32,
    pub draws: u32,
}

impl Forecast {
    /// Share of runs `side` won, from 0 to 1.
    pub fn chance(&self, side: Side) -> f32 {
        let wins = if side == Side::League { self.league } else { self.synod };
        wins as f32 / (self.league + self.synod + self.draws).max(1) as f32
    }
}

/// What withdrawing from a battle means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Withdrawal {
    /// `None` when the fleets stay where they set out, after meeting on a lane.
    pub to: Option<WorldId>,
    /// Garrison squads that don't fit aboard and are captured.
    pub garrison_lost: usize,
}

/// What a battle cost, for the screen after it.
#[derive(Clone, Debug, PartialEq)]
pub struct BattleReport {
    pub battle: BattleId,
    pub name: String,
    pub site: Site,
    pub attacker: Side,
    pub winner: Option<Side>,
    /// Sorted by squad id.
    pub squads: Vec<SquadReport>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SquadReport {
    pub squad: SquadId,
    pub side: Side,
    pub name: String,
    pub before: u32,
    /// After field hospitals returned some of the fallen.
    pub after: u32,
    pub destroyed: bool,
    pub experience_gained: u32,
    pub officer: Option<(OfficerId, OfficerFate)>,
}
