//! The two orbits use the same faceted worlds and live lanes as the chart.
use super::{Action, Desk, chart::*, dispatch::voice};
use crate::{Screen, audio::UiSound, session::BattleSession};
use bevy::prelude::*;
use campaign::Difficulty;
use std::f32::consts::TAU;

const STRINGS: &str = include_str!("../../../../assets/text/game.txt");

fn orbit(c: &mut Chart, origin: Vec2, radius: f32, phase: f32, color: Color, front: bool) {
    let at = |angle: f32| {
        origin + Mat2::from_angle(0.37) * vec2(angle.cos(), angle.sin() * 0.32) * radius
    };
    for i in 0..96 {
        if (i >= 48) != front {
            continue;
        }
        let angle = i as f32 * TAU / 96.;
        c.ink.line(
            at(angle),
            at(angle + TAU / 96.),
            1.8,
            color.with_alpha(0.54),
        );
    }
    if (phase.sin() < 0.) == front {
        let p = at(phase);
        c.ink
            .disk(p, 25., color.with_alpha(0.28), color.with_alpha(0.));
        c.ink.disk(p, 5., WHITE, color);
    }
}

fn cover(c: &mut Chart, t: f32) {
    let r = (c.half.x * 0.326).min(c.half.y * 0.58);
    let p = vec2(c.half.x * 0.49, c.half.y * 0.06);
    let orbits = [
        (r * 1.38, t * 0.17 + 2.7, LEAGUE),
        (r * 1.78, 5.3 - t * 0.094, SYNOD),
    ];
    c.ink
        .disk(p, r * 2.15, LEAGUE.with_alpha(0.2), LEAGUE.with_alpha(0.));
    for (radius, phase, color) in orbits {
        orbit(c, p, radius, phase, color, false);
    }
    c.ink.globe(p, r, 0);
    c.ink.arc(p, r + 5., 0.4, 3.8, 2., LEAGUE);
    c.ink.arc(p, r + 12., 3.8, 6.6, 1., SYNOD);
    for (radius, phase, color) in orbits {
        orbit(c, p, radius, phase, color, true);
    }
    let moon = p + vec2(-0.74, -0.76) * r;
    c.ink
        .disk(moon, r * 0.54, SYNOD.with_alpha(0.36), SYNOD.with_alpha(0.));
    c.ink.globe(moon, r * 0.29, 1);
    c.ink.arc(moon, r * 0.29 + 4., 0., TAU, 1.5, SYNOD);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn menu(
    mut c: ResMut<Chart>,
    mut d: ResMut<Desk>,
    t: Res<Time>,
    mut next: ResMut<NextState<Screen>>,
    mut session: ResMut<BattleSession>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut exit: MessageWriter<AppExit>,
    mut sounds: MessageWriter<UiSound>,
    mut failure: Local<Option<String>>,
    mut variant: Local<u32>,
    mut difficulty: Local<Difficulty>,
) {
    c.reset();
    cover(&mut c, t.elapsed_secs());
    let left = -c.half.x * 0.82;
    let title = voice(STRINGS, "game.title").unwrap_or("League / Synod");
    let (a, b) = title.rsplit_once(' ').unwrap_or((title, ""));
    let p = |y| vec2(left, y);
    c.ink.line(p(285.), p(285.) + Vec2::X * 72., 4., LEAGUE);
    c.label(p(219.), 76., WHITE, a.to_uppercase());
    c.label(p(142.), 76., LEAGUE, b.to_uppercase());
    let tagline = voice(STRINGS, "game.tagline").unwrap_or_default();
    for (i, s) in super::dispatch::wrap(tagline, 43).iter().enumerate() {
        c.label(p(72. - i as f32 * 24.), 17., QUIET, s);
    }
    c.button(
        Rect::from_center_size(p(-12.) + Vec2::X * 242., vec2(484., 44.)),
        Action::GuideCampaign,
        "Guided first campaign",
        true,
    );
    for (i, (action, title)) in [
        (Action::New, "New campaign"),
        (Action::Load, "Continue"),
        (Action::Practice, "First battle"),
        (Action::Descent, "Breakwater  /  8v8"),
        (Action::Highwater, "Highwater  /  12v12"),
        (Action::Exercise, "Fleet engagement"),
        (Action::Sound, "Sound settings"),
        (Action::Quit, "Quit"),
    ]
    .into_iter()
    .enumerate()
    {
        let center = p(-65. - 53. * (i / 2) as f32) + Vec2::X * (118. + 248. * (i % 2) as f32);
        let r = Rect::from_center_size(center, vec2(236., 44.));
        c.button(r, action, title, false);
        if matches!(action, Action::Highwater | Action::Exercise) {
            c.ink.line(r.min, r.min + Vec2::Y * r.height(), 3., SYNOD);
        }
    }
    c.label(
        p(-315.),
        14.,
        QUIET,
        format!("Command seed   {:02}", *variant + 1),
    );
    for (offset, change, label) in [(200., -1, "-"), (250., 1, "+")] {
        c.button(
            Rect::from_center_size(p(-315.) + Vec2::X * offset, vec2(40., 32.)),
            Action::Seed(change),
            label,
            false,
        );
    }
    c.button(
        Rect::from_center_size(p(-315.) + Vec2::X * 386., vec2(200., 32.)),
        Action::Difficulty,
        format!("Enemy: {:?}   >", *difficulty),
        false,
    );
    let hint = match c.hover {
        Some(Action::Difficulty) => match *difficulty {
            Difficulty::Cadet => "Cadet: cautious fleets. Click to change doctrine level.",
            Difficulty::Standard => "Standard: coordinated fleets. Click to change difficulty.",
            Difficulty::Veteran => "Veteran: adaptive targeting. No damage bonuses.",
        },
        Some(Action::GuideCampaign) => "Start a new war with step-by-step help. Skip anytime.",
        Some(Action::New) => "Start a new campaign without the guide.",
        Some(Action::Descent) => "Dropships and orbital strikes. F2 follows the action.",
        Some(Action::Highwater) => "Learn the 12v12 battle with a guided first order.",
        Some(Action::Exercise) => "Watch the admirals fight. Seed selects the engagement.",
        Some(Action::Seed(_)) => "Different seeds change the war, not its rules.",
        Some(Action::Practice) => "Learn to give orders in a guided practice battle.",
        Some(Action::Sound) => "Set levels or press M to mute from any screen.",
        Some(Action::Load) => "Resume your last manual save.",
        _ => "Lead the Tidal League against the Cinder Synod.",
    };
    if let Some(message) = failure.as_ref() {
        for (i, line) in super::dispatch::wrap(message, 60)
            .iter()
            .take(2)
            .enumerate()
        {
            c.label(p(-267. - 17. * i as f32), 14., SYNOD, line);
        }
    } else {
        c.label(p(-277.), 16., QUIET, hint);
    }
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    *failure = None;
    match c.hover {
        Some(action @ (Action::New | Action::GuideCampaign)) => {
            *d = Desk::new((*variant + 1) as u64);
            d.game.set_difficulty(*difficulty);
            if action == Action::GuideCampaign {
                d.begin_tour();
            }
            next.set(Screen::Galaxy);
        }
        Some(Action::Difficulty) => {
            *difficulty = match *difficulty {
                Difficulty::Cadet => Difficulty::Standard,
                Difficulty::Standard => Difficulty::Veteran,
                Difficulty::Veteran => Difficulty::Cadet,
            };
            sounds.write(UiSound::Click);
            return;
        }
        Some(Action::Seed(delta)) => {
            *variant = (*variant as i32 + delta).rem_euclid(99) as u32;
            sounds.write(UiSound::Click);
            return;
        }
        Some(Action::Load) => {
            if !d.load() {
                *failure = Some(d.last_report.clone());
                sounds.write(UiSound::Deny);
                return;
            }
            next.set(Screen::Galaxy);
        }
        Some(Action::Exercise) => {
            *d = Desk::exercise((*variant + 1) as u64);
            next.set(Screen::Galaxy);
        }
        Some(Action::Highwater) => {
            *session = BattleSession::practice(sim::data::highwater(), (*variant + 1) as u64);
            next.set(Screen::Battle);
        }
        Some(Action::Descent) => {
            *session = BattleSession::practice(sim::data::descent(), 1);
            next.set(Screen::Battle);
        }
        Some(Action::Practice) => {
            *session = BattleSession::practice(sim::data::first_battle(), 1);
            next.set(Screen::Battle);
        }
        Some(Action::Quit) => {
            exit.write(AppExit::Success);
        }
        _ => return,
    }
    sounds.write(UiSound::Open);
}
