//! Same controls on the start screen and in the chart guide.
use super::{Action, chart::*};
use crate::audio::{AudioSettings, UiSound};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub(super) struct Panel(bool);

pub(super) fn open(panel: Res<Panel>) -> bool {
    panel.0
}

fn row(c: &mut Chart, index: usize, title: &str, level: f32, muted: bool) {
    let y = 110. - index as f32 * 70.;
    let percent = (level * 100.).round() as i8;
    c.label(vec2(-336., y), 19., WHITE, title);
    c.center(vec2(297., y), 20., WHITE, format!("{percent}%"));
    for (x, delta, label) in [(-147., -10, "-"), (216., 10, "+")] {
        c.button(
            Rect::from_center_size(vec2(x, y), vec2(44., 40.)),
            Action::Volume(index, delta),
            label,
            false,
        );
    }
    let bar = Rect::from_center_size(vec2(35., y), vec2(290., 40.));
    let hover = c.mouse.filter(|&p| bar.contains(p)).map(|p| {
        let step = ((p.x - bar.min.x) / 29.).ceil().clamp(1., 10.) as i8 * 10;
        c.hover = Some(Action::Volume(index, step - percent));
        step
    });
    for tick in 1..=10 {
        let color = match hover {
            Some(goal) if tick * 10 <= goal => WHITE,
            Some(_) => BLUE,
            None if tick * 10 > percent => BLUE,
            None if muted => QUIET,
            None => LEAGUE,
        };
        let x = bar.min.x + (tick as f32 - 0.5) * 29.;
        c.rect(Rect::from_center_size(vec2(x, y), vec2(25., 24.)), color);
    }
}

pub(super) fn show(
    mut panel: ResMut<Panel>,
    mut c: ResMut<Chart>,
    mut mix: ResMut<AudioSettings>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut sounds: MessageWriter<UiSound>,
) {
    let clicked = buttons.just_pressed(MouseButton::Left);
    if !panel.0 {
        if clicked && matches!(c.hover, Some(Action::Sound)) {
            panel.0 = true;
            sounds.write(UiSound::Open);
        }
        return;
    }
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(770., 594.)), NAVY);
    c.ink.line(vec2(-385., 297.), vec2(385., 297.), 3., LEAGUE);
    c.label(vec2(-336., 238.), 34., WHITE, "Sound settings");
    c.label(
        vec2(-336., 187.),
        16.,
        QUIET,
        "Effects include battlefield ambience. Press M on any screen to mute.",
    );
    let levels = [
        ("Master", mix.master),
        ("Music", mix.music),
        ("Effects", mix.effects),
        ("Interface", mix.interface),
    ];
    for (i, (name, level)) in levels.into_iter().enumerate() {
        row(&mut c, i, name, level, mix.muted);
    }
    let (color, message) = if mix.save_failed {
        (
            SYNOD,
            "Could not save levels. Changes apply for this session only.",
        )
    } else if mix.muted {
        (
            SYNOD,
            "Muted for this session. Unmute to hear your changes.",
        )
    } else {
        (
            QUIET,
            "Click a bar or use - / +. Levels save automatically.",
        )
    };
    c.label(vec2(-336., -164.), 15., color, message);
    for (x, action, label) in [
        (
            -238.,
            Action::Mute,
            if mix.muted { "Unmute   M" } else { "Mute   M" },
        ),
        (0., Action::Restore, "Reset levels"),
        (238., Action::Done, "Back   Esc"),
    ] {
        c.button(
            Rect::from_center_size(vec2(x, -233.), vec2(196., 46.)),
            action,
            label,
            matches!(action, Action::Done),
        );
    }
    if keys.just_pressed(KeyCode::Escape) {
        panel.0 = false;
        return;
    }
    if !clicked {
        return;
    }
    match c.hover {
        Some(Action::Done) => panel.0 = false,
        Some(Action::Mute) if !keys.just_pressed(KeyCode::KeyM) => mix.muted = !mix.muted,
        Some(Action::Restore) => {
            *mix = AudioSettings {
                muted: mix.muted,
                ..default()
            };
            mix.save();
        }
        Some(Action::Volume(i, delta)) => {
            let m = &mut *mix;
            let value = ((levels[i].1 * 100.).round() + delta as f32).clamp(0., 100.) / 100.;
            *[
                &mut m.master,
                &mut m.music,
                &mut m.effects,
                &mut m.interface,
            ][i] = value;
            m.save();
        }
        _ => return,
    }
    sounds.write(UiSound::Click);
}
