//! Status screens and the station row.
use super::{
    orders::{Level, Order},
    *,
};
use crate::galaxy::dispatch::wrap;
use campaign::{Campaign, Treaty, rules};
use sim::Side::Synod;

const EDGE: f32 = 584.;
const WIDTH: f32 = 250.;
const TOP: f32 = 190.;
const FOOT: f32 = -232.;
const PAD: f32 = 13.;
const ROOM: f32 = WIDTH - 2. * PAD;
const ROWS: usize = 5;
const HOT: Color = Color::srgb_u8(42, 85, 110);

impl Level {
    fn hue(self) -> Color {
        match self {
            Self::Alarm => CORAL,
            Self::Due => AMBER,
            Self::Advice => LEAGUE,
        }
    }
}

/// A slung glass panel. Returns the left edge of its text.
fn panel(c: &mut Chart, left: f32, title: &str, hue: Color) -> f32 {
    let right = left + WIDTH;
    for x in [left + 34., right - 34.] {
        c.ink.line(vec2(x, TOP), vec2(x, TOP + 96.), 5., DARK);
        c.ink
            .line(vec2(x + 1.5, TOP), vec2(x + 1.5, TOP + 96.), 1., BLUE);
    }
    let glass = NAVY.with_alpha(0.93);
    quad(
        &mut c.ink,
        [
            vec2(left, TOP),
            vec2(right, TOP),
            vec2(right, FOOT),
            vec2(left, FOOT),
        ],
        [
            Color::srgb_u8(17, 42, 58).with_alpha(0.95),
            glass,
            glass,
            glass,
        ],
    );
    c.ink.line(vec2(left, TOP), vec2(right, TOP), 3., hue);
    c.ink.line(vec2(left, FOOT), vec2(right, FOOT), 1., BLUE);
    for x in [left, right] {
        c.ink.line(vec2(x, TOP), vec2(x, FOOT), 1., BLUE);
    }
    c.label(vec2(left + PAD, TOP - 19.), 14., hue, title);
    left + PAD
}

/// Claim the pointer for a whole area.
fn hit(c: &mut Chart, r: Rect, action: Action) -> bool {
    let hot = c.mouse.is_some_and(|m| r.contains(m));
    if hot {
        c.hover = Some(action);
    }
    hot
}

pub(super) fn orders(c: &mut Chart, orders: &[Order], v: View) {
    let hue = orders.first().map_or(LEAGUE, |o| o.level.hue());
    let x = panel(c, -EDGE, "FOR YOUR ATTENTION", hue);
    if orders.is_empty() {
        c.label(vec2(x, 132.), 18., WHITE, "The board is clear");
        let hint = wrap("End the turn from the chart when your orders are set.", 25);
        for (i, line) in hint.into_iter().enumerate() {
            c.label(vec2(x, 104. - i as f32 * 18.), 14., QUIET, line);
        }
        return;
    }
    for (i, o) in orders.iter().take(ROWS).enumerate() {
        let y = 122. - i as f32 * 70.;
        let r = Rect::from_center_size(vec2(-EDGE + WIDTH * 0.5, y), vec2(WIDTH - 10., 65.));
        let hot = hit(c, r, o.action);
        c.rect(r, if hot { HOT } else { BLUE.with_alpha(0.72) });
        let glow = match o.level {
            Level::Alarm => 0.65 + 0.35 * swell(v.time, 1.6),
            _ => 1.,
        };
        let bar = r.min.x + 2.;
        c.ink.line(
            vec2(bar, r.min.y),
            vec2(bar, r.max.y),
            4.,
            o.level.hue().with_alpha(glow),
        );
        c.label(
            vec2(x + 2., y + 19.),
            fit(15., ROOM, &o.title),
            WHITE,
            &o.title,
        );
        for (k, line) in wrap(&o.detail, 25).into_iter().take(2).enumerate() {
            let y = y - 2. - k as f32 * 17.;
            c.label(vec2(x + 2., y), fit(14., ROOM, &line), QUIET, line);
        }
    }
    if orders.len() > ROWS {
        let rest = orders.len() - ROWS;
        c.label(
            vec2(x, -211.),
            14.,
            QUIET,
            format!("{rest} more after these"),
        );
    }
}

pub(super) fn war(c: &mut Chart, d: &Desk) {
    let game = &d.game;
    let x = panel(c, EDGE - WIDTH, "STATE OF THE WAR", LEAGUE);
    let end = x + ROOM;

    let held = |side| game.worlds().iter().filter(|w| w.owner == side).count();
    let counts = [held(Some(League)), held(None), held(Some(Synod))];
    c.label(
        vec2(x, 140.),
        14.,
        QUIET,
        format!("Worlds: {} to win", rules::DOMINION),
    );
    let mut from = x;
    for (n, hue) in counts.into_iter().zip([LEAGUE, QUIET, SYNOD]) {
        let to = from + ROOM * n as f32 / game.worlds().len() as f32;
        if n > 0 {
            c.ink.line(vec2(from, 119.), vec2(to - 2., 119.), 10., hue);
        }
        from = to;
    }
    c.label(vec2(x, 99.), 14., LEAGUE, format!("{} ours", counts[0]));
    c.center(
        vec2(x + ROOM * 0.47, 99.),
        14.,
        QUIET,
        format!("{} open", counts[1]),
    );
    c.label(
        vec2(end - 78., 99.),
        14.,
        SYNOD,
        format!("{} theirs", counts[2]),
    );

    let net = net_income(game);
    let funds = game.materiel(League).to_string();
    c.label(vec2(x, 66.), 26., WHITE, &funds);
    c.label(
        vec2(x + 12. + funds.len() as f32 * 16., 64.),
        14.,
        if net < 0 { AMBER } else { QUIET },
        format!("materiel, {net:+}/turn"),
    );

    let (n, strength) = game
        .squads()
        .filter(|s| s.side == League)
        .fold((0, 0.), |(n, sum), s| (n + 1, sum + s.strength()));
    c.label(vec2(x, 34.), 14., WHITE, plural(n, "squad", "squads"));
    c.label(
        vec2(x + 96., 34.),
        14.,
        QUIET,
        format!("{:.0}% strength", 100. * strength / n.max(1) as f32),
    );

    let exhaustion = game.exhaustion(League).min(100);
    let hue = if exhaustion >= WEARY { AMBER } else { LEAGUE };
    c.label(vec2(x, 2.), 14., QUIET, "War exhaustion");
    c.label(vec2(end - 27., 2.), 14., hue, exhaustion.to_string());
    for i in 0..20 {
        let lit = i * 5 < exhaustion;
        let p = vec2(x + 5. + i as f32 * ROOM / 20., -16.);
        c.ink.line(
            p - Vec2::Y * 5.,
            p + Vec2::Y * 5.,
            7.,
            if lit { hue } else { BLUE },
        );
    }

    c.ink.line(vec2(x, -37.), vec2(end, -37.), 1., BLUE);
    let (heading, hint) = match game.enemy_response() {
        Some(hint) => ("THE SYNOD ADAPTS", hint),
        None => ("SYNOD DOCTRINE", game.doctrine_hint(Synod)),
    };
    c.label(vec2(x, -56.), 14., SYNOD, heading);
    let doctrine = game.doctrine(Synod);
    c.label(vec2(x, -79.), fit(17., ROOM, doctrine), WHITE, doctrine);
    // Long guidance gets smaller type before it gets cut.
    let mut lines = wrap(hint, 25);
    let (size, step) = if lines.len() > 6 {
        lines = wrap(hint, 28);
        (13., 15.)
    } else {
        (14., 19.)
    };
    if lines.len() < 6 {
        let limit = format!("Turn limit: {}", rules::TURN_LIMIT);
        c.label(vec2(x, -211.), 14., QUIET, limit);
    }
    for (i, line) in lines.into_iter().take(8).enumerate() {
        c.label(vec2(x, -103. - i as f32 * step), size, QUIET, line);
    }
}

pub(super) fn dispatch(c: &mut Chart, d: &Desk) {
    if d.last_report.is_empty() {
        return;
    }
    let r = Rect::from_center_size(vec2(0., -249.), vec2(EDGE * 2., 24.));
    let hot = hit(c, r, Action::Page(Page::Log(0)));
    c.rect(r, if hot { BLUE } else { DARK.with_alpha(0.8) });
    c.label(vec2(-EDGE + PAD, -249.), 14., LEAGUE, "LATEST");
    let lines = wrap(&d.last_report, 118);
    let mut text = lines.first().cloned().unwrap_or_default();
    if lines.len() > 1 {
        text.push_str(" ...");
    }
    c.label(
        vec2(-EDGE + 86., -249.),
        14.,
        if hot { WHITE } else { QUIET },
        text,
    );
}

#[derive(Clone, Copy)]
enum Mark {
    Fleet,
    Treaty,
    Home,
    Signal,
    Chamber,
    Letter,
}

pub(super) fn stations(c: &mut Chart, d: &Desk, v: View) {
    let game = &d.game;
    let council = game.council();
    let letter = game.letter();
    let intel = game.front_intel(League);
    let contacts = intel.contacts.iter().filter(|r| !r.cleared).count();
    let exhaustion = game.exhaustion(League);
    let restless = game
        .worlds()
        .iter()
        .filter(|w| w.owner == Some(League) && w.resisting())
        .count();
    let concord = game.concord(League);
    let treaties = (0..)
        .map_while(|i| game.envoy(League, i))
        .filter(|e| e.treaty != Treaty::None)
        .count();
    let (fleets, short) = supply(game);
    let desks: [(Mark, &str, String, Page, bool); 6] = [
        (
            Mark::Fleet,
            "Admiralty",
            if short > 0 {
                format!("{short} short of supply")
            } else {
                plural(fleets, "fleet supplied", "fleets supplied")
            },
            Page::Admiralty,
            short > 0,
        ),
        (
            Mark::Treaty,
            "Embassy",
            if concord.talking {
                format!("Peace talks {}/{}", concord.progress, concord.needed)
            } else {
                match treaties {
                    0 => "No treaties".into(),
                    n => plural(n, "treaty", "treaties"),
                }
            },
            Page::Embassy(0),
            concord.talking,
        ),
        (
            Mark::Home,
            "Homefront",
            if restless > 0 {
                plural(restless, "world resisting", "worlds resisting")
            } else {
                format!("Exhaustion {exhaustion}")
            },
            Page::Homefront(0),
            restless > 0 || exhaustion >= WEARY,
        ),
        (
            Mark::Signal,
            "Signals",
            plural(contacts, "contact", "contacts"),
            Page::Intelligence,
            intel.forecast.iter().any(|f| f.closing > 0),
        ),
        (
            Mark::Chamber,
            "Council",
            if council.pending {
                "Vote open".into()
            } else {
                council.active.map_or("No directive", |a| a.title()).into()
            },
            Page::Council(council.index),
            council.pending,
        ),
        (
            Mark::Letter,
            "Letters",
            match &letter {
                Some(l) if l.options.is_some() => format!("Reply by turn {:02}", l.due),
                Some(l) => format!("Review turn {:02}", l.due),
                None => "Nothing waiting".into(),
            },
            Page::Letters,
            letter.as_ref().is_some_and(|l| l.options.is_some()),
        ),
    ];
    let pitch = (EDGE * 2. + 8.) / desks.len() as f32;
    for (i, (mark, name, status, page, due)) in desks.into_iter().enumerate() {
        let p = vec2(-EDGE + pitch * (i as f32 + 0.5) - 4., -311.);
        let size = vec2(pitch - 8., 82.);
        let r = Rect::from_center_size(p, size);
        let hot = hit(c, r, Action::Page(page));
        let hue = if due { AMBER } else { LEAGUE };
        let face = if hot { HOT } else { BLUE };
        // A raked desk: lit top edge, then the face falls into shadow.
        let (tl, tr) = (vec2(r.min.x, r.max.y), r.max);
        let lip = vec2(5., 9.);
        slab(
            &mut c.ink,
            [
                tl + vec2(lip.x, 0.),
                tr - vec2(lip.x, 0.),
                tr - vec2(0., lip.y),
                tl - vec2(0., lip.y),
            ],
            face.mix(&WHITE, 0.24),
        );
        quad(
            &mut c.ink,
            [
                tl - vec2(0., lip.y),
                tr - vec2(0., lip.y),
                vec2(r.max.x, r.min.y),
                r.min,
            ],
            [face, face, STEEL, STEEL],
        );
        let glow = if due {
            0.65 + 0.35 * swell(v.time + i as f32, 1.4)
        } else {
            0.75
        };
        let lamp = vec2(p.x, r.max.y - 12.);
        pool(
            &mut c.ink,
            lamp,
            vec2(80., 15.),
            hue.with_alpha(0.3 * glow),
            hue.with_alpha(0.),
        );
        c.ink.line(
            lamp - Vec2::X * 74.,
            lamp + Vec2::X * 74.,
            2.5,
            hue.with_alpha(glow),
        );
        icon(
            &mut c.ink,
            mark,
            vec2(r.min.x + 30., p.y + 3.),
            if hot { WHITE } else { hue },
        );
        c.label(vec2(r.min.x + 58., p.y + 3.), 17., WHITE, name);
        let color = if due { AMBER } else { QUIET };
        c.center(
            vec2(p.x, r.min.y + 17.),
            fit(14., size.x - 14., &status),
            color,
            status,
        );
    }
}

/// League fleets, and how many are cut off or on short rations.
fn supply(game: &Campaign) -> (usize, usize) {
    game.fleets()
        .iter()
        .filter(|f| f.side == League)
        .fold((0, 0), |(n, short), f| {
            let low = f.hungry > 0 || !game.in_supply(League, f.at);
            (n + 1, short + usize::from(low))
        })
}

fn icon(ink: &mut Ink, mark: Mark, p: Vec2, hue: Color) {
    let path = |ink: &mut Ink, points: &[(f32, f32)]| {
        for s in points.windows(2) {
            ink.line(p + Vec2::from(s[0]), p + Vec2::from(s[1]), 2., hue);
        }
    };
    match mark {
        Mark::Fleet => {
            path(
                ink,
                &[(-14., -5.), (13., -1.), (4., 5.), (-9., 5.), (-14., -5.)],
            );
            path(ink, &[(-5., 5.), (-3., 12.), (2., 12.), (4., 5.)]);
            path(ink, &[(-10., -10.), (7., -8.)]);
        }
        Mark::Treaty => {
            path(ink, &[(-10., 13.), (6., 13.), (11., 8.), (11., -3.)]);
            path(ink, &[(-10., 13.), (-10., -13.), (0., -13.)]);
            path(ink, &[(-5., 6.), (5., 6.)]);
            path(ink, &[(-5., 0.), (4., 0.)]);
            ink.arc(p + vec2(7., -9.), 5., 0., TAU, 2., hue);
        }
        Mark::Home => {
            path(ink, &[(-13., -11.), (-13., 1.), (-4., 1.), (-4., -11.)]);
            path(ink, &[(-4., 1.), (-4., 11.), (5., 11.), (5., -11.)]);
            path(ink, &[(5., 3.), (13., 3.), (13., -11.), (-13., -11.)]);
        }
        Mark::Signal => {
            path(ink, &[(0., -12.), (0., 0.)]);
            path(ink, &[(-6., -12.), (6., -12.)]);
            for r in [6., 11., 16.] {
                ink.arc(p, r, 0.7, 2.44, 2., hue);
            }
        }
        Mark::Chamber => {
            for r in [7., 12.5] {
                ink.arc(p - Vec2::Y * 4., r, 0., TAU * 0.5, 2.4, hue);
            }
            path(ink, &[(-14., -9.), (14., -9.)]);
            ink.disk(p - Vec2::Y * 3., 2.6, hue, hue);
        }
        Mark::Letter => path(
            ink,
            &[
                (-14., 9.),
                (14., 9.),
                (14., -10.),
                (-14., -10.),
                (-14., 9.),
                (0., -2.),
                (14., 9.),
            ],
        ),
    }
}
