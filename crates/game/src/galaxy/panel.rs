//! The chart rail. Actions use the same rectangles as the visible controls.
use super::{Action, Desk, Page, chart::*, map::tint};
use bevy::prelude::*;
use campaign::{FleetOrder, Phase, Station, rules};
use sim::{Side, UnitKind};

const WIDTH: f32 = PANEL - 40.;
const PER_PAGE: usize = 16;
fn button(center: Vec2, width: f32) -> Rect {
    Rect::from_center_size(center, vec2(width, 32.))
}

pub(super) fn draw(c: &mut Chart, d: &Desk) {
    let game = &d.game;
    let half = c.half;
    let area = c.chart_area();
    let left = area.max.x + 20.;
    let x = left + WIDTH * 0.5;
    let top = area.max.y;
    let bottom = area.min.y;
    let head = half.y - HEADER * 0.5;
    c.rect(
        Rect::from_corners(vec2(area.max.x, bottom), vec2(half.x, top)),
        NAVY,
    );
    c.rect(Rect::from_corners(vec2(-half.x, top), half), NAVY);
    c.rect(Rect::from_corners(-half, vec2(half.x, bottom)), NAVY);
    c.ink.line(vec2(-half.x, top), vec2(half.x, top), 2., BLUE);
    c.ink
        .line(vec2(-half.x, bottom), vec2(half.x, bottom), 2., BLUE);
    c.ink.line(area.max, vec2(area.max.x, bottom), 2., BLUE);
    let start = -half.x + 24.;
    let side = Side::League;
    c.label(vec2(start, head + 11.), 14., LEAGUE, "TIDAL LEAGUE");
    c.label(
        vec2(start, head - 11.),
        16.,
        WHITE,
        format!("Turn {:02} / {}", game.turn(), rules::TURN_LIMIT),
    );
    c.label(
        vec2(start + 132., head + 10.),
        16.,
        WHITE,
        format!("{} materiel", game.materiel(side)),
    );
    let treaty = game.treaty_income(side);
    let forecast = if treaty == 0 {
        format!("+{} out  -{} upkeep", game.output(side), game.upkeep(side))
    } else {
        format!(
            "+{} {treaty:+} pact -{}",
            game.output(side),
            game.upkeep(side)
        )
    };
    c.label(vec2(start + 132., head - 11.), 14., QUIET, forecast);
    let selected = d.fleet.and_then(|id| game.fleet(id));
    let commander = selected.and_then(|f| game.commander(f));
    let officer = commander
        .filter(|o| o.side == side)
        .or_else(|| game.officers().iter().find(|o| o.side == side));
    let distress = game
        .worlds()
        .iter()
        .any(|w| w.owner == Some(side) && game.civil(w.id).warned);
    let mut right = area.max.x - 12.;
    for (width, page, title) in [
        (82., Some(Page::Chronicle(0)), "Reports"),
        (92., officer.map(|o| Page::Record(o.id, 0)), "Officers"),
        (108., Some(Page::Homefront(0)), "Homefront"),
        (86., Some(Page::Embassy(0)), "Embassy"),
        (106., Some(Page::Admiralty), "Admiralty"),
        (46., Some(Page::Quarters), "HQ"),
    ] {
        if let Some(page) = page {
            let at = vec2(right - width * 0.5, head);
            c.button(button(at, width), Action::Page(page), title, false);
            if distress && page == Page::Homefront(0) {
                c.ink
                    .line(at + vec2(-54., -17.), at + vec2(54., -17.), 3., SYNOD);
            }
            right -= width + 6.;
        }
    }
    c.button(
        button(vec2(left + 36., head), 72.),
        Action::Save,
        "Save",
        false,
    );
    c.button(
        button(vec2(left + 116., head), 72.),
        Action::Load,
        "Load",
        false,
    );
    let main = vec2(left + 222., head);
    if d.progress < 1. {
        c.center(main, 16., LEAGUE, "In transit");
    } else {
        match game.phase() {
            Phase::Orders => c.button(button(main, 124.), Action::Advance, "End turn", true),
            Phase::Battles => c.button(
                button(main, 124.),
                Action::Page(Page::Brief),
                "Briefing",
                true,
            ),
            Phase::Over(_) => c.button(
                button(main, 124.),
                Action::Page(Page::Final),
                "Result",
                false,
            ),
        }
    }
    if game.phase() == Phase::Orders && d.progress >= 1. {
        c.button(
            button(vec2(left + 66., bottom - 22.), 132.),
            Action::Delegate,
            "Delegate",
            false,
        );
    }
    let foot = bottom - 22.;
    let decisions = game.dilemmas().len();
    if d.progress >= 1. {
        c.button(
            button(vec2(start + 48., foot), 96.),
            Action::Page(Page::Intelligence),
            "Front",
            false,
        );
        c.button(
            button(vec2(start + 158., foot), 108.),
            Action::Page(Page::Letters),
            if game.has_letter() {
                "New letter"
            } else {
                "Letters"
            },
            game.has_letter(),
        );
        let chamber = game.council();
        c.button(
            button(vec2(start + 275., foot), 110.),
            Action::Page(Page::Council(chamber.index)),
            if chamber.pending { "Vote" } else { "Council" },
            chamber.pending,
        );
    }
    let status = vec2(start + 348., foot);
    if matches!(c.hover, Some(Action::Delegate)) {
        c.label(
            status,
            14.,
            LEAGUE,
            "Staff can spend funds. You can revise their orders.",
        );
    } else if game.phase() == Phase::Orders && decisions > 0 && d.progress >= 1. {
        c.button(
            button(status + vec2(84., 0.), 168.),
            Action::Page(Page::Decisions(0)),
            format!("Decisions ({decisions})"),
            true,
        );
        c.label(
            status + vec2(183., 0.),
            14.,
            QUIET,
            "Staff handle skipped requests.",
        );
    } else {
        let hint = if d.targeting {
            "Click destination   /   Esc to cancel"
        } else {
            "WASD pan   Wheel zoom   Home reset   RMB send"
        };
        c.label(status, 15., QUIET, hint);
    }
    c.button(
        button(vec2(left + 216., bottom - 22.), 136.),
        Action::Page(Page::Guide),
        "Menu / help",
        false,
    );
    let line = |dy| vec2(left, top - dy);
    let row = |dy| button(vec2(x, top - dy), WIDTH);
    if d.page == Page::Intel {
        c.label(line(34.), 18., SYNOD, "SYNOD MOVEMENTS");
        c.label(line(65.), 14., QUIET, "Within sensor range");
        let mut y = 110.;
        for &(id, from, to) in &d.moves {
            let Some(f) = game.fleet(id).filter(|f| f.side == Side::Synod) else {
                continue;
            };
            c.label(line(y), 16., SYNOD, &f.name);
            c.label(
                line(y + 21.),
                14.,
                WHITE,
                format!("{} > {}", d.name(from), d.name(to)),
            );
            y += 52.;
        }
        if y == 110. {
            c.label(line(y), 15., WHITE, "No enemy movement in sight.");
        }
        if !game.pending_battles().is_empty() {
            c.label(
                line(top - bottom - 142.),
                16.,
                WHITE,
                format!("{} pending. Open Briefing.", game.pending_battles().len()),
            );
        }
        c.button(
            row(top - bottom - 70.),
            Action::Page(Page::Inspect),
            "Inspect chart",
            false,
        );
        return;
    }
    if let Page::Log(page) = d.page {
        c.label(line(32.), 20., WHITE, "Reports");
        c.button(
            button(vec2(x + 97., top - 32.), 90.),
            Action::Page(Page::Inspect),
            "Close",
            false,
        );
        let end = d.log.len().saturating_sub(page * PER_PAGE);
        for (i, s) in d.log[end.saturating_sub(PER_PAGE)..end].iter().enumerate() {
            c.label(line(78. + i as f32 * 32.), 14., QUIET, s);
        }
        if page > 0 {
            c.button(
                button(vec2(left + 62., bottom + 34.), 124.),
                Action::Page(Page::Log(page - 1)),
                "Newer",
                false,
            );
        }
        if (page + 1) * PER_PAGE < d.log.len() {
            c.button(
                button(vec2(x + 80., bottom + 34.), 124.),
                Action::Page(Page::Log(page + 1)),
                "Older",
                false,
            );
        }
        return;
    }
    let world = game.world(d.at).unwrap();
    let local = game.sees(side, d.at);
    let can_order = game.phase() == Phase::Orders && d.progress >= 1.;
    let owner = match world.owner {
        Some(Side::League) => "League",
        Some(Side::Synod) => "Synod",
        None => "Independent",
    };
    let supply = if !local {
        "No signal"
    } else if d.supplied()[d.at.0 as usize] {
        "Supplied"
    } else {
        "Off network"
    };
    let class = if world.capital_of.is_some() {
        "Capital"
    } else if world.yard {
        "Muster yard"
    } else {
        "World"
    };
    c.label(
        line(26.),
        14.,
        tint(world.owner),
        if let Some(occ) = world.occupation.filter(|_| local) {
            format!("{:?} occupation / {}t left", occ.by, occ.turns_left)
        } else {
            format!("{class} / {owner} / {supply}")
        },
    );
    let size = if world.name.len() > 12 { 20. } else { 24. };
    c.label(line(59.), size, WHITE, &world.name);
    if d.progress >= 1. {
        c.button(
            button(line(59.) + Vec2::X * (WIDTH - 45.), 90.),
            Action::Page(Page::Survey),
            "Survey",
            true,
        );
    }
    let status = if local {
        format!(
            "{:?}   +{}   Garrison: {}",
            world.kind,
            game.world_output(d.at),
            world.garrison.len()
        )
    } else {
        format!("{:?}   Output ?   Garrison ?", world.kind)
    };
    c.label(line(92.), 15., QUIET, status);
    if let Page::Send(squad) = d.page {
        c.label(line(134.), 16., WHITE, "Transfer squad to");
        let mut y = 174.;
        if world.owner == Some(side) {
            if selected.is_some() {
                c.button(
                    row(y),
                    Action::Transfer(squad, Station::World(d.at)),
                    "Garrison",
                    false,
                );
            } else {
                c.button(row(y), Action::Form(squad), "Form new fleet", true);
            }
            y += 38.;
        }
        for f in game
            .fleets()
            .iter()
            .filter(|f| f.side == side && f.at == d.at && Some(f.id) != d.fleet)
        {
            c.button(
                row(y),
                Action::Transfer(squad, Station::Fleet(f.id)),
                &f.name,
                false,
            );
            y += 38.;
        }
        c.button(row(y), Action::Page(Page::Inspect), "Cancel", false);
        return;
    }
    let squads = selected.map_or(&world.garrison, |f| &f.squads);
    if d.page == Page::Roster {
        c.label(line(135.), 16., WHITE, "Select a squad to transfer");
        for (i, s) in squads.iter().enumerate() {
            let y = 176. + i as f32 * 43.;
            c.button(
                row(y),
                Action::Page(Page::Send(s.id)),
                format!(
                    "{:?} #{}  {:.0}%  rank {}",
                    s.kind,
                    s.id.0,
                    100. * s.strength(),
                    s.rank()
                ),
                false,
            );
        }
        c.button(row(532.), Action::Page(Page::Inspect), "Back", false);
        return;
    }
    if let Some(f) = selected {
        c.label(line(137.), 20., tint(Some(f.side)), &f.name);
        c.label(
            line(168.),
            16.,
            WHITE,
            format!(
                "{}   /   {:.1} effective",
                super::count(squads.len(), "squad"),
                f.strength()
            ),
        );
        let feed = if game.in_supply(f.side, d.at) {
            "Connected"
        } else {
            "Using reserves"
        };
        c.label(
            line(194.),
            16.,
            QUIET,
            format!("{feed}   Supply {}/{}", f.supply, rules::MAX_SUPPLY),
        );
        if let Some(o) = commander {
            if o.side == side {
                c.button(
                    row(227.),
                    Action::Page(Page::Record(o.id, 0)),
                    format!("Record  /  {}", o.name),
                    false,
                );
            } else {
                c.label(line(220.), 15., QUIET, format!("Command  {}", o.name));
            }
        }
        if f.side == side && can_order {
            let order = match f.order {
                FleetOrder::Move(to) => format!("Course  /  {}", d.name(to)),
                FleetOrder::Patrol => "Patrol friendly neighbours".into(),
                FleetOrder::Hold => "Holding position".into(),
            };
            c.label(line(265.), 16., LEAGUE, order);
            for (i, (a, name)) in [
                (Action::Target, "Move"),
                (Action::Order(FleetOrder::Patrol), "Patrol"),
                (Action::Order(FleetOrder::Hold), "Hold"),
            ]
            .into_iter()
            .enumerate()
            {
                c.button(
                    button(line(305.) + Vec2::X * (45. + 97. * i as f32), 90.),
                    a,
                    name,
                    i == 0,
                );
            }
            c.button(
                row(351.),
                Action::Page(Page::Roster),
                "Transfer squads",
                false,
            );
        }
        c.button(row(395.), Action::World(d.at), "Inspect world", false);
        if top - bottom >= 710. {
            c.label(line(453.), 14., QUIET, "OTHER LEAGUE FLEETS");
            for (i, other) in game
                .fleets()
                .iter()
                .filter(|o| o.side == side && o.id != f.id)
                .enumerate()
            {
                let y = 490. + i as f32 * 39.;
                if y > top - bottom - 172. {
                    break;
                }
                c.button(row(y), Action::Fleet(other.id), &other.name, false);
            }
        }
    } else {
        let p = line(167.) + Vec2::X * 53.;
        c.ink.disk(p, 59., tint(world.owner).with_alpha(0.44), NAVY);
        c.ink.world(p, 38., world.id);
        let about = campaign::content::worlds()[world.id.0 as usize].about;
        for (i, sentence) in super::dispatch::wrap(about, 19).iter().take(6).enumerate() {
            c.label(
                line(128. + i as f32 * 17.) + Vec2::X * 115.,
                14.,
                QUIET,
                sentence,
            );
        }
        let mut y = 240.;
        if world.owner == Some(side) && can_order {
            if world.wrecked > 0 {
                c.label(
                    line(y),
                    15.,
                    SYNOD,
                    format!(
                        "Yard wrecked / {} left",
                        super::count(world.wrecked as usize, "turn")
                    ),
                );
                y += 36.;
            }
            if world.yard_works() {
                c.label(line(y), 14., LEAGUE, "MUSTER   /   materiel per squad");
                y += 34.;
                for (i, kind) in UnitKind::ALL.into_iter().enumerate() {
                    let price = rules::build_cost(side, kind).0;
                    let pos = vec2(69. + (i % 2) as f32 * 146., -38. * (i / 2) as f32);
                    c.button(
                        button(line(y) + pos, 138.),
                        Action::Raise(kind),
                        format!("{kind:?} {price}"),
                        false,
                    );
                }
                y += 38. * UnitKind::ALL.len().div_ceil(2) as f32 - 4.;
                let queue = world
                    .building
                    .iter()
                    .map(|b| format!("{:?}: {}t", b.kind, b.turns_left))
                    .collect::<Vec<_>>()
                    .join("    ");
                c.label(
                    line(y),
                    14.,
                    QUIET,
                    if queue.is_empty() {
                        "Yard idle"
                    } else {
                        &queue
                    },
                );
                y += 36.;
            }
            if !squads.is_empty() {
                c.button(
                    row(y),
                    Action::Page(Page::Roster),
                    "Form or reinforce fleet",
                    false,
                );
                y += 42.;
            }
        }
        if local && y + 36. <= top - bottom - 159. {
            let heading = if game.fleets().iter().any(|f| f.at == world.id) {
                "FLEETS IN ORBIT"
            } else {
                "No fleets in orbit"
            };
            c.label(line(y), 14., QUIET, heading);
            for f in game.fleets().iter().filter(|f| f.at == world.id) {
                y += 36.;
                if y > top - bottom - 159. {
                    break;
                }
                c.button(
                    row(y),
                    Action::Fleet(f.id),
                    format!("{}   /   {}", f.name, f.squads.len()),
                    false,
                );
            }
        } else if !local {
            c.label(line(y), 16., QUIET, "Beyond sensor range");
        }
    }
    c.ink.line(
        vec2(left, bottom + 144.),
        vec2(left + WIDTH, bottom + 144.),
        2.,
        BLUE,
    );
    let status = match game.phase() {
        Phase::Orders
            if game.turn() == 1
                && d.log
                    .last()
                    .is_some_and(|s| s == super::dispatch::FIRST_ORDER) =>
        {
            "FIRST TURN  /  SUGGESTED MOVE".into()
        }
        Phase::Orders => "DISPATCH".into(),
        Phase::Battles => format!("PENDING BATTLES: {}", game.pending_battles().len()),
        Phase::Over(o) => format!("War ended   /   {}", super::verdict(o.winner)),
    };
    c.label(vec2(left, bottom + 118.), 15., LEAGUE, status);
    for (i, s) in d.log.iter().rev().take(3).enumerate() {
        c.label(
            vec2(left, bottom + 32. + i as f32 * 28.),
            14.,
            if i == 0 { WHITE } else { QUIET },
            s,
        );
    }
}
