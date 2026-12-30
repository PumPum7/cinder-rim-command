//! Local works. Stocks are current; the next shift comes from the campaign's projection.
use super::{Action, Desk, Page, chart::*, dispatch::wrap, map::tint};
use bevy::prelude::*;
use campaign::{Production, Works, World};
use sim::Side::{League, Synod};

const LEFT: f32 = -513.;
const RIGHT: f32 = 513.;

pub(super) fn draw(c: &mut Chart, d: &Desk) {
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1120., 670.)), NAVY);
    c.button(
        Rect::from_center_size(vec2(415., 274.), vec2(196., 42.)),
        Action::Page(Page::Survey),
        "Back to Survey",
        false,
    );
    let Some(w) = d.game.world(d.at) else { return };
    let color = tint(w.owner);
    c.ink.line(vec2(-560., 335.), vec2(560., 335.), 3., color);
    c.ink.world(vec2(-468., 273.), 35., w.id);
    let owner = match w.owner {
        Some(League) => "LEAGUE",
        Some(Synod) => "SYNOD",
        None => "INDEPENDENT",
    };
    c.label(
        vec2(-394., 296.),
        15.,
        color,
        format!("{owner} WORKS   /   TURN {:02}", d.game.turn()),
    );
    c.label(vec2(-394., 256.), 30., WHITE, &w.name);
    if !d.game.sees(League, w.id) {
        c.center(Vec2::ZERO, 18., QUIET, "Beyond sensor range");
        return;
    }
    let Some(prod) = d.game.production(w.id) else {
        return;
    };
    let supply = if prod.supplied {
        "Supplied"
    } else {
        "Off network"
    };
    let staff = if prod.garrisoned {
        "Garrison present"
    } else {
        "No garrison"
    };
    c.label(
        vec2(LEFT, 196.),
        16.,
        QUIET,
        format!("{supply}   /   {staff}   /   Allegiance {}%", w.allegiance),
    );
    c.label(
        vec2(134., 196.),
        16.,
        QUIET,
        format!("Base income: +{} materiel", d.game.world_output(w.id)),
    );
    chain(c, &prod);
    let hint = if w.owner.is_none() {
        "Production starts under local control."
    } else if w.occupation.is_some() || w.unrest > 0 || w.wrecked > 0 {
        "Local disruption stops work. Check Survey for remaining turns."
    } else if prod.strike {
        "Rebuild raises allegiance. Work resumes at 60%, or 40% with a garrison."
    } else if !prod.refinery {
        "A refinery converts three raw units into one finished unit."
    } else if !prod.supplied && prod.goods == Production::GOODS_CAP {
        "Restore supply to ship stored goods and restart processing."
    } else if !prod.supplied {
        "Processing can continue, but exports need a supply link."
    } else if !prod.garrisoned {
        "A garrison lowers the strike threshold from 60% to 40% allegiance."
    } else {
        "Finished goods can ship on the same turn they are made."
    };
    c.label(
        vec2(LEFT, -53.),
        16.,
        if prod.strike || !prod.supplied {
            SYNOD
        } else {
            LEAGUE
        },
        prod.status,
    );
    c.label(vec2(-294., -53.), 15., WHITE, hint);
    c.ink.line(vec2(LEFT, -86.), vec2(RIGHT, -86.), 2., BLUE);
    investments(c, d, w, &prod);
}

fn chain(c: &mut Chart, p: &Production) {
    for (i, (heading, title)) in [
        ("01   /   HARVEST", p.raw_name),
        ("02   /   PROCESS", p.goods_name),
        ("03   /   EXPORT", "Materiel"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = LEFT + 363. * i as f32;
        let pos = |y| vec2(x + 18., y);
        c.rect(
            Rect::from_corners(vec2(x, -17.), vec2(x + 300., 162.)),
            BLUE.with_alpha(0.61),
        );
        c.ink.line(vec2(x, 162.), vec2(x + 300., 162.), 2., LEAGUE);
        c.label(pos(137.), 14., LEAGUE, heading);
        c.label(pos(102.), 20., WHITE, title);
        let (stock, limit, rate) = match i {
            0 => (
                p.raw,
                Production::RAW_CAP,
                format!("Next turn: +{} raw", p.harvest),
            ),
            1 => (
                p.goods,
                Production::GOODS_CAP,
                format!("Next turn: +{} finished", p.process),
            ),
            _ => {
                c.label(
                    pos(59.),
                    19.,
                    if p.ship > 0 { LEAGUE } else { QUIET },
                    format!("+{} next turn", p.ship),
                );
                c.label(pos(8.), 15., QUIET, "1 finished = 1 materiel");
                continue;
            }
        };
        c.label(
            pos(67.),
            15.,
            QUIET,
            format!("In stock   {stock} / {limit}"),
        );
        let stride = 264. / limit as f32;
        for n in 0..limit {
            let start = pos(43.) + Vec2::X * n as f32 * stride;
            c.ink.line(
                start,
                start + Vec2::X * (stride - 5.),
                10.,
                if n < stock { LEAGUE } else { NAVY },
            );
        }
        c.label(pos(8.), 15., WHITE, rate);
        let tip = vec2(x + 348., 74.);
        let active = if i == 0 { p.process > 0 } else { p.ship > 0 };
        let color = if active { LEAGUE } else { QUIET };
        c.ink.line(tip - Vec2::X * 31., tip, 2., color);
        for sign in [-1., 1.] {
            c.ink.line(tip + vec2(-9., sign * 7.), tip, 2., color);
        }
        c.center(
            tip + vec2(-16., 22.),
            14.,
            color,
            if i == 0 { "3:1" } else { "1:1" },
        );
    }
}

fn investments(c: &mut Chart, d: &Desk, w: &World, p: &Production) {
    let own = w.owner == Some(League);
    let title = if own {
        format!(
            "INFRASTRUCTURE   /   {} materiel available",
            d.game.materiel(League)
        )
    } else {
        "INFRASTRUCTURE   /   Observation only".into()
    };
    c.label(vec2(LEFT, -117.), 16., LEAGUE, title);
    for (i, works) in Works::ALL.into_iter().enumerate() {
        let x = LEFT + i as f32 * 534.;
        let bounds = Rect::from_center_size(vec2(x + 246., -165.), vec2(492., 40.));
        let label = format!("Build {works:?}   /   {} materiel", works.cost());
        let installed = p.built(works);
        if installed || !own {
            let state = if installed {
                "Installed"
            } else {
                "Not installed"
            };
            c.label(
                vec2(x, -165.),
                18.,
                WHITE,
                format!("{works:?}   /   {state}"),
            );
        } else {
            match d.game.can_build_works(League, w.id, works) {
                Ok(()) => c.button(bounds, Action::Works(works), label, true),
                Err(error) => {
                    c.rect(bounds, BLUE.with_alpha(0.65));
                    c.center(bounds.center(), 16., QUIET, label);
                    c.label(vec2(x, -254.), 14., SYNOD, error.to_string());
                }
            }
        }
        for (j, text) in wrap(works.hint(), 52).iter().enumerate() {
            c.label(vec2(x, -209. - 20. * j as f32), 15., WHITE, text);
        }
    }
    // Only show the complete, local construction notice, never a fragment of the chart log.
    let message = d.log.last().filter(|line| {
        own && matches!(
            line.split_once(": "),
            Some((name, "Refinery built" | "Extractor built")) if name == w.name.as_str()
        )
    });
    let note = if let Some(line) = message {
        line.as_str()
    } else if own {
        "Building spends materiel now and uses this world's project for the turn."
    } else {
        "Only the controlling side can invest here."
    };
    c.label(
        vec2(LEFT, -297.),
        15.,
        if message.is_some() { LEAGUE } else { QUIET },
        note,
    );
}
