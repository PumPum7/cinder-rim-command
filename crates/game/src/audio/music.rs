//! Music, ambience and ending stings: which play on which screen, and the fades between.
use super::{AudioSettings, PLAYER};
use crate::Screen;
use crate::session::BattleSession;
use bevy::audio::Volume;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    Battle,
    Highwater,
    Surge,
    Orbit,
    Galaxy,
    Ambience,
    Victory,
    Defeat,
}

impl Track {
    const ALL: [Track; 8] = [
        Track::Battle,
        Track::Highwater,
        Track::Surge,
        Track::Orbit,
        Track::Galaxy,
        Track::Ambience,
        Track::Victory,
        Track::Defeat,
    ];

    /// File, linear gain, looped, seconds to fade in, seconds to fade out.
    fn spec(self) -> (&'static str, f32, bool, f32, f32) {
        match self {
            Track::Battle => ("music_battle", 0.32, true, 1.5, 1.5),
            Track::Highwater => ("music_highwater", 0.29, true, 1.5, 1.5),
            Track::Surge => ("music_highwater", 0.34, true, 1.5, 1.5),
            Track::Orbit => ("music_orbit", 0.48, true, 1.5, 1.5),
            Track::Galaxy => ("music_galaxy", 0.55, true, 1.5, 1.5),
            Track::Ambience => ("amb_battlefield", 0.50, true, 2.0, 1.5),
            Track::Victory => ("sting_victory", 0.80, false, 0.02, 0.8),
            Track::Defeat => ("sting_defeat", 0.80, false, 0.02, 0.8),
        }
    }
}

/// Position in a fade, from 0 (silent) to 1, and where it is heading.
#[derive(Component)]
pub struct Fade {
    level: f32,
    target: f32,
}

#[derive(Resource)]
pub struct Tracks(HashMap<Track, Handle<AudioSource>>);

pub fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Tracks(
        Track::ALL.into_iter().map(|t| (t, assets.load(format!("audio/{}.flac", t.spec().0)))).collect(),
    ));
}

/// Starts what should be playing and sends the rest towards silence.
///
/// - Highwater: Undertow, the 7/8 battle cue at the breach, then a faster reprise.
/// - Ordinary battle in progress: battle track and ambience.
/// - Battle over: ambience and one sting. A draw is not a win, so it gets the defeat sting.
/// - Fleet replay: orbit cue. Other screens: galaxy track.
pub fn choose_tracks(
    screen: Res<State<Screen>>,
    orbit: Res<crate::galaxy::OrbitPlayback>,
    session: Res<BattleSession>,
    tracks: Res<Tracks>,
    mut playing: Query<(&Track, &mut Fade)>,
    mut commands: Commands,
) {
    let wanted: &[Track] = match (screen.get(), session.battle.outcome()) {
        (Screen::Battle, None) if session.battle.highwater() => match session.battle.stage() {
            1 => &[Track::Highwater, Track::Ambience],
            2 => &[Track::Battle, Track::Ambience],
            _ => &[Track::Surge, Track::Ambience],
        },
        (Screen::Battle, None) => &[Track::Battle, Track::Ambience],
        (Screen::Battle, Some(winner)) if winner == Some(PLAYER) => &[Track::Ambience, Track::Victory],
        (Screen::Battle, Some(_)) => &[Track::Ambience, Track::Defeat],
        (Screen::Galaxy, _) if orbit.0 => &[Track::Orbit],
        _ => &[Track::Galaxy],
    };
    let mut live = Vec::new();
    for (track, mut fade) in &mut playing {
        if wanted.contains(track) {
            // Reverse a loop's fade on quick returns rather than stacking two copies.
            // Stings are one-shots and need a new start for each result.
            if track.spec().2 || fade.target > 0.0 {
                fade.target = 1.0;
                live.push(*track);
            }
        } else {
            fade.target = 0.0;
        }
    }
    for track in wanted.iter().filter(|t| !live.contains(t)) {
        let (_, _, looped, ..) = track.spec();
        debug!("start {track:?}");
        let mode = if looped { PlaybackSettings::LOOP } else { PlaybackSettings::ONCE };
        // A whole tone up for the final assault (~108 dotted quarters/min).
        let speed = if *track == Track::Surge { 2f32.powf(2.0 / 12.0) } else { 1.0 };
        commands.spawn((
            AudioPlayer::new(tracks.0[track].clone()),
            mode.with_speed(speed).with_volume(Volume::Linear(0.0)),
            *track,
            Fade { level: 0.0, target: 1.0 },
        ));
    }
}

pub fn fade(
    time: Res<Time<Real>>,
    settings: Res<AudioSettings>,
    mut playing: Query<(Entity, &Track, &mut Fade, Option<&mut AudioSink>)>,
    mut commands: Commands,
) {
    for (entity, track, mut fade, sink) in &mut playing {
        let (_, volume, looped, fade_in, fade_out) = track.spec();
        let step = time.delta_secs() / if fade.target > fade.level { fade_in } else { fade_out };
        fade.level = if fade.target > fade.level {
            (fade.level + step).min(fade.target)
        } else {
            (fade.level - step).max(fade.target)
        };
        if fade.level <= 0.0 && fade.target <= 0.0 {
            commands.entity(entity).despawn();
        } else if let Some(mut sink) = sink {
            // Matched sine/cosine ramps keep power steady across score changes.
            let ambience = *track == Track::Ambience;
            let bus = if ambience { settings.effects } else { settings.music };
            let gain = if looped && !ambience {
                (fade.level * std::f32::consts::FRAC_PI_2).sin()
            } else {
                fade.level * fade.level
            };
            sink.set_volume(Volume::Linear(volume * gain * bus * settings.gain()));
        }
    }
}
