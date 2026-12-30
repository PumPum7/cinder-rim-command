//! The treaty hall. The standards are selectors; the ledger below belongs to one delegation.
mod standard;

use super::{Action, Desk, Page, chart::*};
use bevy::prelude::*;
use campaign::{ENVOYS, Envoy, Offer, Treaty};
use sim::Side::League;

const GOLD: Color = Color::srgb_u8(253, 210, 135);
const INK: Color = Color::srgb_u8(6, 16, 29);
const LEFT: f32 = -548.;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(vec2(x, y), vec2(w, h))
}

fn hall(c: &mut Chart, d: &Desk) {
    c.rect(rect(0., 0., 1152., 692.), INK);
    for y in [-345., 345.] {
        c.ink.line(vec2(-576., y), vec2(576., y), 2., GOLD);
    }
    c.label(
        vec2(LEFT, 315.),
        14.,
        GOLD,
        format!("LEAGUE EMBASSY  /  TURN {:02}", d.game.turn()),
    );
    c.label(vec2(LEFT, 278.), 31., WHITE, "Treaty hall");
    for (x, label, value) in [
        (-219., "MATERIEL", d.game.materiel(League).to_string()),
        (
            -85.,
            "REPUTATION",
            format!("{:+}", d.game.reputation(League)),
        ),
        (
            61.,
            "PACT INCOME",
            format!("{:+} / turn", d.game.treaty_income(League)),
        ),
    ] {
        c.label(vec2(x, 309.), 14., QUIET, label);
        c.label(vec2(x, 280.), 22., WHITE, value);
    }
    c.button(
        rect(312., 294., 154., 42.),
        Action::Page(Page::Homefront(0)),
        "Homefront",
        false,
    );
    c.button(
        rect(472., 294., 152., 42.),
        Action::Page(Page::Inspect),
        "Back to chart",
        false,
    );
}

// The chart uses Bevy's monospace font. Keep dynamic treaty terms and names inside their columns.
fn line(c: &mut Chart, p: Vec2, width: f32, size: f32, color: Color, text: impl Into<String>) {
    let text = text.into();
    let fit = width / (text.chars().count().max(1) as f32 * 0.61);
    c.label(p, size.min(fit), color, text);
}

fn delegation(c: &mut Chart, envoy: &Envoy, active: bool) {
    let x = LEFT + 277. * envoy.index as f32;
    let tab = rect(x + 132.5, 180., 265., 136.);
    let hot = c.mouse.is_some_and(|p| tab.contains(p));
    if hot {
        c.hover = Some(Action::Page(Page::Embassy(envoy.index)));
    }
    if c.focus == Some(Action::Page(Page::Embassy(envoy.index))) {
        c.rect(tab.inflate(3.), super::tour::GOLD);
    }
    c.rect(tab, if hot { BLUE } else { NAVY });
    let accent = standard::draw(&mut c.ink, vec2(x + 54., 187.), envoy.index);
    if active {
        c.rect(tab, accent.with_alpha(0.10));
        c.ink
            .line(tab.min, tab.min + Vec2::X * tab.width(), 3., accent);
        let p = tab.min + Vec2::X * 132.5;
        c.ink.tri(
            [p - Vec2::X * 7., p + Vec2::X * 7., p - Vec2::Y * 7.],
            accent,
        );
    }
    let at = |y| vec2(x + 108., y);
    line(c, at(225.), 149., 18., WHITE, envoy.name);
    line(
        c,
        at(197.),
        149.,
        15.,
        accent,
        format!("{} {:+}", envoy.mood, envoy.standing),
    );
    // Neutral is the central tick; never hide a negative standing behind an empty bar.
    let mid = at(179.) + Vec2::X * 72.;
    c.ink
        .line(at(179.), mid + Vec2::X * 72., 4., QUIET.with_alpha(0.25));
    c.ink.line(
        mid,
        mid + Vec2::X * (envoy.standing as f32 * 0.72),
        5.,
        if envoy.standing < 0 { SYNOD } else { accent },
    );
    c.ink
        .line(mid - Vec2::Y * 5., mid + Vec2::Y * 5., 1.5, WHITE);
    let status = if envoy.embargo > 0 {
        format!("Embargo: {}t", envoy.embargo)
    } else if envoy.treaty == Treaty::None {
        "No pact".to_string()
    } else {
        format!("{} / {}t", envoy.treaty.label(), envoy.turns)
    };
    line(
        c,
        at(156.),
        149.,
        15.,
        if envoy.embargo > 0 { SYNOD } else { WHITE },
        status,
    );
    line(
        c,
        at(132.),
        149.,
        14.,
        QUIET,
        format!("Standing {:+}/t", envoy.trend),
    );
}

fn confirm_breach(c: &mut Chart, envoy: &Envoy, effect: &str) {
    c.rect(rect(-189., -164., 718., 292.), SYNOD.with_alpha(0.06));
    c.ink.line(vec2(LEFT, -18.), vec2(170., -18.), 2., SYNOD);
    c.label(
        vec2(-526., -58.),
        22.,
        SYNOD,
        format!("Break treaty with {}?", envoy.name),
    );
    line(c, vec2(-526., -106.), 674., 16., WHITE, effect);
    c.label(
        vec2(-526., -143.),
        16.,
        WHITE,
        "They impose an embargo. Their worlds under your rule revolt.",
    );
    c.label(
        vec2(-526., -180.),
        16.,
        WHITE,
        "Any peace talks end immediately.",
    );
    // Put the destructive target across the page, away from the original click.
    c.button(
        rect(-428., -253., 196., 44.),
        Action::Page(Page::Embassy(envoy.index)),
        "Keep treaty",
        true,
    );
    let confirm = rect(31., -253., 228., 44.);
    c.button(
        confirm,
        Action::Negotiate(envoy.index, Offer::Renounce),
        "Confirm breach",
        false,
    );
    c.rect(confirm, SYNOD.with_alpha(0.24));
}

fn ledger(c: &mut Chart, d: &Desk, envoy: &Envoy, confirming: bool) {
    let [a, b] = envoy.homes;
    line(
        c,
        vec2(LEFT, 88.),
        719.,
        16.,
        GOLD,
        format!("{}   /   {} + {}", envoy.speaker, d.name(a), d.name(b)),
    );
    line(c, vec2(LEFT, 66.), 719., 15., QUIET, envoy.about);
    line(c, vec2(LEFT, 44.), 719., 15., WHITE, envoy.interest);
    let rival = d.game.envoy(League, envoy.rival).expect("fixed rival");
    line(
        c,
        vec2(LEFT, 22.),
        719.,
        14.,
        QUIET,
        format!(
            "Rival: {}    /    Synod: {}    /    One deal per power per turn",
            rival.name,
            envoy.enemy_treaty.label()
        ),
    );

    let mut offers = d.game.offers(League, envoy.index);
    if confirming
        && let Some(view) = offers
            .iter()
            .find(|view| matches!(view.offer, Offer::Renounce) && view.blocked.is_none())
    {
        return confirm_breach(c, envoy, &view.effect);
    }
    // Never shift the breach action under a just-signed offer on a second click.
    offers.sort_by_key(|view| matches!(view.offer, Offer::Renounce));
    for (i, view) in offers.into_iter().enumerate() {
        let danger = matches!(view.offer, Offer::Renounce);
        let y = if danger { -303. } else { -23. - i as f32 * 56. };
        let button = rect(LEFT + 67., y, 134., 40.);
        let ready = view.blocked.is_none();
        let tint = if danger { SYNOD } else { LEAGUE };
        c.ink
            .line(vec2(LEFT, y + 28.), vec2(171., y + 28.), 1., BLUE);
        if ready {
            c.button(
                button,
                if danger {
                    Action::Page(Page::Embassy(ENVOYS + envoy.index))
                } else {
                    Action::Negotiate(envoy.index, view.offer)
                },
                view.offer.label(),
                !danger,
            );
            if danger {
                c.rect(button, SYNOD.with_alpha(0.24));
                c.ink.line(
                    button.min,
                    button.min + Vec2::Y * button.height(),
                    4.,
                    SYNOD,
                );
            }
        } else {
            c.rect(button, NAVY);
            c.center(button.center(), 15., QUIET, view.offer.label());
        }
        let cost = format!("{} mat.", view.cost);
        c.center(vec2(-375., y), 14., if ready { WHITE } else { QUIET }, cost);
        line(
            c,
            vec2(-335., y + 10.),
            506.,
            15.,
            if danger { SYNOD } else { WHITE },
            view.effect,
        );
        line(
            c,
            vec2(-335., y - 11.),
            506.,
            14.,
            if ready { tint } else { QUIET },
            view.blocked.unwrap_or_else(|| {
                if danger {
                    "Review consequences before breaking this pact".into()
                } else {
                    let balance = d.game.materiel(League).saturating_sub(view.cost);
                    format!("Ready   /   {balance} materiel left after payment")
                }
            }),
        );
    }
}

fn peace(c: &mut Chart, d: &Desk) {
    let view = d.game.concord(League);
    c.rect(rect(377., -115., 364., 430.), NAVY);
    c.label(vec2(213., 76.), 20., GOLD, "Concord");
    c.label(
        vec2(345., 76.),
        15.,
        WHITE,
        format!("Talks   {} / {}", view.progress, view.needed),
    );
    c.ink.line(vec2(213., 54.), vec2(541., 54.), 4., BLUE);
    let ratio = view.progress as f32 / view.needed.max(1) as f32;
    c.ink
        .line(vec2(213., 54.), vec2(213. + ratio * 328., 54.), 4., GOLD);
    for (i, term) in view.terms.iter().enumerate() {
        let y = 31. - 50. * i as f32;
        let p = vec2(220., y);
        let color = if term.met { LEAGUE } else { QUIET };
        if term.met {
            c.ink.line(p - Vec2::X * 6., p - Vec2::Y * 5., 2.5, color);
            c.ink.line(p - Vec2::Y * 5., p + vec2(8., 6.), 2.5, color);
        } else {
            c.ink.arc(p, 5., 0., std::f32::consts::TAU, 1.5, color);
        }
        line(c, vec2(240., y), 304., 16., color, term.label);
        line(c, vec2(240., y - 20.), 304., 14., WHITE, &term.detail);
    }
    c.ink.line(vec2(213., -259.), vec2(541., -259.), 1., BLUE);
    let hint = if view.talking {
        "A miss at zero ends talks."
    } else {
        "Open talks with The Escrow."
    };
    c.label(vec2(213., -281.), 15., GOLD, hint);
    line(
        c,
        vec2(213., -307.),
        328.,
        15.,
        WHITE,
        format!("All terms +1, miss -1. Win at {}.", view.needed),
    );
}

pub(super) fn draw(c: &mut Chart, d: &Desk, index: usize) {
    if d.tour == super::tour::Tour::Embassy && index < ENVOYS {
        let (target, tip) = if index == 0 {
            (
                Page::Embassy(1),
                "Select the Lane Keepers flag to compare terms. No deal required.",
            )
        } else {
            (
                Page::Inspect,
                "A charter pays each turn but protects their free worlds. Back to chart when ready.",
            )
        };
        c.focus = Some(Action::Page(target));
        c.center(
            vec2(0., 358.),
            15.,
            super::tour::GOLD,
            format!("GUIDE   3/5    /    {tip}"),
        );
    }
    hall(c, d);
    // The second bank of Embassy pages reviews a breach for the corresponding envoy.
    // Once the treaty is gone the review falls back to the ordinary ledger.
    let selected = index % ENVOYS;
    let confirming = index / ENVOYS == 1;
    for i in 0..ENVOYS {
        let envoy = d.game.envoy(League, i).expect("known delegation");
        delegation(c, &envoy, selected == i);
        if selected == i {
            ledger(c, d, &envoy, confirming);
        }
    }
    peace(c, d);
}
