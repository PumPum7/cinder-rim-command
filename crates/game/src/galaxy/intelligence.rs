//! A contact plot from the observer's archive, never the opposing planner's orders.
use super::{Action, Desk, Page, chart::*, map::tint};
use bevy::prelude::*;
use campaign::{FrontIntel, WorldId};
use sim::Side::League;

fn button(x: f32, y: f32, w: f32) -> Rect {
    Rect::from_center_size(vec2(x, y), vec2(w, 34.))
}

fn plot(c: &mut Chart, d: &Desk, intel: &FrontIntel) {
    let game = &d.game;
    let point = |id: WorldId| {
        let p = game.world(id).unwrap().pos;
        vec2(-225., 38.) + vec2(p.x, p.y) * 3.05
    };
    for lane in game.lanes() {
        c.ink.line(point(lane.a), point(lane.b), 1.5, BLUE);
    }
    let mut hover = None;
    for w in game.worlds() {
        let p = point(w.id);
        let hue = tint(w.owner);
        if c.mouse.is_some_and(|m| m.distance(p) < 15.) {
            c.hover = Some(Action::World(w.id));
            hover = Some(&w.name);
            c.ink.disk(p, 14., WHITE, NAVY);
        }
        if w.id == d.at {
            c.ink.arc(p, 12., 0., std::f32::consts::TAU, 2., WHITE);
        }
        c.ink.disk(p, if w.yard { 8. } else { 5. }, WHITE, hue);
    }
    for contact in &intel.contacts {
        let to = point(contact.at);
        let age = game.turn().saturating_sub(contact.last_seen);
        let alpha = if contact.cleared {
            0.26
        } else {
            (1.1 - age as f32 * 0.14).max(0.35)
        };
        let hue = SYNOD.with_alpha(alpha);
        if let Some(from) = contact.previous.filter(|&from| from != contact.at) {
            let start = point(from);
            let dir = (to - start).normalize_or_zero();
            for i in 1..6 {
                let a = start.lerp(to, i as f32 / 7.);
                c.ink.line(a, a + dir * 4., 2., hue);
            }
        }
        c.ink.arc(to, 16., 0., std::f32::consts::TAU, 2., hue);
    }
    if let Some(f) = &intel.feint {
        c.ink.line(point(f.from), point(f.toward), 3., LEAGUE);
    }
    let mut caption = "Select a world to inspect on the chart".to_owned();
    if let Some(risk) = intel.forecast.first() {
        let p = point(risk.at);
        for i in 0..4 {
            let start = std::f32::consts::FRAC_PI_2 * i as f32;
            c.ink.arc(p, 21., start, start + 0.94, 2., LEAGUE);
        }
        caption = format!(
            "Watch {}   /   {} nearby, {} closing last turn",
            d.name(risk.at),
            risk.contacts,
            risk.closing
        );
    }
    c.label(vec2(-523., -156.), 15., LEAGUE, hover.unwrap_or(&caption));
}

pub(super) fn draw(c: &mut Chart, d: &Desk) {
    let game = &d.game;
    let intel = game.front_intel(League);
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1120., 640.)), NAVY);
    c.ink.line(vec2(-560., 320.), vec2(560., 320.), 3., LEAGUE);
    c.label(
        vec2(-522., 281.),
        15.,
        LEAGUE,
        format!(
            "TIDAL LEAGUE    /    SIGNALS WATCH     +     TURN {:02}",
            game.turn()
        ),
    );
    c.label(vec2(-522., 234.), 34., WHITE, "Contact history");
    c.label(vec2(-190., 232.), 15., SYNOD, "Rings show past sightings.");
    c.ink.line(vec2(108., 283.), vec2(108., -169.), 2., BLUE);
    plot(c, d, &intel);
    c.label(
        vec2(134., 274.),
        17.,
        SYNOD,
        "PRESSURE    /    WITHIN ONE LANE",
    );
    if intel.pressure.is_empty() {
        c.label(vec2(134., 234.), 16., WHITE, "No recent signs of a push.");
    }
    for (i, p) in intel.pressure.iter().take(4).enumerate() {
        let y = 234. - i as f32 * 37.;
        c.button(
            button(234., y, 200.),
            Action::World(p.at),
            d.name(p.at),
            false,
        );
        c.label(
            vec2(350., y),
            15.,
            WHITE,
            format!("{:?}   /   {} seen T{}", p.trend, p.contacts, p.last_seen),
        );
    }
    c.label(
        vec2(134., 69.),
        15.,
        LEAGUE,
        "SYNOD CONTACTS    /    LAST SEEN",
    );
    if intel.contacts.is_empty() {
        c.label(
            vec2(134., 35.),
            16.,
            QUIET,
            "Movement reports follow each turn.",
        );
    }
    for (i, f) in intel.contacts.iter().take(6).enumerate() {
        let y = 35. - i as f32 * 31.;
        c.label(
            vec2(134., y),
            15.,
            QUIET,
            format!("T{:02}   S-{}", f.last_seen, f.fleet.0),
        );
        c.label(vec2(240., y), 16., WHITE, d.name(f.at));
        if f.cleared {
            c.label(vec2(427., y), 14., QUIET, "moved on");
        }
    }
    c.ink.line(vec2(-522., -181.), vec2(522., -181.), 2., BLUE);
    c.label(
        vec2(-522., -210.),
        16.,
        LEAGUE,
        "FEINT    /    OUT AND BACK",
    );
    c.label(vec2(-522., -240.), 14., QUIET, "Send a light fleet into a border lane. It can meet resistance. New orders cancel the return.");
    let message = if let Some(f) = intel.feint {
        format!(
            "T{}   /   {} to {}. Return plotted.",
            f.turn,
            d.name(f.from),
            d.name(f.toward)
        )
    } else if game.turn() < intel.next_feint_turn {
        format!("Next feint available turn {}.", intel.next_feint_turn)
    } else if let Some(f) = d
        .fleet
        .and_then(|id| game.fleet(id))
        .filter(|f| f.side == League)
    {
        let options: Vec<_> = game
            .neighbours(f.at)
            .into_iter()
            .filter(|&to| game.can_order_feint(League, f.id, to).is_ok())
            .collect();
        if options.is_empty() {
            "No eligible lane. Need 1-3 squads, 2 supply and a supplied friendly departure near the front.".into()
        } else {
            c.label(vec2(-235., -210.), 16., WHITE, &f.name);
            for (i, to) in options.iter().take(4).enumerate() {
                c.button(
                    button(-418. + i as f32 * 215., -278., 205.),
                    Action::Feint(f.id, *to),
                    d.name(*to),
                    false,
                );
            }
            String::new()
        }
    } else {
        "Select a League fleet on the chart to plan a feint.".into()
    };
    c.label(vec2(-522., -278.), 15., WHITE, message);
    c.button(
        button(456., -276., 126.),
        Action::Page(Page::Inspect),
        "Chart",
        false,
    );
}
