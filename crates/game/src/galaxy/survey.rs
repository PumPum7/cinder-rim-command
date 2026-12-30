//! Orbital inspection. Geography is public; current conditions need a sensor fix.
use super::{
    Action, Desk, Page,
    chart::*,
    dispatch::{slug, voice, wrap},
    map::tint,
};
use bevy::prelude::*;
use campaign::{
    Project, World,
    content::WORLD_COUNT,
    rules::{MAX_DAMAGE, RESISTANCE_BELOW},
};
use sim::Side::League;
use std::f32::consts::TAU;

// World identifiers in WorldId order.
const LANDMARKS: [&str; WORLD_COUNT as usize] = [
    "Slack Bell",
    "Roll Wall",
    "Tithe Stacks",
    "High-Water Wall",
    "Downshaft",
    "Press House",
    "Slow Dock",
    "Cohort Rows",
    "Spring Hall",
    "Tariff Gate",
    "Twin Sluice",
    "Pump Head",
    "Mast",
    "Long Table",
    "Escrow",
    "Scale",
    "Marker Line",
    "Hiring Hall",
    "Silent Stack",
    "League Quay",
    "Proving Mile",
    "Stay Gate",
    "Count Tower",
    "Quench Stair",
    "Hooded Rows",
    "Parish Posts",
    "Nine Throats",
    "Unbanked",
];

const LEFT: f32 = 84.;
const RIGHT: f32 = 544.;

pub(super) fn draw(c: &mut Chart, d: &Desk, seconds: f32) {
    let Some(w) = d.game.world(d.at) else { return };
    let color = tint(w.owner);
    let zoom = (c.half.x / 630.).min(c.half.y / 400.).clamp(1., 1.35);
    let p = vec2((54. - c.half.x) * 0.5, 0.);
    let r = 193. * zoom;
    c.ink.orbit(p, r, w.id, seconds);
    // Sparse bearing marks leave the silhouette open for the rings and moons.
    for i in 0..96 {
        let v = Vec2::from_angle(TAU * i as f32 / 96.);
        if v.x.abs() < 0.79 {
            let len = if i % 4 == 0 { 9. } else { 3. };
            c.ink.line(
                p + v * r * 1.12,
                p + v * (r * 1.12 + len),
                1.3,
                color.with_alpha(0.65),
            );
        }
    }
    c.center(
        p + Vec2::Y * 314. * zoom,
        15.,
        color,
        format!(
            "ORBITAL SURVEY   /   {:02} OF {WORLD_COUNT}   /   {:?}",
            w.id.0 + 1,
            w.kind
        ),
    );
    c.center(p + Vec2::Y * 264. * zoom, 40. * zoom, WHITE, &w.name);
    c.center(
        p - Vec2::Y * 256. * zoom,
        16.,
        color,
        format!("LANDMARK   /   {}", LANDMARKS[w.id.0 as usize]),
    );
    let key = format!("world.{}.arrival", slug(&w.name));
    if let Some(arrival) = voice(include_str!("../../../../assets/text/worlds.txt"), &key) {
        for (i, line) in wrap(arrival, 57).iter().enumerate() {
            c.center(
                p - Vec2::Y * (289. * zoom + 21. * i as f32),
                15.,
                WHITE,
                line,
            );
        }
    }

    c.rect(Rect::from_corners(vec2(54., -338.), vec2(574., 338.)), NAVY);
    c.ink.line(vec2(54., 338.), vec2(574., 338.), 3., color);
    let owner = match w.owner {
        Some(League) => "TIDAL LEAGUE",
        Some(_) => "CINDER SYNOD",
        None => "INDEPENDENT",
    };
    c.label(
        vec2(LEFT, 297.),
        16.,
        color,
        format!("{owner}   /   TURN {:02}", d.game.turn()),
    );
    c.button(
        Rect::from_center_size(vec2(451., 297.), vec2(186., 36.)),
        Action::Page(Page::Inspect),
        "Back / Esc",
        false,
    );
    let visible = d.game.sees(League, w.id);
    if visible {
        let population = super::homefront::count(d.game.population(w.id).into());
        let displaced = super::homefront::count(d.game.civil(w.id).displaced.into());
        c.label(
            vec2(LEFT, 268.),
            14.,
            QUIET,
            format!("Population {population}   /   {displaced} displaced"),
        );
    }
    c.label(vec2(LEFT, 237.), 24., WHITE, w.specialty());
    if visible {
        let title = match d.game.production(w.id) {
            Some(p) if p.strike => "Works / Strike",
            Some(p) if p.ship > 0 => "Works / Exporting",
            _ => "Works",
        };
        c.button(
            Rect::from_center_size(vec2(451., 237.), vec2(186., 36.)),
            Action::Page(Page::Industry),
            title,
            w.owner == Some(League),
        );
    }
    for (i, line) in wrap(w.specialty_hint(), 48).iter().enumerate() {
        c.label(vec2(LEFT, 201. - i as f32 * 20.), 15., QUIET, line);
    }
    divider(c, 153.);
    if visible {
        conditions(c, d, w);
    } else {
        c.label(vec2(LEFT, 111.), 19., QUIET, "Beyond sensor range");
        c.label(
            vec2(LEFT, 73.),
            15.,
            WHITE,
            "Bring a fleet within one lane to see local",
        );
        c.label(
            vec2(LEFT, 52.),
            15.,
            WHITE,
            "conditions, supply and defending forces.",
        );
    }
    divider(c, -42.);
    if visible && w.owner == Some(League) {
        projects(c, d);
    } else {
        c.label(vec2(LEFT, -76.), 16., QUIET, "NEIGHBOURING WORLDS");
        for (i, id) in d.game.neighbours(w.id).into_iter().enumerate() {
            let pos = vec2(194. + 240. * (i % 2) as f32, -122. - 43. * (i / 2) as f32);
            c.button(
                Rect::from_center_size(pos, vec2(220., 35.)),
                Action::World(id),
                d.name(id),
                false,
            );
        }
        c.label(
            vec2(LEFT, -292.),
            15.,
            QUIET,
            "Select a neighbouring world to inspect it.",
        );
    }
}

fn divider(c: &mut Chart, y: f32) {
    c.ink.line(vec2(LEFT, y), vec2(RIGHT, y), 2., BLUE);
}

fn conditions(c: &mut Chart, d: &Desk, w: &World) {
    let online = d.supplied()[w.id.0 as usize];
    let supply = if online { "Supplied" } else { "Off network" };
    let output = d.game.world_output(w.id);
    c.label(
        vec2(LEFT, 124.),
        17.,
        WHITE,
        format!("+{output} materiel / turn"),
    );
    c.label(
        vec2(334., 124.),
        16.,
        if online { LEAGUE } else { QUIET },
        supply,
    );
    let fleets = d.game.fleets().iter().filter(|f| f.at == w.id).count();
    c.label(
        vec2(LEFT, 94.),
        15.,
        QUIET,
        format!("Garrison: {}   /   Fleets: {}", w.garrison.len(), fleets),
    );
    c.label(
        vec2(375., 94.),
        15.,
        WHITE,
        if w.fortified {
            "Fortified"
        } else {
            "Unfortified"
        },
    );
    let support = if w.owner.is_none() {
        "Unclaimed".into()
    } else {
        format!("Allegiance {}%", w.allegiance)
    };
    let color = if w.resisting() { SYNOD } else { LEAGUE };
    c.label(vec2(LEFT, 55.), 15., color, support);
    c.label(
        vec2(334., 55.),
        15.,
        WHITE,
        format!("Damage {} / {MAX_DAMAGE}", w.damage),
    );
    let p = vec2(LEFT, 34.);
    c.ink.line(p, p + Vec2::X * 208., 6., BLUE);
    c.ink
        .line(p, p + Vec2::X * 2.08 * w.allegiance as f32, 6., color);
    if w.owner.is_some() {
        let threshold = p + Vec2::X * 2.08 * RESISTANCE_BELOW as f32;
        c.ink.line(
            threshold - Vec2::Y * 6.,
            threshold + Vec2::Y * 6.,
            1.5,
            WHITE,
        );
    }
    let segment = 213. / MAX_DAMAGE as f32;
    for i in 0..MAX_DAMAGE {
        let pos = vec2(334. + segment * i as f32, 34.);
        c.ink.line(
            pos,
            pos + Vec2::X * (segment - 6.),
            6.,
            if i < w.damage { SYNOD } else { BLUE },
        );
    }
    let mut notes = Vec::new();
    if let Some(occ) = w.occupation {
        notes.push(format!("{:?} occupation {}t", occ.by, occ.turns_left));
    }
    if w.wrecked > 0 {
        notes.push(format!("Yard wrecked {}t", w.wrecked));
    }
    if w.unrest > 0 {
        notes.push(format!("Unrest {}t", w.unrest));
    }
    if w.resisting() {
        notes.push("Resistance".into());
    }
    if w.owner.is_some() && w.local_output() < w.output {
        notes.push(format!("Local yield: {} of {}", w.local_output(), w.output));
    }
    if notes.is_empty() {
        let yard = if w.yard_works() {
            "Muster yard"
        } else {
            "No yard"
        };
        c.label(
            vec2(LEFT, -6.),
            15.,
            QUIET,
            if w.owner.is_some() {
                format!("{yard}   /   Resistance below {RESISTANCE_BELOW}% allegiance")
            } else {
                format!("{yard}   /   Base output: {}", w.output)
            },
        );
    } else {
        for (i, line) in wrap(&notes.join(" / "), 50).iter().enumerate() {
            c.label(vec2(LEFT, 1. - i as f32 * 18.), 14., SYNOD, line);
        }
    }
}

fn projects(c: &mut Chart, d: &Desk) {
    c.label(
        vec2(LEFT, -70.),
        15.,
        LEAGUE,
        format!(
            "ONE PROJECT HERE PER TURN   /   {} materiel",
            d.game.materiel(League)
        ),
    );
    let options = [Project::Fortify, Project::Rebuild]
        .map(|project| (project, d.game.can_project(League, d.at, project)));
    for (i, (project, availability)) in options.into_iter().enumerate() {
        let y = -117. - 94. * i as f32;
        let bounds = Rect::from_center_size(vec2(LEFT + 76., y), vec2(152., 42.));
        let label = format!("{project:?} / {}", project.cost());
        match availability {
            Ok(()) => c.button(bounds, Action::Project(project), label, true),
            Err(error) => {
                c.rect(bounds, BLUE.with_alpha(0.62));
                c.center(bounds.center(), 16., QUIET, label);
                // A shared restriction (occupation, phase or turn limit) only needs one notice.
                if i == 1 || options[1].1 != availability {
                    c.label(vec2(LEFT, y - 40.), 14., SYNOD, error.to_string());
                }
            }
        }
        for (j, line) in wrap(project.hint(), 33).iter().enumerate() {
            c.label(
                vec2(LEFT + 169., y + 11. - j as f32 * 18.),
                14.,
                WHITE,
                line,
            );
        }
    }
    divider(c, -279.);
    // The chart log also contains wrapped fragments from unrelated reports.
    if let Some(message) = d.log.last()
        && let Some(("Fortified" | "Rebuilt", world)) = message.split_once(' ')
        && world == d.name(d.at)
    {
        c.label(vec2(LEFT, -308.), 14., QUIET, "DISPATCH");
        c.label(vec2(LEFT + 96., -308.), 15., WHITE, message);
    } else {
        c.label(
            vec2(LEFT, -308.),
            15.,
            QUIET,
            "Works and projects share one slot per turn.",
        );
    }
}
