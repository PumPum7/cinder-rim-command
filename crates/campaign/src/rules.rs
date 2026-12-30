//! Every campaign number that is a matter of balance.
use sim::{Side, UnitKind};

pub const MAX_FLEETS: usize = 8;
pub const MAX_FLEET_SQUADS: usize = 6;
pub const MAX_GARRISON: usize = 8;
/// Initial deployment per side. World operations can add up to six reserve squads.
pub const MAX_BATTLE_SQUADS: usize = 6;

pub const MAX_SUPPLY: u32 = 3;
/// Share of soldiers lost each turn without supply.
pub const STARVATION: f32 = 0.15;
pub const STARVING_ACCURACY: f32 = 0.8;

pub const STARTING_MATERIEL: u32 = 10;
pub const STARTING_ALLEGIANCE: u32 = 80;
pub const RESISTANCE_BELOW: u32 = 40;
pub const MAX_DAMAGE: u32 = 3;
pub const FORT_ACCURACY: f32 = 1.05;
pub const FORT_COST: u32 = 4;
pub const REBUILD_COST: u32 = 3;
pub const MAX_BUILDS: usize = 2;
/// Turn ends an enemy fleet must be alone at a world to take it, counting the first.
pub const OCCUPY_NEUTRAL: u32 = 1;
pub const OCCUPY_OWNED: u32 = 2;
pub const OCCUPY_CAPITAL: u32 = 3;
/// Turns a taken world produces nothing.
pub const UNREST: u32 = 2;
/// Infantry squads below this share of their full strength are broken up.
pub const DISBAND_BELOW: f32 = 0.25;

/// Share of casualties that turn out to be wounded and return.
pub const RECOVERY_WIN: f32 = 0.3;
pub const RECOVERY_DRAW: f32 = 0.2;
pub const RECOVERY_LOSS: f32 = 0.1;

/// Share of soldiers and hull lost when a side withdraws before a battle.
pub const PURSUIT_LOSS: f32 = 0.1;

pub const CAPITAL_HOLD_TURNS: u32 = 3;
/// Holding this many worlds wins.
pub const DOMINION: usize = 22;
pub const TURN_LIMIT: u32 = 60;
/// Output lead that wins at the turn limit.
pub const EXHAUSTION_LEAD: f32 = 1.3;
/// Turns before a prisoner can be exchanged.
pub const EXCHANGE_AFTER: u32 = 4;

pub const SQUAD_RANK_ACCURACY: f32 = 0.05;
pub const OFFICER_RANK_ACCURACY: f32 = 0.03;

pub const MAX_MARKS: usize = 3;
pub const MAX_HISTORY: usize = 60;
/// Most a trait moves in one battle, and in a whole war.
pub const DRIFT_PER_BATTLE: f32 = 0.05;
pub const DRIFT_PER_WAR: f32 = 0.25;
/// Accuracy when a trusted friend fights in the same battle; sworn friends count double.
pub const FRIEND_ACCURACY: f32 = 0.03;
/// Rivals show off to each other in the same battle.
pub const RIVAL_AGGRESSION: f32 = 0.1;
/// Officers pull their punches against a friend.
pub const ACROSS_HESITATION: f32 = 0.1;
/// Loyalty missing in the battle after a quarrel was left to fester.
pub const DEFIANCE: f32 = 0.3;
pub const SHAKEN_ACCURACY: f32 = 0.9;
/// Officers this loyal cover a rival anyway, and don't quarrel.
pub const DUTIFUL: f32 = 0.8;
/// Unpaid upkeep that opens the short rations decision, and turns before it can come again.
pub const SHORTFALL: u32 = 3;
pub const RATIONS_PAUSE: u32 = 6;
pub const HUNGRY_TURNS: u32 = 2;
/// Materiel for the taker of a fuel store or a fallen walker's core.
pub const FUEL_STORE: u32 = 4;
pub const WALKER_CORE: u32 = 3;
/// Prisoners worth one materiel.
pub const PRISONERS_PER_MATERIEL: u32 = 8;
/// Share of the price the enemy gets out of an abandoned machine, as a divisor.
pub const SALVAGE: u32 = 3;
/// Lost by every living Synod officer when a walker is left for enemy salvage.
pub const ABANDONMENT_LOYALTY: f32 = 0.05;
/// A side's record of mercy or cruelty fades one step every this many turns.
pub const MERCY_FADES: u32 = 3;
pub const WRECKED_TURNS: u32 = 6;

/// Materiel that buys an officer back.
pub fn ransom(rank: u32) -> u32 {
    4 + 2 * rank
}

/// Materiel per squad per turn.
pub fn upkeep(side: Side, kind: UnitKind) -> u32 {
    match (side, kind) {
        (Side::Synod, UnitKind::Walker | UnitKind::Siege) => 2,
        _ => 1,
    }
}

/// Materiel and turns to raise a squad.
pub fn build_cost(side: Side, kind: UnitKind) -> (u32, u32) {
    match (side, kind) {
        (Side::League, UnitKind::Walker) => (8, 2),
        (Side::League, UnitKind::Siege) => (7, 2),
        (Side::League, UnitKind::Carrier) => (5, 2),
        (Side::League, UnitKind::Breacher) => (5, 1),
        (Side::League, _) => (4, 1),
        (Side::Synod, UnitKind::Walker) => (12, 3),
        (Side::Synod, UnitKind::Siege) => (10, 3),
        (Side::Synod, UnitKind::Carrier | UnitKind::Breacher) => (7, 2),
        (Side::Synod, _) => (6, 2),
    }
}

/// How a side replaces losses.
pub struct Refit {
    /// At every world on the supply network, not only at yards. Vehicles always need a yard.
    pub anywhere: bool,
    /// Soldiers per squad per turn.
    pub soldiers: u32,
    pub soldiers_per_materiel: u32,
    /// Share of a vehicle's hull per turn, at `hull_cost`.
    pub hull: f32,
    pub hull_cost: u32,
}

pub fn refit(side: Side) -> Refit {
    match side {
        Side::League => {
            Refit { anywhere: true, soldiers: 3, soldiers_per_materiel: 4, hull: 0.3, hull_cost: 2 }
        }
        Side::Synod => {
            Refit { anywhere: false, soldiers: 2, soldiers_per_materiel: 2, hull: 0.25, hull_cost: 3 }
        }
    }
}

pub fn rank(experience: u32) -> u32 {
    match experience {
        0..40 => 0,
        40..100 => 1,
        100..200 => 2,
        _ => 3,
    }
}
