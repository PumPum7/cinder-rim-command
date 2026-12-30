//! Runs the simulation. Views read `BattleSession` and `SimEvent`; only orders change the battle.
use crate::Screen;
use bevy::prelude::*;

#[derive(Resource)]
pub struct BattleSession {
    pub battle: sim::Battle,
    pub paused: bool,
    pub briefing: bool,
    pub speed: f32,
    /// Progress from the previous tick to the current one, from 0 to 1.
    pub alpha: f32,
    pub selected: Option<sim::SquadId>,
    pub time_limit_seconds: u32,
    initial: sim::BattleSetup,
    history: sim::History,
    seed: u64,
    elapsed: f32,
}

impl BattleSession {
    pub(crate) fn original_terrain(&self) -> &sim::Terrain {
        &self.initial.terrain
    }

    pub fn new(setup: sim::BattleSetup, seed: u64) -> Self {
        Self::with_history(setup, seed, sim::History::default())
    }

    /// Only practice battles picked from the menu open with a briefing.
    pub fn practice(setup: sim::BattleSetup, seed: u64) -> Self {
        Self {
            briefing: true,
            paused: true,
            ..Self::new(setup, seed)
        }
    }

    pub fn with_history(setup: sim::BattleSetup, seed: u64, history: sim::History) -> Self {
        let mut battle = sim::Battle::new(setup.clone(), seed);
        battle.set_player(sim::Side::League);
        battle.set_history(history.clone());
        Self {
            battle,
            history,
            time_limit_seconds: setup.time_limit_seconds,
            initial: setup,
            seed,
            paused: false,
            briefing: false,
            speed: 1.0,
            alpha: 0.0,
            selected: None,
            elapsed: 0.0,
        }
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub struct SimEvent(pub sim::Event);

#[derive(Message)]
pub struct RestartBattle;

pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SimEvent>()
            .add_message::<RestartBattle>()
            .insert_resource(BattleSession::new(sim::data::first_battle(), 1))
            .add_systems(
                PreUpdate,
                (restart, advance).chain().run_if(in_state(Screen::Battle)),
            );
    }
}

fn restart(
    mut requests: MessageReader<RestartBattle>,
    mut next: ResMut<NextState<Screen>>,
    mut session: ResMut<BattleSession>,
) {
    if requests.read().count() > 0 {
        *session = BattleSession::with_history(
            session.initial.clone(),
            session.seed,
            session.history.clone(),
        );
        next.set(Screen::Battle);
    }
}

fn advance(time: Res<Time>, mut session: ResMut<BattleSession>, mut out: MessageWriter<SimEvent>) {
    if session.paused || session.battle.outcome().is_some() || session.battle.pending().is_some() {
        return;
    }
    let tick = 1.0 / sim::TICKS_PER_SECOND as f32;
    session.elapsed += time.delta_secs().min(0.1) * session.speed;
    while session.elapsed >= tick {
        session.elapsed -= tick;
        session.battle.step();
        for event in session.battle.drain_events() {
            out.write(SimEvent(event));
        }
        if session.battle.outcome().is_some() || session.battle.pending().is_some() {
            // Show the exact decision frame. Resume from it, not the previous tick.
            session.elapsed = tick;
            session.alpha = 1.0;
            return;
        }
    }
    session.alpha = session.elapsed / tick;
}
