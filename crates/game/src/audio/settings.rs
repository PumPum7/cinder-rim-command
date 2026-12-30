//! Volume levels persist separately from the campaign. Mute lasts until exit.
use super::mix::Group;
use crate::paths;
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Resource, Clone, Copy, Debug)]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub interface: f32,
    pub muted: bool,
    pub save_failed: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master: 1.,
            music: 1.,
            effects: 1.,
            interface: 1.,
            muted: false,
            save_failed: false,
        }
    }
}

impl AudioSettings {
    pub(super) fn gain(&self) -> f32 {
        if self.muted { 0. } else { self.master }
    }

    pub(super) fn load() -> Self {
        let Ok(text) = paths::load("volume.txt") else {
            return Self::default();
        };
        let mut values = text.split_whitespace();
        let levels: [Option<f32>; 4] = std::array::from_fn(|_| {
            values
                .next()?
                .parse::<u8>()
                .ok()
                .filter(|n| *n <= 100)
                .map(|n| n as f32 / 100.)
        });
        match levels {
            [Some(master), Some(music), Some(effects), Some(interface)]
                if values.next().is_none() =>
            {
                Self {
                    master,
                    music,
                    effects,
                    interface,
                    ..default()
                }
            }
            _ => Self::default(),
        }
    }

    pub fn save(&mut self) {
        let [a, b, c, d] = [self.master, self.music, self.effects, self.interface]
            .map(|v| (v * 100.).round() as u8);
        let result = paths::save("volume.txt", &format!("{a} {b} {c} {d}\n"));
        self.save_failed = result.is_err();
        if let Err(error) = result {
            warn!("Could not save volume settings: {error}");
        }
    }
}

pub(super) fn toggle_mute(
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<AudioSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    voices: Query<(Entity, &Group)>,
    mut commands: Commands,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        settings.muted = !settings.muted;
    }
    if !settings.is_changed() {
        return;
    }
    const MUTED: &str = "  [Muted]";
    for mut window in &mut windows {
        let title = window.title.trim_end_matches(MUTED);
        window.title = if settings.muted {
            format!("{title}{MUTED}")
        } else {
            title.into()
        };
    }
    // Remove queued one-shots too: a late-loading asset has no sink yet.
    for (entity, group) in &voices {
        let level = if *group == Group::Interface {
            settings.interface
        } else {
            settings.effects
        };
        if settings.gain() * level == 0. {
            commands.entity(entity).despawn();
        }
    }
}
