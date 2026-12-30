//! Sound effects and music. Files, triggers and levels are specified in docs/audio.md.
//!
//! Other modules need only two things from here: send a [`UiSound`] message for interface
//! feedback, and change [`AudioSettings`] for volume controls. Everything else is driven
//! by `SimEvent`, `BattleSession` and the active `Screen`.
mod effects;
mod mix;
mod music;
mod settings;

pub use settings::AudioSettings;

use bevy::prelude::*;

/// The side the player commands. Decides which objective and ending sounds play.
pub const PLAYER: sim::Side = sim::Side::League;

/// Interface feedback. Selection, orders, pause and resume are detected from
/// `BattleSession` and need no message.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(dead_code)] // Sent by the interface and galaxy screens.
pub enum UiSound {
    Click,
    Hover,
    Select,
    Order,
    /// The action is not available.
    Deny,
    Pause,
    Resume,
    /// A panel opens.
    Open,
    /// A lasting decision is waiting for the player.
    Decision,
}

/// Tactical replay cues use projected screen pan instead of a ground camera.
#[derive(Clone, Copy)]
pub(crate) enum OrbitCue {
    Bolt,
    Impact,
    Explosion,
    Launch,
}

#[derive(Message)]
pub(crate) struct OrbitSound(pub OrbitCue, pub f32);

pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<UiSound>()
            .add_message::<OrbitSound>()
            .insert_resource(AudioSettings::load())
            .add_systems(Startup, (effects::load, music::load, spawn_listener))
            .add_systems(
                Update,
                (
                    settings::toggle_mute,
                    (effects::battle_events, effects::walker_steps, effects::session_cues)
                        .run_if(in_state(crate::Screen::Battle)),
                    effects::flybys,
                    effects::orbit,
                    effects::interface,
                    music::choose_tracks,
                    music::fade,
                )
                    .chain(),
            );
    }
}

/// Ears for panned effects. They never move: `effects` places each sound relative to
/// them, so the camera must not carry a `SpatialListener` of its own.
fn spawn_listener(mut commands: Commands) {
    commands.spawn((SpatialListener::new(mix::EAR_GAP), Transform::IDENTITY));
}
