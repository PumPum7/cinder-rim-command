//! The Slack Bell. A motion belongs to one sitting; support and orders are always current.
use super::{Action, Desk, Page, chart::*, dispatch::wrap};
use bevy::prelude::*;
use campaign::{CommandError, CouncilView, Directive, Motion, Phase};
use sim::{Choice, Side::League};
use std::f32::consts::TAU;

const BRASS: Color = Color::srgb_u8(251, 205, 124);
const BRONZE: Color = Color::srgb_u8(148, 93, 44);
const INK: Color = Color::srgb_u8(6, 18, 30);
const GLASS: Color = Color::srgb_u8(15, 44, 58);
const LEFT: f32 = -542.;
const RIGHT: f32 = 116.;
const ACTS: [&str; 6] = ["I", "II", "III", "IV", "V", "VI"];
const BENCHES: [&str; 3] = ["Wards", "Yards", "Fleet"];

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_center_size(vec2(x, y), vec2(width, height))
}

/// The twelve knots of a ward's service surround the bell. Its lip sits at the waterline.
fn seal(c: &mut Chart) {
    let p = vec2(-490., 282.);
    let ink = &mut c.ink;
    ink.disk(p, 57., BRASS.with_alpha(0.23), BRASS.with_alpha(0.));
    ink.disk(p, 44., GLASS, INK);
    ink.arc(p, 45., 0., TAU, 1.3, BRONZE);
    ink.arc(p, 38., 0., TAU, 1.5, BRASS);
    for i in 0..12 {
        let v = Vec2::from_angle(TAU * i as f32 / 12.);
        ink.disk(p + v * 45., 2.7, WHITE, BRASS);
    }
    let at = |x, y| p + vec2(x, y);
    ink.arc(at(0., 20.), 5., 0., TAU, 3., BRASS);
    ink.disk(at(0., -13.), 5., BRASS, BRONZE);
    for sign in [-1., 1.] {
        let shade = if sign < 0. { BRASS } else { BRONZE };
        let shoulder = at(sign * 12., 11.);
        let rim = at(sign * 19., -8.);
        ink.tri([at(0., 19.), shoulder, at(0., -9.)], shade);
        ink.tri([at(0., -9.), shoulder, rim], shade);
        ink.line(at(0., 19.), shoulder, 1.7, BRASS);
        ink.line(shoulder, rim, 1.7, BRASS);
    }
    ink.line(at(-21., -9.), at(21., -9.), 4., BRASS);
    for (y, width) in [(-20., 23.), (-25., 15.), (-30., 7.)] {
        ink.line(at(-width, y), at(width, y), 1.8, LEAGUE);
    }
}

fn chamber(c: &mut Chart, d: &Desk, view: &CouncilView, index: usize) {
    c.rect(rect(0., 0., 1152., 692.), INK);
    c.rect(rect(-244., 0., 664., 452.), NAVY);
    // Gold rails and stepped corners frame the chamber, with a second rail for the order bench.
    for sign in [-1., 1.] {
        let y = sign * 345.;
        c.ink.line(vec2(-549., y), vec2(549., y), 2., BRASS);
        c.ink.line(
            vec2(-545., sign * 226.),
            vec2(545., sign * 226.),
            1.4,
            BRONZE,
        );
        for x in [-575., 575.] {
            c.ink
                .line(vec2(x * 0.955, y), vec2(x, y - sign * 26.), 2., BRASS);
            c.ink
                .line(vec2(x, y - sign * 26.), vec2(x, y - sign * 67.), 2., BRONZE);
        }
    }
    c.ink.line(vec2(88., 226.), vec2(88., -226.), 2., BRONZE);
    seal(c);
    c.label(
        vec2(-415., 308.),
        14.,
        BRASS,
        "TIDAL LEAGUE   /   OMBREL SOUND",
    );
    c.label(vec2(-415., 269.), 29., WHITE, "Slack Bell Council");
    let caption = if view.pending {
        format!("MOTIONS   /   ACT {} OPEN", ACTS[view.index])
    } else {
        "MOTIONS   /   RECORD".to_owned()
    };
    c.label(vec2(-56., 310.), 14., BRASS, caption);
    for (i, name) in ACTS.into_iter().enumerate() {
        let tab = rect(-29. + i as f32 * 55., 269., 48., 36.);
        if i > view.index {
            c.center(tab.center(), 15., QUIET.with_alpha(0.65), name);
        } else if i == index {
            c.rect(tab, BRASS);
            c.center(tab.center(), 17., INK, name);
        } else {
            c.button(tab, Action::Page(Page::Council(i)), name, false);
        }
        if i == view.index && view.pending {
            c.ink.line(
                tab.min - Vec2::Y * 6.,
                vec2(tab.max.x, tab.min.y - 6.),
                2.,
                LEAGUE,
            );
        }
    }
    c.label(
        vec2(306., 310.),
        14.,
        QUIET,
        format!(
            "TURN {:02}   /   {} MATERIEL",
            d.game.turn(),
            d.game.materiel(League)
        ),
    );
    c.button(
        rect(425., 269., 236., 38.),
        Action::Page(Page::Inspect),
        "Back to chart / Esc",
        false,
    );
}

pub(super) fn draw(c: &mut Chart, d: &Desk, index: usize) {
    let view = d.game.council();
    let index = index.min(view.index);
    chamber(c, d, &view, index);
    if let Some(motion) = d.game.motion(index) {
        debate(c, d, index, &motion);
    }
    orders(c, d, &view);
    footer(c, d, &view);
}

fn debate(c: &mut Chart, d: &Desk, index: usize, m: &Motion) {
    let state = if let Some(vote) = m.vote {
        format!("VOTED {vote:?}")
    } else if d.game.turn() > m.closes {
        "ABSTAINED".into()
    } else if m.open {
        "VOTE ONCE OR LET IT LAPSE".into()
    } else if matches!(d.game.phase(), Phase::Over(_)) {
        "CAMPAIGN ENDED".into()
    } else {
        "VOTE IN ORDERS PHASE".into()
    };
    c.label(
        vec2(LEFT, 196.),
        15.,
        BRASS,
        format!(
            "ACT {}   /   TURNS {:02} - {:02}   /   {state}",
            ACTS[index],
            m.closes.saturating_sub(3),
            m.closes
        ),
    );
    c.label(vec2(LEFT, 157.), 26., WHITE, m.title);
    for (i, line) in wrap(m.body, 61).iter().enumerate() {
        c.label(vec2(LEFT, 116. - i as f32 * 19.), 16., WHITE, line);
    }
    for (i, r) in m.responses.iter().enumerate() {
        let chosen = m.vote == Some(r.choice);
        let live = m.open && m.vote.is_none();
        let y = 5. - i as f32 * 88.;
        let accent = if chosen {
            BRASS
        } else if live && r.available {
            LEAGUE
        } else {
            QUIET
        };
        c.rect(
            rect(-237., y, 610., 79.),
            if chosen {
                BRONZE.with_alpha(0.32)
            } else {
                GLASS
            },
        );
        c.ink
            .line(vec2(LEFT, y - 39.), vec2(LEFT, y + 39.), 3., accent);
        let x = LEFT + 15.;
        c.label(vec2(x, y + 21.), 16., WHITE, r.label);
        let (gain, loss) = match r.choice {
            Choice::A => ("Wards", "Fleet"),
            Choice::B => ("Yards", "Wards"),
            Choice::C => ("Fleet", "Yards"),
        };
        c.label(
            vec2(x, y - 2.),
            14.,
            accent,
            format!("Support   +2 {gain}   /   -1 {loss}"),
        );
        c.label(vec2(x, y - 24.), 15., WHITE, r.effect);
        let button = rect(-21., y + 11., 148., 34.);
        let letter = r.choice;
        if live && r.available {
            c.button(
                button,
                Action::Vote(r.choice),
                format!("Vote {letter:?}"),
                true,
            );
        } else {
            let label = if chosen {
                format!("CHOSEN {letter:?}")
            } else if live {
                "Need 2 materiel".into()
            } else {
                format!("{letter:?}  /  Closed")
            };
            c.center(button.center(), 14., accent, label);
        }
    }
}

fn orders(c: &mut Chart, d: &Desk, view: &CouncilView) {
    c.label(vec2(RIGHT, 195.), 20., BRASS, "Command orders");
    c.label(
        vec2(RIGHT, 165.),
        15.,
        QUIET,
        "One per turn. Spend 2 matching support.",
    );
    for (i, order) in Directive::ALL.into_iter().enumerate() {
        let y = 117. - i as f32 * 121.;
        let support = view.support[i];
        let active = view.active == Some(order);
        let can = d.game.can_direct(order, d.at);
        let color = if active {
            BRASS
        } else if can.is_ok() {
            LEAGUE
        } else {
            QUIET
        };
        c.label(
            vec2(RIGHT, y + 8.),
            16.,
            WHITE,
            format!("{}   {support}/5", BENCHES[i]),
        );
        for j in 0..5 {
            let p = vec2(RIGHT + 6. + 26. * j as f32, y - 12.);
            let fill = if j < support { BRASS } else { BLUE };
            let h = Vec2::X * 8.;
            let v = Vec2::Y * 5.;
            c.ink.tri([p - h, p + v, p + h], fill);
            c.ink.tri(
                [p - h, p - v, p + h],
                if j < support { BRONZE } else { BLUE },
            );
        }
        let button = rect(424., y, 238., 38.);
        if can.is_ok() {
            c.button(button, Action::Directive(order), order.title(), true);
        } else {
            c.rect(
                button,
                if active {
                    BRONZE.with_alpha(0.34)
                } else {
                    BLUE.with_alpha(0.52)
                },
            );
            c.center(button.center(), 16., color, order.title());
        }
        for (j, text) in wrap(order.hint(), 45).iter().enumerate() {
            c.label(vec2(RIGHT, y - 39. - j as f32 * 18.), 15., WHITE, text);
        }
        let reason = match can {
            Ok(()) => "Ready",
            Err(_) if active => "Used this turn",
            Err(CommandError::WrongPhase) => "Orders phase only",
            Err(_) if view.active.is_some() => "Order already used",
            Err(CommandError::NotYours) => "Not a League world",
            Err(CommandError::UnderOccupation) => "Under occupation",
            Err(CommandError::NothingToRebuild) => "No damage or ruins",
            Err(_) if support < 2 => "Need 2 support",
            Err(_) => "Unavailable",
        };
        let status = if order == Directive::Salvage {
            format!("Selected: {} / {reason}", d.name(d.at))
        } else if can.is_ok() {
            "Ready / +1 back if no matching battle".to_owned()
        } else {
            reason.to_owned()
        };
        c.label(vec2(RIGHT, y - 82.), 14., color, status);
        if i < 2 {
            c.ink
                .line(vec2(RIGHT, y - 99.), vec2(544., y - 99.), 1., BLUE);
        }
    }
}

fn footer(c: &mut Chart, d: &Desk, view: &CouncilView) {
    c.label(vec2(LEFT, -252.), 14., BRASS, "COUNCIL LEGACY");
    for (i, line) in wrap(view.legacy, 60).iter().enumerate() {
        c.label(vec2(LEFT, -281. - i as f32 * 20.), 15., WHITE, line);
    }
    let report = d.last_report.starts_with("Council:") || d.last_report.starts_with("Order:");
    let (label, text) = if report {
        ("LATEST DISPATCH", d.last_report.as_str())
    } else if view.pending {
        (
            "ABSTENTION",
            "Let the motion expire to abstain. No support or resources change.",
        )
    } else if matches!(d.game.phase(), Phase::Over(_)) {
        (
            "FINAL RECORD",
            "Select a numbered act to review the vote and its effects.",
        )
    } else {
        (
            "YARD DETAIL",
            "Select a League world on the chart to direct repairs there.",
        )
    };
    c.label(vec2(RIGHT, -252.), 14., BRASS, label);
    for (i, line) in wrap(text, 46).iter().enumerate() {
        c.label(vec2(RIGHT, -278. - i as f32 * 19.), 15., WHITE, line);
    }
}
