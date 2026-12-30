//! Combat constants. The game designer owns the values, the systems programmer the fields.
//! Times are in seconds, distances in metres, and rates are per second.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    // Shooting
    /// Hit chance factor behind cover.
    pub cover: f32,
    /// How near a low obstacle must be to protect a soldier.
    pub cover_reach: f32,
    /// Hit chance factor while the shooter's squad moves.
    pub moving_accuracy: f32,
    /// Share of accuracy lost at full suppression.
    pub suppressed_accuracy: f32,
    /// Cosine of half the front arc; 0.5 is a 120 degree arc.
    pub front_arc: f32,
    pub flank_armour: f32,
    pub flank_suppression: f32,
    pub flank_morale: f32,

    // Movement
    /// Speed factor for an advance that is shooting.
    pub advance_firing_speed: f32,
    pub pinned_speed: f32,
    pub rout_speed: f32,
    /// Radians per second.
    pub infantry_turn: f32,
    pub walker_turn: f32,

    // Suppression
    pub suppression_decay: f32,
    /// At or above this a squad is pinned.
    pub pinned: f32,

    // Morale
    /// Cost of losing the whole squad, shared evenly between its soldiers.
    pub casualty_morale: f32,
    /// Cost to a walker of losing all its health, charged as the damage lands.
    pub walker_damage_morale: f32,
    /// Extra cost when the officer falls.
    pub officer_morale: f32,
    pub suppression_drain_from: f32,
    pub suppression_drain: f32,
    pub ally_rout: f32,
    pub ally_rout_range: f32,
    pub walker_loss_league: f32,
    pub walker_loss_synod: f32,
    pub walker_loss_range: f32,
    pub recovery: f32,
    /// Morale a squad can recover to with nobody left; the limit rises to 1 at full strength.
    pub recovery_limit: f32,
    /// Quiet time before morale recovers.
    pub recovery_delay: f32,
    pub ally_recovery: f32,
    pub ally_recovery_range: f32,
    /// Morale losses scale from `1 + spread` at loyalty 0 to `1 - spread` at loyalty 1.
    pub loyalty_spread: f32,
    pub rout_below: f32,
    pub rally_at: f32,
    /// After more routs than this a squad never rallies.
    pub rallies: u32,
    /// Weaker squads never rally.
    pub rally_strength: f32,

    // Support
    /// How far from its centre a support squad reaches.
    pub support_range: f32,
    /// Seconds between treatments. Each living support soldier treats one soldier.
    pub heal_interval: f32,
    /// Health restored by one treatment.
    pub heal_amount: f32,
    /// Share of full health up to which soldiers can be healed.
    pub heal_limit: f32,
    /// Suppression fades this many times faster near support.
    pub support_calm: f32,
    /// Extra morale recovery near support.
    pub support_recovery: f32,

    // Breacher
    /// Share of damage and suppression that gets through from the front.
    pub breacher_front_damage: f32,
    pub breacher_front_suppression: f32,

    // Siege
    pub siege_min_range: f32,
    /// Seconds a shell takes at no distance, and its speed over the ground after that.
    pub shell_rise: f32,
    pub shell_speed: f32,
    /// Radius of the blast. Damage falls to `blast_edge` of full at its rim.
    pub blast_radius: f32,
    pub blast_edge: f32,
    /// How far a shell may stray at full range; less when nearer.
    pub shell_scatter: f32,

    // Carrier
    /// A carrier halts for a squad this close that wants to board.
    pub carrier_wait: f32,
    /// How near its hull every soldier must be to get in.
    pub board_range: f32,
    /// Damage to each passenger when the carrier is destroyed.
    pub wreck_damage: f32,

    // Objectives
    pub capture_time: f32,
    /// How long a side must hold more than half of the objectives to win.
    pub hold_time: f32,
    /// A side collapses once every squad but its carriers is routed or below this strength.
    pub spent_strength: f32,

    // Officers
    /// Chance that an officer who falls is dead rather than wounded.
    pub officer_death: f32,
    /// Chance that the officer of a routed squad on the losing side is captured.
    pub officer_capture: f32,
}

impl Rules {
    pub const fn standard() -> Self {
        Self {
            cover: 0.5,
            cover_reach: 4.0,
            moving_accuracy: 0.6,
            suppressed_accuracy: 0.6,
            front_arc: 0.5,
            flank_armour: 0.5,
            flank_suppression: 2.0,
            flank_morale: 3.0,
            advance_firing_speed: 0.5,
            pinned_speed: 0.5,
            rout_speed: 1.2,
            infantry_turn: 6.0,
            walker_turn: 0.9,
            suppression_decay: 0.15,
            pinned: 0.7,
            casualty_morale: 0.6,
            walker_damage_morale: 1.0,
            officer_morale: 0.15,
            suppression_drain_from: 0.5,
            suppression_drain: 0.02,
            ally_rout: 0.1,
            ally_rout_range: 40.0,
            walker_loss_league: 0.15,
            walker_loss_synod: 0.25,
            walker_loss_range: 60.0,
            recovery: 0.02,
            recovery_limit: 0.5,
            recovery_delay: 3.0,
            ally_recovery: 0.01,
            ally_recovery_range: 25.0,
            loyalty_spread: 0.25,
            rout_below: 0.2,
            rally_at: 0.45,
            rallies: 1,
            rally_strength: 0.25,
            support_range: 16.0,
            heal_interval: 2.0,
            heal_amount: 3.0,
            heal_limit: 0.7,
            support_calm: 2.0,
            support_recovery: 0.02,
            breacher_front_damage: 0.8,
            breacher_front_suppression: 0.5,
            siege_min_range: 35.0,
            shell_rise: 1.5,
            shell_speed: 45.0,
            blast_radius: 6.0,
            blast_edge: 0.4,
            shell_scatter: 7.0,
            carrier_wait: 15.0,
            board_range: 3.0,
            wreck_damage: 45.0,
            capture_time: 10.0,
            hold_time: 110.0,
            spent_strength: 0.3,
            officer_death: 0.6,
            officer_capture: 0.3,
        }
    }
}
