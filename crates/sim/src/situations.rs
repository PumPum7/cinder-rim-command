//! Lasting decisions: what the battle asks, what was settled and what follows from it.
//! See docs/architecture.md for the decision contract.
use crate::types::{Pos, Side, SquadId};

/// All eleven situations, so that battle, campaign and text share one set of names.
/// A battle raises only the first six.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Situation {
    Rearguard,
    TheirSurrender,
    OurSurrender,
    Prize,
    DangerClose,
    FallenMachine,
    Disobedience,
    ShortRations,
    Exchange,
    HoldOrBurn,
    TwoCommanders,
}

impl Situation {
    /// The name in `decision.<id>` in assets/text/decisions.txt.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Rearguard => "rearguard",
            Self::TheirSurrender => "their_surrender",
            Self::OurSurrender => "our_surrender",
            Self::Prize => "prize",
            Self::DangerClose => "danger_close",
            Self::FallenMachine => "fallen_machine",
            Self::Disobedience => "disobedience",
            Self::ShortRations => "short_rations",
            Self::Exchange => "exchange",
            Self::HoldOrBurn => "hold_or_burn",
            Self::TwoCommanders => "two_commanders",
        }
    }
}

/// Option letters match the text keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    A,
    B,
    C,
}

impl Choice {
    pub const fn id(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::C => "c",
        }
    }
}

/// A known cost of an option, for figures and squad highlights beside its text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cost {
    /// Probably destroyed.
    LikelyLost(SquadId),
    /// Takes fire it could have avoided.
    Exposed(SquadId),
    Captured(SquadId),
    /// Can't do anything else for this many seconds.
    Busy { squad: SquadId, seconds: f32 },
    /// Loses about this share of its health.
    Damage { squad: SquadId, share: f32 },
    /// Every other squad of the side loses this much morale.
    Morale { side: Side, loss: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceOption {
    pub choice: Choice,
    /// The squad that would carry it out, if that isn't the asking one.
    pub squad: Option<SquadId>,
    pub costs: Vec<Cost>,
}

/// A decision the battle waits for. Answer it with `Battle::answer`.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingDecision {
    /// Unique in the battle.
    pub id: u32,
    pub situation: Situation,
    pub side: Side,
    /// The squad whose officer asks: `{officer}` and `{squad}`.
    pub squad: SquadId,
    /// The other squad involved: the enemy that surrenders or is shot at, or the possible
    /// rescuer.
    pub other: Option<SquadId>,
    /// The friendly squad in the line of fire, or the first guard for a crippled walker.
    pub ally: Option<SquadId>,
    pub prize: Option<PrizeKind>,
    /// Where to look.
    pub pos: Pos,
    /// What the officer would do: `decision.<id>.ask.<x>`. Also the headless answer.
    pub prefers: Choice,
    /// Two or three. Options that aren't possible now are missing.
    pub options: Vec<ChoiceOption>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettledBy {
    /// The player answered.
    Player,
    /// The officer settled it alone: traits decided, the squad was pinned, or the player had
    /// been asked often enough.
    Officer,
    /// The side has no player, so the officer's preference counted.
    Default,
}

/// How a settled decision turned out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Nothing more to tell than the choice itself.
    Done,
    Lived,
    Lost,
    Taken,
    CutOff,
    Failed,
    Saved,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettledDecision {
    pub id: u32,
    pub tick: u32,
    pub situation: Situation,
    pub side: Side,
    pub squad: SquadId,
    pub other: Option<SquadId>,
    pub ally: Option<SquadId>,
    pub prize: Option<PrizeKind>,
    pub prefers: Choice,
    pub choice: Choice,
    pub by: SettledBy,
    /// The squad that carries it out, such as the volunteer. `None` if nobody does.
    pub acting: Option<SquadId>,
    /// `None` until it is known. Always set in `BattleResult`.
    pub outcome: Option<Outcome>,
}

impl SettledDecision {
    /// Text key of the log line for the outcome. Not every key exists; skip a missing one.
    pub fn result_key(&self) -> String {
        let base = format!("decision.{}.result.{}", self.situation.id(), self.choice.id());
        let end = match (self.situation, self.choice, self.outcome) {
            (Situation::Rearguard, Choice::C, _) if self.acting.is_none() => "none",
            (_, _, Some(Outcome::Lived)) => "lived",
            (_, _, Some(Outcome::Lost)) => "lost",
            (_, _, Some(Outcome::Taken)) => "taken",
            (_, _, Some(Outcome::CutOff)) => "cut_off",
            (_, _, Some(Outcome::Failed)) => "failed",
            (_, _, Some(Outcome::Saved)) => "saved",
            (_, _, Some(Outcome::Done) | None) => return base,
        };
        format!("{base}.{end}")
    }

    /// The player chose against the officer's preference.
    pub fn overruled(&self) -> bool {
        self.by == SettledBy::Player && self.choice != self.prefers
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrizeKind {
    CommandPost,
    FuelStore,
    WalkerCore,
}

/// A target that is exposed for a short time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prize {
    pub kind: PrizeKind,
    pub pos: Pos,
    /// The side that can take it.
    pub side: Side,
    /// The tick at which the chance closes.
    pub until: u32,
}

/// Why a squad stands on the field but has left the battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Exit {
    /// Disarmed and guarded where it stands.
    Surrendered,
    /// A machine that was lifted out. Hide it.
    Recovered,
}

/// Named marks an officer keeps: `mark.<id>` in assets/text/decisions.txt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    HeldTheDoor,
    LeftBehind,
    Unbroken,
    TookTheInitiative,
    FiredOnTheirOwn,
    /// Given by the campaign after an exchange.
    CameBack,
}

impl Mark {
    pub const fn id(self) -> &'static str {
        match self {
            Self::HeldTheDoor => "held_the_door",
            Self::LeftBehind => "left_behind",
            Self::Unbroken => "unbroken",
            Self::TookTheInitiative => "took_the_initiative",
            Self::FiredOnTheirOwn => "fired_on_their_own",
            Self::CameBack => "came_back",
        }
    }
}

/// Something that outlasts the battle. The campaign applies each entry once. Officers are
/// named by their squad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Consequence {
    Mark { squad: SquadId, mark: Mark },
    /// Added to the officer's loyalty.
    Loyalty { squad: SquadId, change: f32 },
    /// Added to the loyalty of everyone who is trusted by or sworn to this officer.
    FriendsLoyalty { squad: SquadId, change: f32 },
    /// Steps between two officers of one side, from rival to sworn.
    Bond { a: SquadId, b: SquadId, steps: i8 },
    /// Soldiers of `squad` that `captor` holds.
    Prisoners { captor: Side, squad: SquadId, soldiers: u32 },
    /// How `side` is known to treat the beaten. See `History::mercy`.
    Mercy { side: Side, change: i8 },
    /// A command post keeps the enemy fleet from moving next turn. The others are supply.
    Prize { side: Side, kind: PrizeKind },
    /// The walker is repairable whatever the result says about the field.
    Recovered { squad: SquadId },
    /// The enemy of `squad` salvages it for supply.
    Salvaged { squad: SquadId },
}

/// What the campaign remembers from earlier battles. The default suits a single battle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    /// Pairs of officers on one side and their level: -2 rival, -1 strained, 1 trusted, 2 sworn.
    pub bonds: Vec<(SquadId, SquadId, i8)>,
    /// League, Synod: from -2 to 2. Enemies of a merciful side break sooner; enemies of a
    /// merciless one break later and don't surrender. Let it fade between battles.
    pub mercy: [i8; 2],
}
