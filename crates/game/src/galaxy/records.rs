//! Read-only service records. Never reveal enemy assignments through a cross-line bond.
use super::{Action, Desk, Page, chart::*, dispatch::wrap};
use crate::ui::dispatch::variant;
use bevy::prelude::*;
use campaign::{Bond, Campaign, Deed, Memory, Officer, OfficerId, OfficerStatus, Station, rules};
use sim::Side;

const MAIN: f32 = -245.;
const NOTES: f32 = 170.;
const PAGE: usize = 12;
const BONDS: usize = 3;
const HONOURS: usize = 4;
const GOLD: Color = Color::srgb_u8(233, 201, 140);
const PLAQUE: Color = Color::srgb_u8(14, 33, 48);

fn button(x: f32, y: f32, width: f32) -> Rect {
    Rect::from_center_size(vec2(x, y), vec2(width, 32.))
}

pub(super) fn draw(c: &mut Chart, d: &Desk, id: OfficerId, bonds: usize) {
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1140., 660.)), NAVY);
    c.ink.line(vec2(-570., 330.), vec2(570., 330.), 3., LEAGUE);
    for x in [-268., 148.] {
        c.ink.line(vec2(x, 305.), vec2(x, -306.), 2., BLUE);
    }
    c.button(
        button(443., 281., 202.),
        Action::Page(Page::Inspect),
        "Back to chart / Esc",
        false,
    );
    let Some(o) = d.game.officer(id).filter(|o| o.side == Side::League) else {
        return;
    };
    index(c, d, id);
    service(c, d, o);
    traits(c, o);
    marks(c, o);
    relationships(c, d, o, bonds);
    history(c, d, o);
}

pub(super) fn memorial(c: &mut Chart, d: &Desk, page: usize) {
    let mut roll: Vec<_> = d
        .game
        .officers()
        .iter()
        .filter(|o| o.side == Side::League)
        .collect();
    let fallen = roll
        .iter()
        .filter(|o| last_deed(o, Deed::Killed).is_some())
        .count();
    let missing = roll
        .iter()
        .filter(|o| last_deed(o, Deed::Vanished).is_some())
        .count();
    let pages = roll.len().div_ceil(HONOURS).max(1);
    let page = page.min(pages - 1);
    let index = roll
        .first()
        .map_or(Page::Inspect, |o| Page::Record(o.id, 0));
    // Put confirmed losses first; retain commission order within each section.
    roll.sort_by_key(|o| (last_deed(o, Deed::Killed).is_none(), o.id));

    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1140., 660.)), NAVY);
    c.ink.line(vec2(-570., 330.), vec2(570., 330.), 3., GOLD);
    c.label(
        vec2(-546., 302.),
        14.,
        GOLD,
        "LEAGUE COMMAND  /  SERVICE ARCHIVE",
    );
    c.label(vec2(-546., 264.), 35., WHITE, "Officer Memorial");
    c.label(
        vec2(-546., 228.),
        17.,
        QUIET,
        "The honour roll of the fallen and those still serving.",
    );
    for (x, count, label) in [
        (177., roll.len(), "ON THE ROLL"),
        (327., fallen, "CONFIRMED FALLEN"),
        (482., missing, "UNACCOUNTED FOR"),
    ] {
        c.center(vec2(x, 271.), 30., GOLD, format!("{count:02}"));
        c.center(vec2(x, 236.), 12., QUIET, label);
    }
    if roll.is_empty() {
        c.center(
            vec2(0., 40.),
            20.,
            QUIET,
            "No League careers have been entered on the roll.",
        );
    }
    for (i, o) in roll.iter().skip(page * HONOURS).take(HONOURS).enumerate() {
        let origin = vec2(-546. + (i % 2) as f32 * 554., 200. - (i / 2) as f32 * 226.);
        dossier(c, d, o, origin);
    }
    if page > 0 {
        c.button(
            button(-485., -291., 122.),
            Action::Page(Page::Memorial(page - 1)),
            "Previous",
            false,
        );
    }
    if page + 1 < pages {
        c.button(
            button(-348., -291., 122.),
            Action::Page(Page::Memorial(page + 1)),
            "Next",
            false,
        );
    }
    c.center(
        vec2(0., -291.),
        15.,
        QUIET,
        format!("HONOUR ROLL   /   {} OF {pages}", page + 1),
    );
    c.button(
        button(455., -291., 186.),
        Action::Page(index),
        "Officer records",
        false,
    );
}

fn last_deed(o: &Officer, deed: Deed) -> Option<&Memory> {
    o.history.iter().rev().find(|m| m.deed == deed)
}

fn dossier(c: &mut Chart, d: &Desk, o: &Officer, origin: Vec2) {
    let terminal = last_deed(o, Deed::Killed).or_else(|| last_deed(o, Deed::Vanished));
    let (suffix, status, accent) = match o.status {
        OfficerStatus::Dead => match terminal.map(|m| m.deed) {
            Some(Deed::Killed) => ("", "CONFIRMED FALLEN", GOLD),
            Some(Deed::Vanished) => ("", "UNACCOUNTED FOR", QUIET),
            _ => ("", "NO VERIFIED FATE", QUIET),
        },
        OfficerStatus::Wounded { .. } => ("_wounded", "WOUNDED", SYNOD),
        OfficerStatus::Captive { .. } => ("_captured", "IN CAPTIVITY", SYNOD),
        OfficerStatus::Active => ("", "IN SERVICE", LEAGUE),
    };
    c.rect(
        Rect::from_center_size(origin + vec2(269., -105.), vec2(538., 210.)),
        PLAQUE,
    );
    c.ink.line(origin, origin + vec2(0., -210.), 3., accent);
    let portrait_at = origin + vec2(67., -86.);
    portrait(c, o, suffix, portrait_at, 132., accent);
    let at = |y| origin + vec2(136., y);
    c.label(at(-21.), 13., accent, status);
    c.label(at(-48.), 24., WHITE, &o.name);
    c.label(
        at(-75.),
        15.,
        QUIET,
        format!("{}  /  {:?}", o.title, o.branch),
    );
    c.label(
        at(-98.),
        16.,
        WHITE,
        format!("Rank {}   /   {} XP", o.rank(), o.experience),
    );
    if let Some(m) = last_deed(o, Deed::Promoted) {
        c.label(
            at(-121.),
            14.,
            GOLD,
            format!("Last recorded promotion   /   T{:02}", m.turn),
        );
    }
    if let Some(m) = terminal.or_else(|| o.history.iter().rev().find(|m| m.deed != Deed::Promoted))
    {
        let note = format!("T{:02}  /  {}", m.turn, d.game.tell(m));
        let lines = wrap(&note, 49);
        for (i, line) in lines.iter().take(2).enumerate() {
            let end = if i == 1 && lines.len() > 2 { "…" } else { "" };
            c.label(
                at(-142. - i as f32 * 16.),
                14.,
                QUIET,
                format!("{line}{end}"),
            );
        }
    }
    c.button(
        button(origin.x + 212., origin.y - 185., 152.),
        Action::Page(Page::Record(o.id, 0)),
        "Service record",
        false,
    );
}

fn portrait(c: &mut Chart, o: &Officer, suffix: &str, pos: Vec2, height: f32, accent: Color) {
    if c.illustrated(&o.name) {
        c.poster(&o.name, suffix, pos, height, accent);
    } else {
        c.rect(Rect::from_center_size(pos, vec2(0.8, 1.) * height), BLUE);
        c.ink.icon(pos, o.branch, height * 0.48, accent);
    }
}

fn index(c: &mut Chart, d: &Desk, id: OfficerId) {
    let all: Vec<_> = d
        .game
        .officers()
        .iter()
        .filter(|o| o.side == Side::League)
        .collect();
    let page = all.iter().position(|o| o.id == id).unwrap_or_default() / PAGE;
    let pages = all.len().div_ceil(PAGE);
    c.label(vec2(-543., 281.), 18., LEAGUE, "LEAGUE OFFICERS");
    c.label(
        vec2(-543., 245.),
        15.,
        QUIET,
        format!("Service records   /   {} of {pages}", page + 1),
    );
    let select = |id| Action::Page(Page::Record(id, 0));
    for (i, o) in all.iter().skip(page * PAGE).take(PAGE).enumerate() {
        let y = 201. - i as f32 * 38.;
        c.button(button(-416., y, 250.), select(o.id), &o.name, o.id == id);
    }
    if page > 0 {
        c.button(
            button(-482., -261., 118.),
            select(all[(page - 1) * PAGE].id),
            "Previous",
            false,
        );
    }
    if page + 1 < pages {
        c.button(
            button(-350., -261., 118.),
            select(all[(page + 1) * PAGE].id),
            "Next",
            false,
        );
    }
    c.button(
        button(-416., -303., 250.),
        Action::Page(Page::Memorial(0)),
        "Officer memorial",
        false,
    );
}

fn service(c: &mut Chart, d: &Desk, o: &Officer) {
    let squad = d.game.squads().find(|s| s.officer == Some(o.id));
    let (suffix, status) = match o.status {
        OfficerStatus::Active if squad.is_none() => ("", "In reserve".to_owned()),
        OfficerStatus::Active => ("", "On duty".to_owned()),
        OfficerStatus::Wounded { turns } => ("_wounded", format!("Wounded / {turns}t left")),
        OfficerStatus::Captive { turns } => ("_captured", format!("Captive / {turns}t held")),
        OfficerStatus::Dead if last_deed(o, Deed::Killed).is_some() => {
            ("", "Confirmed fallen".to_owned())
        }
        OfficerStatus::Dead => ("", "Fate unconfirmed".to_owned()),
    };
    c.label(vec2(MAIN, 281.), 26., WHITE, &o.name);
    portrait(c, o, suffix, vec2(MAIN + 56., 162.), 140., LEAGUE);
    let at = |y| vec2(MAIN + 132., y);
    c.label(at(225.), 16., WHITE, &o.title);
    c.label(at(202.), 15., QUIET, format!("{:?}", o.branch));
    c.label(at(181.), 15., QUIET, status);
    c.label(
        at(151.),
        18.,
        LEAGUE,
        format!("Rank {}   /   {} XP", o.rank(), o.experience),
    );
    let bonus = rules::OFFICER_RANK_ACCURACY * o.rank() as f32 * 100.;
    c.label(
        at(127.),
        15.,
        QUIET,
        format!("Rank: +{bonus:.0}% base accuracy"),
    );
    if o.defiant {
        c.label(at(101.), 15., SYNOD, "Defiant next battle");
    }
    if let Some(s) = squad {
        c.label(vec2(MAIN, 65.), 16., WHITE, &s.name);
        let post = match d.game.station(s.id) {
            Some(Station::Fleet(id)) => d
                .game
                .fleet(id)
                .map(|f| format!("{} / {}", f.name, d.name(f.at))),
            Some(Station::World(w)) => Some(format!("Garrison / {}", d.name(w))),
            None => None,
        };
        if let Some(text) = post {
            c.label(vec2(MAIN, 43.), 15., QUIET, text);
        }
    } else if let Some(world) = o.raised_at {
        c.label(
            vec2(MAIN, 65.),
            16.,
            QUIET,
            format!("Commissioned at {}", d.name(world)),
        );
    }
    if let Some((mentor, junior)) = d.game.mentorship(o.id) {
        let (role, other) = if o.id == mentor {
            ("Mentors", junior)
        } else {
            ("Mentored by", mentor)
        };
        if let Some(other) = d.game.officer(other) {
            c.label(
                vec2(MAIN, 23.),
                14.,
                GOLD,
                format!(
                    "{role} {}  /  +{} junior XP",
                    other.name,
                    Campaign::MENTORSHIP_XP
                ),
            );
        }
    } else if squad.is_some() && o.status == OfficerStatus::Active && o.rank() == 0 {
        c.label(
            vec2(MAIN, 23.),
            14.,
            QUIET,
            "A rank 1+ officer here can mentor juniors.",
        );
    }
}

fn traits(c: &mut Chart, o: &Officer) {
    c.label(
        vec2(MAIN, -3.),
        14.,
        LEAGUE,
        "TRAITS   /   CHANGE SINCE COMMISSION",
    );
    let t = o.traits;
    let base = o.origin;
    for (i, (name, value, initial)) in [
        ("Loyalty", t.loyalty, base.loyalty),
        ("Aggression", t.aggression, base.aggression),
        ("Caution", t.caution, base.caution),
        ("Cunning", t.cunning, base.cunning),
    ]
    .into_iter()
    .enumerate()
    {
        let y = -29. - i as f32 * 24.;
        c.label(vec2(MAIN, y), 15., WHITE, name);
        let p = vec2(MAIN + 107., y);
        let width = Vec2::X * 145.;
        c.ink.line(p, p + width, 7., BLUE);
        c.ink.line(p, p + width * value, 7., LEAGUE);
        c.label(vec2(24., y), 15., WHITE, format!("{:.0}%", value * 100.));
        let change = ((value - initial) * 100.).round() as i32;
        if change != 0 {
            c.label(
                vec2(80., y),
                15.,
                if change < 0 { SYNOD } else { LEAGUE },
                format!("{change:+}"),
            );
        }
    }
}

fn marks(c: &mut Chart, o: &Officer) {
    c.label(vec2(MAIN, -136.), 14., LEAGUE, "MARKS");
    if o.marks.is_empty() {
        c.label(vec2(MAIN, -164.), 15., QUIET, "No marks yet.");
    }
    for (i, mark) in o.marks.iter().rev().enumerate() {
        let key = format!("mark.{}", mark.id());
        let y = -161. - i as f32 * 55.;
        c.label(
            vec2(MAIN, y),
            15.,
            WHITE,
            variant(&key, 0).unwrap_or(mark.id()),
        );
        if let Some(card) = variant(&format!("{key}.card"), 0) {
            for (j, line) in wrap(card, 43).iter().enumerate() {
                c.label(vec2(MAIN, y - 17. - j as f32 * 16.), 14., QUIET, line);
            }
        }
    }
}

fn relationships(c: &mut Chart, d: &Desk, o: &Officer, page: usize) {
    let ties = d.game.relationships(o.id);
    c.label(vec2(NOTES, 281.), 16., LEAGUE, "BONDS / RIVALS");
    if ties.is_empty() {
        c.label(vec2(NOTES, 215.), 15., QUIET, "No personal ties on file.");
    }
    let pages = ties.len().div_ceil(BONDS);
    if pages > 1 {
        c.button(
            button(465., 237., 158.),
            Action::Page(Page::Record(o.id, (page + 1) % pages)),
            format!("More   {} / {pages}", page + 1),
            false,
        );
    }
    for (i, &(id, bond)) in ties.iter().skip(page * BONDS).take(BONDS).enumerate() {
        let Some(other) = d.game.officer(id) else {
            continue;
        };
        let y = 202. - i as f32 * 55.;
        let color = if bond.is_friend() { LEAGUE } else { SYNOD };
        c.label(vec2(NOTES, y), 16., color, format!("{bond:?}"));
        c.label(vec2(NOTES + 90., y), 16., WHITE, &other.name);
        let note = match (other.side, bond) {
            (Side::Synod, b) if b.is_friend() => "Synod / Hesitates against friend",
            (Side::Synod, _) => "Synod",
            _ if last_deed(other, Deed::Killed).is_some() => "League / Confirmed fallen",
            _ if other.status == OfficerStatus::Dead => "League / Fate unconfirmed",
            (_, Bond::Trusted | Bond::Sworn) => "League / Better aim together",
            (_, Bond::Rival) => "League / Bolder together",
            _ => "League / Tension in the ranks",
        };
        c.label(vec2(NOTES + 90., y - 21.), 14., QUIET, note);
    }
}

fn history(c: &mut Chart, d: &Desk, o: &Officer) {
    c.label(
        vec2(NOTES, 24.),
        14.,
        LEAGUE,
        "RECENT SERVICE   /   NEWEST FIRST",
    );
    let mut y = -11.;
    for memory in o.history.iter().rev() {
        let lines = wrap(&d.game.tell(memory), 35);
        if y - (lines.len() as f32 - 1.) * 20. < -306. {
            break;
        }
        c.label(vec2(NOTES, y), 14., LEAGUE, format!("T{:02}", memory.turn));
        for line in lines {
            c.label(vec2(NOTES + 47., y), 15., WHITE, line);
            y -= 20.;
        }
        y -= 11.;
    }
}
