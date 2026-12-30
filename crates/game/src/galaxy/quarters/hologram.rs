//! The plot table: a tilted projection of the live chart. Every world is a link.
use super::*;
use crate::galaxy::map::tint;
use campaign::{FleetOrder, Site, World};
use sim::{Pos, Side::Synod};

const TABLE: Vec2 = vec2(0., -146.);
const PLANE: Vec2 = vec2(0., -58.);

/// Tilt the chart away from the viewer, with a slow yaw to give it depth.
fn project(pos: Pos, v: View) -> Vec2 {
    let yaw = Vec2::from_angle(0.03 * (v.time * 0.16).sin() - v.gaze.x * 0.025);
    let p = yaw.rotate(vec2(pos.x, pos.y));
    p * vec2(2.72, 1.26) / (1. + p.y * 0.0034) + PLANE
}

pub(super) fn draw(c: &mut Chart, d: &Desk, v: View) {
    let game = &d.game;
    let light = if v.alarm { AMBER } else { LEAGUE };
    table(&mut c.ink, light, v);

    let at = |id: campaign::WorldId| project(game.worlds()[id.0 as usize].pos, v);
    for lane in game.lanes() {
        let ends = [lane.a, lane.b].map(|id| game.worlds()[id.0 as usize].owner);
        let hue = if ends[0] == ends[1] {
            tint(ends[0])
        } else {
            QUIET
        };
        c.ink
            .line(at(lane.a), at(lane.b), 1.1, hue.with_alpha(0.32));
    }

    let near = c.mouse.and_then(|m| {
        game.worlds()
            .iter()
            .map(|w| (w, head(w, v).distance(m).min(at(w.id).distance(m))))
            .filter(|(_, gap)| *gap < 11.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(w, _)| w)
    });
    if let Some(w) = near {
        c.hover = Some(Action::World(w.id));
    }

    // Far worlds first.
    let mut worlds: Vec<_> = game.worlds().iter().collect();
    worlds.sort_by(|a, b| b.pos.y.total_cmp(&a.pos.y));
    for w in worlds {
        world(&mut c.ink, w, near.is_some_and(|n| n.id == w.id), v);
    }

    // Old sightings stay hollow; a fleet in sight is drawn solid below.
    for contact in game.front_intel(League).contacts {
        if !contact.cleared && !game.sees(League, contact.at) {
            hoop(
                &mut c.ink,
                at(contact.at),
                vec2(13., 6.),
                1.2,
                SYNOD.with_alpha(0.45),
            );
        }
    }
    for f in game.fleets() {
        if f.side != League && !game.sees(League, f.at) {
            continue;
        }
        let hue = tint(Some(f.side));
        let start = at(f.at) + vec2(if f.side == League { -9. } else { 9. }, 5.);
        c.ink.tri(
            [vec2(-4., -3.), vec2(4., -3.), vec2(0., 5.)].map(|p| start + p),
            hue,
        );
        if f.side == League
            && let FleetOrder::Move(to) = f.order
        {
            let mut from = f.at;
            for next in game.route(League, f.at, to).unwrap_or_default() {
                let (a, b) = (at(from), at(next));
                c.ink.line(a, b, 1.6, WHITE.with_alpha(0.35));
                let t = (v.time * 0.45 + f.id.0 as f32 * 0.3).fract();
                c.ink.disk(a.lerp(b, t), 2.6, WHITE, LEAGUE);
                from = next;
            }
        }
    }
    let mut marked = vec![];
    for b in game.pending_battles() {
        let (p, name) = match b.site {
            Site::World(w) => (at(w), Some(w)),
            Site::Lane { from, to } => (at(from).midpoint(at(to)), None),
        };
        ripple(&mut c.ink, p, CORAL, v.time);
        marked.extend(name);
    }
    for w in game.worlds() {
        if w.owner == Some(League) && w.occupation.is_some_and(|o| o.by == Synod) {
            ripple(&mut c.ink, at(w.id), AMBER, v.time);
            if !marked.contains(&w.id) {
                marked.push(w.id);
            }
        }
    }
    for id in marked.into_iter().take(2) {
        c.center(at(id) - Vec2::Y * 14., 13., AMBER, d.name(id));
    }
    caption(c, d, near);
}

fn table(ink: &mut Ink, light: Color, v: View) {
    pool(
        ink,
        vec2(0., -168.),
        vec2(420., 92.),
        light.with_alpha(0.13),
        light.with_alpha(0.),
    );
    // Pedestal, then the round top.
    let (top, foot) = (vec2(262., 34.), vec2(226., 24.));
    let base = TABLE - Vec2::Y * 64.;
    for i in 0..24 {
        let a = |i| Vec2::from_angle(-TAU * 0.5 * i as f32 / 24.);
        let shade = |i: i32| STEEL.mix(&BLUE, 0.9 * (a(i).x * 0.5 + 0.5).powi(2) + 0.1);
        quad(
            ink,
            [
                TABLE + a(i) * top,
                TABLE + a(i + 1) * top,
                base + a(i + 1) * foot,
                base + a(i) * foot,
            ],
            [shade(i), shade(i + 1), DARK, DARK],
        );
    }
    pool(
        ink,
        TABLE,
        top,
        Color::srgb_u8(24, 72, 86),
        Color::srgb_u8(8, 23, 34),
    );
    hoop(ink, TABLE, top, 2.2, light.with_alpha(0.75));
    hoop(ink, TABLE, top * 0.82, 1., light.with_alpha(0.35));
    let sweep = Vec2::from_angle(v.time * 0.35);
    ink.line(
        TABLE,
        TABLE + sweep * top * 0.82,
        1.6,
        light.with_alpha(0.5),
    );

    // The beam widens from the lens to the plotted plane.
    beam(
        ink,
        (TABLE, 190.),
        (PLANE + Vec2::Y * 52., 330.),
        light.with_alpha(0.3),
    );
    for (y, a) in [
        (-58., 0.2),
        (-29., 0.13),
        (0., 0.2),
        (29., 0.13),
        (58., 0.2),
    ] {
        let end = |x| project(Pos::new(x, y), v);
        ink.line(end(-100.), end(100.), 1., light.with_alpha(a));
    }
    for i in -4..=4 {
        let end = |y| project(Pos::new(i as f32 * 25., y), v);
        ink.line(end(-58.), end(58.), 1., light.with_alpha(0.12));
    }
    let y = -58. + 116. * (v.time * 0.09).fract();
    let scan = |x| project(Pos::new(x, y), v);
    ink.line(scan(-100.), scan(100.), 2.2, light.with_alpha(0.28));
}

/// Taller markers have more output.
fn head(w: &World, v: View) -> Vec2 {
    project(w.pos, v) + Vec2::Y * (6. + w.output as f32 * 4.)
}

fn world(ink: &mut Ink, w: &World, hot: bool, v: View) {
    let hue = tint(w.owner);
    let foot = project(w.pos, v);
    let top = head(w, v);
    pool(
        ink,
        foot,
        vec2(12., 5.5),
        hue.with_alpha(0.32),
        hue.with_alpha(0.),
    );
    ink.line(foot, top, 1.4, hue.with_alpha(0.55));
    let s = if w.capital_of.is_some() {
        8.
    } else if w.yard {
        6.5
    } else {
        4.8
    };
    if hot {
        hoop(ink, foot, vec2(16., 7.), 1.8, WHITE);
        pool(
            ink,
            top,
            Vec2::splat(16.),
            WHITE.with_alpha(0.5),
            WHITE.with_alpha(0.),
        );
    }
    let gem = [Vec2::Y, Vec2::X * 0.75, Vec2::NEG_Y, Vec2::NEG_X * 0.75].map(|p| top + p * s);
    ink.tri([gem[0], gem[2], gem[3]], hue.mix(&WHITE, 0.55));
    ink.tri([gem[0], gem[1], gem[2]], hue);
    if w.capital_of.is_some() {
        hoop(ink, foot, vec2(18., 8.), 1.3, hue.with_alpha(0.7));
    }
}

fn ripple(ink: &mut Ink, p: Vec2, hue: Color, time: f32) {
    for lag in [0., 0.5] {
        let t = (time * 0.4 + lag).fract();
        hoop(
            ink,
            p,
            vec2(24., 11.) * (0.35 + t),
            1.8,
            hue.with_alpha(1. - t),
        );
    }
}

fn caption(c: &mut Chart, d: &Desk, near: Option<&World>) {
    let (title, detail) = if let Some(w) = near {
        let owner = match w.owner {
            Some(League) => "League",
            Some(Synod) => "Synod",
            None => "Unclaimed",
        };
        let kind = if w.capital_of.is_some() {
            "capital"
        } else if w.yard {
            "muster yard"
        } else {
            "world"
        };
        (
            w.name.clone(),
            format!("{owner} {kind}  /  output {}", w.output),
        )
    } else if let Some(f) = d.game.front_intel(League).forecast.first() {
        (
            format!("Watch {}", d.name(f.at)),
            format!(
                "{} reported nearby",
                plural(f.contacts as usize, "Synod fleet", "Synod fleets")
            ),
        )
    } else {
        ("Theatre plot".into(), "Select a world to open it".into())
    };
    c.center(vec2(0., -195.), 17., WHITE, title);
    c.center(vec2(0., -215.), 14., QUIET, detail);
}
