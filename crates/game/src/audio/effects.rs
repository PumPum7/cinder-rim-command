//! One-shot effects: battle events, walker footfalls and interface feedback.
use super::mix::{self, Group, Heard, Listener, Sfx};
use super::{AudioSettings, OrbitCue, OrbitSound, PLAYER, UiSound};
use crate::session::{BattleSession, SimEvent};
use bevy::audio::{SpatialScale, Volume};
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use sim::{EventKind, Pos, SquadId, UnitKind};

/// Metres a walker covers between footfalls.
const STRIDE: f32 = 2.6;

struct Sound {
    spec: mix::Spec,
    files: Vec<Handle<AudioSource>>,
    last: usize,
    /// Time before which it may not start again.
    ready: f32,
}

#[derive(Resource)]
pub struct Bank {
    sounds: HashMap<Sfx, Sound>,
    seed: u32,
}

impl Bank {
    /// 0 to 1. Variation only; the simulation never sees it.
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
}

pub fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let sounds = Sfx::all()
        .into_iter()
        .map(|sfx| {
            let spec = sfx.spec();
            let files = if spec.variants == 0 {
                vec![assets.load(format!("audio/{}.flac", spec.stem))]
            } else {
                (1..=spec.variants).map(|v| assets.load(format!("audio/{}_{v}.flac", spec.stem))).collect()
            };
            (sfx, Sound { spec, files, last: 0, ready: 0.0 })
        })
        .collect();
    commands.insert_resource(Bank { sounds, seed: 0x9E37_79B9 });
}

/// Everything needed to start a sound.
#[derive(SystemParam)]
pub struct Player<'w, 's> {
    commands: Commands<'w, 's>,
    bank: ResMut<'w, Bank>,
    settings: Res<'w, AudioSettings>,
    time: Res<'w, Time<Real>>,
    voices: Query<'w, 's, &'static Group>,
    cameras: Query<'w, 's, &'static GlobalTransform, With<Camera3d>>,
    /// Voices started in this system run, which the query cannot see yet.
    started: Local<'s, Vec<Group>>,
}

impl Player<'_, '_> {
    fn listener(&self) -> Listener {
        self.cameras.iter().next().map(Listener::from_camera).unwrap_or_default()
    }

    /// Starts the sound unless it is inaudible, started too recently or its group is full.
    fn play(&mut self, sfx: Sfx, heard: Heard) {
        self.start(sfx, heard);
    }

    fn start(&mut self, sfx: Sfx, heard: Heard) -> Option<Entity> {
        let now = self.time.elapsed_secs();
        let group = self.bank.sounds[&sfx].spec.group;
        let bus = if group == Group::Interface { self.settings.interface } else { self.settings.effects };
        let gain = bus * self.settings.gain();
        if gain == 0.0 {
            return None;
        }
        let busy = self.voices.iter().chain(self.started.iter()).filter(|g| **g == group).count();
        if heard.gain < mix::AUDIBLE || now < self.bank.sounds[&sfx].ready || busy >= group.voices() {
            return None;
        }
        let rolls = [self.bank.random(), self.bank.random(), self.bank.random()];
        let sound = self.bank.sounds.get_mut(&sfx).expect("every sound is loaded");
        sound.ready = now + sound.spec.gap;
        // Never the same file twice running when there is a choice.
        let count = sound.files.len();
        if count > 1 {
            sound.last = (sound.last + 1 + (rolls[0] * (count - 1) as f32) as usize) % count;
        }
        let spec = &sound.spec;
        let level = 10f32.powf((rolls[1] * 2.0 - 1.0) * spec.level_db / 20.0);
        let (position, makeup) = mix::place(heard.pan);
        // A crowded mix turns new sounds down, as there is no limiter on the output.
        let crowd = 1.0 / (1.0 + (self.voices.iter().count() + self.started.len()) as f32 / mix::CROWD).sqrt();
        let entity = self
            .commands
            .spawn((
                AudioPlayer::new(sound.files[sound.last].clone()),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::Linear(spec.volume * level * heard.gain * makeup * crowd * gain))
                    .with_speed(1.0 + (rolls[2] * 2.0 - 1.0) * spec.pitch)
                    .with_spatial(true)
                    .with_spatial_scale(SpatialScale::new(1.0)),
                Transform::from_translation(position),
                group,
            ))
            .id();
        self.started.push(group);
        debug!("play {sfx:?} gain {:.2} pan {:+.2} crowd {crowd:.2}", heard.gain, heard.pan);
        Some(entity)
    }
}

#[derive(Component)]
pub struct Flyby {
    start: u32,
    from: Pos,
    to: Pos,
}

/// Move the emitter along the same six-second line as the ship. Keep the
/// Doppler break over midfield even when orders pause the simulation.
pub fn flybys(
    screen: Res<State<crate::Screen>>,
    session: Res<BattleSession>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut flying: Query<(Entity, &Flyby, &mut Transform, Option<&SpatialAudioSink>)>,
    mut commands: Commands,
) {
    let listener = cameras.iter().next().map(Listener::from_camera).unwrap_or_default();
    for (entity, flight, mut transform, sink) in &mut flying {
        let age = session.battle.tick().checked_sub(flight.start).unwrap_or(sim::GUNSHIP_DURATION);
        if *screen.get() != crate::Screen::Battle || session.battle.outcome().is_some() || age >= sim::GUNSHIP_DURATION
        {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (age as f32 + session.alpha) / sim::GUNSHIP_DURATION as f32;
        let pos = flight.from + (flight.to - flight.from) * t;
        transform.translation = mix::place(listener.hear(pos).pan).0;
        if let Some(sink) = sink {
            if session.paused || session.battle.pending().is_some() {
                sink.pause();
            } else {
                if sink.speed() != session.speed {
                    sink.set_speed(session.speed);
                }
                if sink.is_paused() {
                    sink.play();
                }
            }
        }
    }
}

pub fn orbit(mut cues: MessageReader<OrbitSound>, mut player: Player) {
    player.started.clear();
    for &OrbitSound(cue, pan) in cues.read() {
        let (sfx, gain) = match cue {
            OrbitCue::Bolt => (Sfx::Fire(sim::Side::League, UnitKind::Skirmisher), 0.52),
            OrbitCue::Impact => (Sfx::ImpactHull, 0.64),
            OrbitCue::Explosion => (Sfx::Explosion, 0.52),
            OrbitCue::Launch => (Sfx::ShipApproach, 0.68),
        };
        player.play(sfx, Heard { gain, pan });
    }
}

/// Remember which approaches started: changing speed can move the same landing
/// into and out of the two-second window before the arrival event.
#[derive(Default)]
pub struct Approaches {
    tick: u32,
    started: Vec<SquadId>,
}

impl Approaches {
    fn update(&mut self, session: &BattleSession, listener: &Listener, offer: &mut impl FnMut(Sfx, Heard)) {
        let battle = &session.battle;
        let tick = battle.tick();
        if tick == self.tick {
            return;
        }
        if tick < self.tick {
            self.started.clear();
        }
        self.tick = tick;
        if battle.outcome().is_some() || battle.pending().is_some() || session.paused {
            return;
        }
        let lead = (2.0 * session.speed * sim::TICKS_PER_SECOND as f32).round() as u32;
        for squad in battle.squads() {
            let id = squad.setup.id;
            let Some(arrival) = battle.arrival_tick(id) else { continue };
            if arrival.saturating_sub(tick) <= lead && !self.started.contains(&id) {
                self.started.push(id);
                offer(Sfx::ShipApproach, listener.hear(squad.setup.pos));
            }
        }
    }
}

/// Turns simulation events into sound. Of all the shots of one weapon in a frame only the
/// loudest is played; the rest would be masked and would use up voices.
pub fn battle_events(
    mut events: MessageReader<SimEvent>,
    session: Res<BattleSession>,
    mut approaches: Local<Approaches>,
    mut player: Player,
) {
    player.started.clear();
    let listener = player.listener();
    let mut loudest: HashMap<Sfx, Heard> = HashMap::default();
    let mut offer = |sfx: Sfx, heard: Heard| {
        let best = loudest.entry(sfx).or_insert(heard);
        if heard.gain > best.gain {
            *best = heard;
        }
    };
    approaches.update(&session, &listener, &mut offer);
    let mut signals = Vec::new();
    let squad = |id: SquadId| session.battle.squad(id);
    for SimEvent(event) in events.read() {
        match event.kind {
            EventKind::Shot { squad: shooter, target, from, to, hit, .. } => {
                let Some(shooter) = squad(shooter) else { continue };
                offer(Sfx::Fire(shooter.setup.side, shooter.setup.kind), listener.hear(from));
                let struck = squad(target).map(|s| s.setup.kind);
                let impact = match (shooter.setup.kind, hit, struck) {
                    (UnitKind::Walker, _, _) => Sfx::ImpactBlast,
                    (_, true, Some(kind)) if kind.is_vehicle() => Sfx::ImpactHull,
                    (_, true, _) => Sfx::ImpactBody,
                    (_, false, _) => Sfx::ImpactGround,
                };
                offer(impact, listener.hear(to));
            }
            EventKind::Casualty { squad: id, pos, .. } => {
                if squad(id).is_some_and(|s| s.setup.kind.is_vehicle()) {
                    offer(Sfx::Explosion, listener.hear(pos));
                }
            }
            EventKind::ShellLaunched { squad: id, from, .. } => {
                let Some(s) = squad(id) else { continue };
                offer(Sfx::Fire(s.setup.side, UnitKind::Siege), listener.hear(from));
            }
            EventKind::ShellLanded { pos, .. } => offer(Sfx::ShellLanded, listener.hear(pos)),
            EventKind::Healed { pos, .. } => offer(Sfx::Heal, listener.hear(pos)),
            EventKind::Loaded { carrier, .. } => {
                let Some(s) = squad(carrier) else { continue };
                offer(Sfx::Load, listener.hear(s.centre()));
            }
            EventKind::Unloaded { pos, .. } => offer(Sfx::Unload, listener.hear(pos)),
            EventKind::CoverDestroyed { pos, .. } => offer(Sfx::CoverCollapse, listener.hear(pos)),
            EventKind::GunshipRun { from, to, .. } => {
                let gain = listener.hear(from + (to - from) * 0.5).gain.max(0.58);
                let heard = Heard { gain, pan: listener.hear(from).pan };
                if let Some(entity) = player.start(Sfx::Gunship, heard) {
                    player.commands.entity(entity).insert(Flyby { start: event.tick, from, to });
                }
            }
            EventKind::Reinforced { pos, .. } => {
                let heard = listener.hear(pos);
                offer(Sfx::ShipArrival, Heard { gain: heard.gain.max(0.45), ..heard });
            }
            EventKind::OrbitalImpact { pos, .. } => {
                let heard = listener.hear(pos);
                offer(Sfx::OrbitalImpact, Heard { gain: heard.gain.max(0.35), ..heard });
            }
            EventKind::OrbitalWarning { pos, .. } => {
                let heard = listener.hear(pos);
                signals.push((Sfx::OrbitalWarning, Heard { gain: heard.gain.max(0.75), ..heard }));
            }
            // The player must not miss these, however far away the camera is.
            EventKind::Routed { squad: id } | EventKind::Rallied { squad: id } => {
                let Some(s) = squad(id) else { continue };
                let heard = listener.hear(s.centre());
                let sfx = if matches!(event.kind, EventKind::Routed { .. }) { Sfx::Rout } else { Sfx::Rally };
                signals.push((sfx, Heard { gain: heard.gain.max(0.5), ..heard }));
            }
            EventKind::ObjectiveTaken { side, .. } => {
                signals.push((if side == PLAYER { Sfx::ObjectiveWon } else { Sfx::ObjectiveLost }, Heard::CENTRE));
            }
            // The ending sting belongs to the music.
            EventKind::Decided { .. }
            | EventKind::Asked { .. }
            | EventKind::Settled(_)
            | EventKind::Concluded(_)
            | EventKind::Surrendered { .. }
            | EventKind::PrizeExposed(_)
            | EventKind::PrizeClosed { .. }
            | EventKind::Ended { .. } => {}
        }
    }
    for (sfx, heard) in signals {
        player.play(sfx, heard);
    }
    // Loudest first, so that when a group is full the quiet ones are the ones dropped.
    let mut offers: Vec<(Sfx, Heard)> = loudest.into_iter().collect();
    offers.sort_by(|a, b| b.1.gain.total_cmp(&a.1.gain).then_with(|| format!("{:?}", a.0).cmp(&format!("{:?}", b.0))));
    for (sfx, heard) in offers {
        player.play(sfx, heard);
    }
}

type WalkerTravel = HashMap<(SquadId, usize), (Pos, f32)>;

/// Walkers have no step event, so footfalls are counted from the distance they cover.
pub fn walker_steps(
    session: Res<BattleSession>,
    mut travelled: Local<WalkerTravel>,
    mut last_tick: Local<u32>,
    mut player: Player,
) {
    let tick = session.battle.tick();
    if tick == *last_tick {
        return;
    }
    if tick < *last_tick {
        travelled.clear();
    }
    *last_tick = tick;
    player.started.clear();
    let listener = player.listener();
    for squad in session.battle.squads().iter().filter(|s| s.setup.kind == UnitKind::Walker) {
        for (index, walker) in squad.soldiers.iter().enumerate().filter(|(_, s)| s.health > 0.0) {
            let (last, distance) = travelled.entry((squad.setup.id, index)).or_insert((walker.pos, 0.0));
            *distance += walker.pos.distance(*last);
            *last = walker.pos;
            if *distance >= STRIDE {
                *distance %= STRIDE;
                player.play(Sfx::Step, listener.hear(walker.pos));
            }
        }
    }
}

pub struct CueState {
    tick: u32,
    selected: Option<SquadId>,
    paused: bool,
    orders: Vec<(SquadId, sim::Order)>,
}

/// Selection, orders, pause and resume, read from the session so that the interface does
/// not have to report them.
pub fn session_cues(
    session: Res<BattleSession>,
    mut cues: MessageWriter<UiSound>,
    mut known: Local<Option<CueState>>,
) {
    let orders: Vec<_> =
        session.battle.squads().iter().filter(|s| s.setup.side == PLAYER).map(|s| (s.setup.id, s.order)).collect();
    let now = CueState { tick: session.battle.tick(), selected: session.selected, paused: session.paused, orders };
    // Say nothing on the first frame or after a restart.
    if let Some(before) = known.as_ref().filter(|before| before.tick <= now.tick) {
        if now.selected != before.selected && now.selected.is_some() {
            cues.write(UiSound::Select);
        }
        if now.paused != before.paused {
            cues.write(if now.paused { UiSound::Pause } else { UiSound::Resume });
        }
        if now.orders != before.orders {
            cues.write(UiSound::Order);
        }
    }
    *known = Some(now);
}

pub fn interface(mut cues: MessageReader<UiSound>, mut player: Player) {
    player.started.clear();
    for cue in cues.read() {
        player.play(Sfx::Ui(*cue), Heard::CENTRE);
    }
}
