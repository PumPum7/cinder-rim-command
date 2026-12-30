//! League civilian conditions and relief orders. The register excludes worlds outside our control.
use super::{Action, Desk, Page, chart::*};
use bevy::prelude::*;
use campaign::{Civil, RELIEF_COST, World};
use sim::Side::League;

const LEFT: f32 = -522.;
const DETAIL: f32 = -88.;
const ROWS: usize = 8;
const PANEL_DARK: Color = Color::srgb_u8(12, 31, 47);
const PANEL_ACTIVE: Color = Color::srgb_u8(24, 65, 81);

pub(super) fn draw(c: &mut Chart, d: &Desk, index: usize) {
    let game = &d.game;
    let worlds: Vec<_> = game
        .worlds()
        .iter()
        .filter(|w| w.owner == Some(League))
        .map(|w| (w, game.civil(w.id)))
        .collect();
    let displaced: u64 = worlds
        .iter()
        .map(|(_, civil)| u64::from(civil.displaced))
        .sum();
    let losses: u64 = worlds
        .iter()
        .map(|(_, civil)| u64::from(civil.losses))
        .sum();
    let exhaustion = game.exhaustion(League);

    c.rect(rect(0., 0., 1120., 640.), NAVY);
    rule(c, -560., 560., 320., 3., LEAGUE);
    c.label(
        vec2(LEFT, 281.),
        15.,
        LEAGUE,
        format!("TIDAL LEAGUE / CIVIL AFFAIRS / TURN {:02}", game.turn()),
    );
    c.label(vec2(LEFT, 236.), 40., WHITE, "Homefront");
    header_stat(
        c,
        -88.,
        "WAR EXHAUSTION",
        format!("{exhaustion} / 100"),
        if exhaustion >= 50 { SYNOD } else { WHITE },
    );
    header_stat(c, 137., "PEOPLE DISPLACED", count(displaced), WHITE);
    header_stat(c, 360., "CIVILIAN LOSSES", count(losses), WHITE);
    c.label(vec2(DETAIL, 205.), 13., QUIET, "Worsens unrest from 50");
    c.label(
        vec2(137., 205.),
        13.,
        QUIET,
        "Totals for worlds currently under League control",
    );
    rule(c, LEFT, 522., 188., 2., BLUE);
    c.ink.line(vec2(-115., 171.), vec2(-115., -207.), 2., BLUE);

    let index = index.min(worlds.len().saturating_sub(1));
    roster(c, &worlds, index);
    if let Some(&(world, civil)) = worlds.get(index) {
        let supplied = game.supply_network(League)[world.id.0 as usize];
        world_detail(c, world, civil, supplied, game.population(world.id));
        relief(c, d, world, civil);
    } else {
        c.label(vec2(DETAIL, 138.), 27., WHITE, "No world to administer");
        c.label(
            vec2(DETAIL, 103.),
            16.,
            QUIET,
            "Relief can only be sent to a world under League control.",
        );
    }

    c.button(
        rect(-457., -287., 130., 34.),
        Action::Page(Page::Inspect),
        "Chart",
        false,
    );
    c.button(
        rect(-314., -287., 134., 34.),
        Action::Page(Page::Embassy(0)),
        "Embassy",
        false,
    );
}

fn roster(c: &mut Chart, worlds: &[(&World, Civil)], index: usize) {
    c.label(vec2(LEFT, 162.), 15., LEAGUE, "LEAGUE WORLD REGISTER");
    let warnings = worlds.iter().filter(|(_, civil)| civil.warned).count();
    c.label(
        vec2(-315., 162.),
        14.,
        if warnings > 0 { SYNOD } else { QUIET },
        if warnings > 0 {
            format!(
                "{warnings} uprising warning{}",
                if warnings == 1 { "" } else { "s" }
            )
        } else {
            format!("{} worlds", worlds.len())
        },
    );
    if worlds.is_empty() {
        c.label(
            vec2(LEFT, 120.),
            16.,
            QUIET,
            "No League worlds on the register.",
        );
        return;
    }
    let start = index / ROWS * ROWS;
    let end = (start + ROWS).min(worlds.len());
    for (row, &(world, civil)) in worlds[start..end].iter().enumerate() {
        let row_index = start + row;
        let active = row_index == index;
        let y = 128. - row as f32 * 37.;
        let r = rect(-332., y, 380., 33.);
        let hot = c.mouse.is_some_and(|p| r.contains(p));
        if hot {
            c.hover = Some(Action::Page(Page::Homefront(row_index)));
        }
        let (status, hue) = match (civil.warned, world.occupation.is_some(), civil.displaced) {
            (true, _, _) => ("Uprising warning".into(), SYNOD),
            (_, true, _) => ("Occupied".into(), SYNOD),
            (_, _, n) if n > 0 => (format!("{} displaced", count(n.into())), WHITE),
            _ if civil.pressure > 0 => (
                format!("Pressure {}", civil.pressure),
                severity(civil.pressure),
            ),
            _ if world.resisting() => ("Low allegiance".into(), SYNOD),
            _ => ("No unrest warning".into(), QUIET),
        };
        c.rect(
            r,
            if hot || active {
                PANEL_ACTIVE
            } else {
                PANEL_DARK
            },
        );
        if active {
            c.rect(rect(LEFT + 2., y, 4., 33.), LEAGUE);
        }
        c.label(vec2(LEFT + 14., y), 16., WHITE, &world.name);
        c.label(vec2(-305., y), 14., hue, status);
    }
    if start > 0 {
        c.button(
            rect(-474., -176., 96., 32.),
            Action::Page(Page::Homefront(start - ROWS)),
            "Previous",
            false,
        );
    }
    if end < worlds.len() {
        c.button(
            rect(-188., -176., 92., 32.),
            Action::Page(Page::Homefront(end)),
            "Next",
            false,
        );
    }
    c.center(
        vec2(-332., -176.),
        14.,
        QUIET,
        format!("{}-{end} of {}", start + 1, worlds.len()),
    );
    c.label(
        vec2(LEFT, -206.),
        14.,
        QUIET,
        "Select a world to inspect or send relief.",
    );
}

fn world_detail(c: &mut Chart, world: &World, civil: Civil, supplied: bool, population: u32) {
    c.label(
        vec2(DETAIL, 162.),
        15.,
        LEAGUE,
        format!(
            "LOCAL CONDITIONS   /   POPULATION {}",
            count(population.into())
        ),
    );
    c.label(vec2(DETAIL, 124.), 33., WHITE, &world.name);
    let (state, hue) = if let Some(occ) = world.occupation {
        (
            format!(
                "Occupied  /  capture in {} turn{}",
                occ.turns_left,
                if occ.turns_left == 1 { "" } else { "s" }
            ),
            SYNOD,
        )
    } else if world.unrest > 0 {
        (
            format!(
                "Output suspended / {} turn{}",
                world.unrest,
                if world.unrest == 1 { "" } else { "s" }
            ),
            SYNOD,
        )
    } else if supplied {
        ("Supply line open".into(), QUIET)
    } else {
        ("Cut off from League supply".into(), SYNOD)
    };
    c.label(
        vec2(DETAIL, 92.),
        16.,
        hue,
        format!("{:?}   /   {state}", world.kind),
    );
    c.ink
        .arc(vec2(368., 122.), 51., 0., std::f32::consts::TAU, 1., BLUE);
    c.ink.world(vec2(368., 122.), 37., world.id);
    c.button(
        rect(475., 122., 94., 32.),
        Action::World(world.id),
        "Locate",
        false,
    );

    for (x, title, stat) in [
        (DETAIL, "CIVILIAN LOSSES", count(civil.losses.into())),
        (118., "PEOPLE DISPLACED", count(civil.displaced.into())),
        (324., "CIVIL DAMAGE", format!("{} / 3", world.damage)),
    ] {
        c.rect(rect(x + 99., 30., 198., 62.), PANEL_DARK);
        c.label(vec2(x + 13., 46.), 13., QUIET, title);
        c.label(vec2(x + 13., 19.), 23., WHITE, stat);
    }

    meter(
        c,
        -29.,
        "Uprising pressure",
        civil.pressure,
        severity(civil.pressure),
    );
    c.label(vec2(DETAIL, -47.), 13., QUIET, "Warning at 100");
    meter(c, -79., "Local allegiance", world.allegiance, LEAGUE);

    let (heading, guidance, hue) = if civil.warned {
        (
            "UPRISING WARNING",
            "Act now: revolt halts output, razes forts and delays builds.",
            SYNOD,
        )
    } else if civil.pressure > 0 {
        (
            "LOCAL TENSION",
            "Open supply lines and garrisons help bring pressure down.",
            QUIET,
        )
    } else if civil.displaced > 0 {
        (
            "CIVILIAN RECOVERY",
            "Relief helps displaced residents return home.",
            QUIET,
        )
    } else {
        (
            "NO UPRISING WARNING",
            "Rebuilding, open supply and a garrison keep pressure low.",
            QUIET,
        )
    };
    c.label(vec2(DETAIL, -121.), 15., hue, heading);
    c.label(vec2(DETAIL, -146.), 16., WHITE, guidance);
}

fn relief(c: &mut Chart, d: &Desk, world: &World, civil: Civil) {
    rule(c, DETAIL, 522., -171., 2., BLUE);
    c.label(
        vec2(DETAIL, -192.),
        15.,
        LEAGUE,
        "RELIEF CONVOY   /   ONCE PER TURN",
    );
    let reserve = d.game.materiel(League);
    c.label(
        vec2(234., -192.),
        14.,
        if reserve < RELIEF_COST { SYNOD } else { WHITE },
        format!("MATERIEL {RELIEF_COST} COST / {reserve} HELD"),
    );
    let returned = civil.displaced.min(600);
    let pressure = civil.pressure.min(45);
    let allegiance = 100u32.saturating_sub(world.allegiance).min(12);
    let exhaustion = d.game.exhaustion(League).min(6);
    for (x, label, value, changes) in [
        (
            DETAIL,
            "PEOPLE RETURNING",
            returned.to_string(),
            returned > 0,
        ),
        (
            68.,
            "PRESSURE",
            relief_change(-(pressure as i32)),
            pressure > 0,
        ),
        (
            215.,
            "ALLEGIANCE",
            relief_change(allegiance as i32),
            allegiance > 0,
        ),
        (
            362.,
            "EXHAUSTION",
            relief_change(-(exhaustion as i32)),
            exhaustion > 0,
        ),
    ] {
        c.label(vec2(x, -218.), 13., QUIET, label);
        c.label(
            vec2(x, -242.),
            20.,
            if changes { WHITE } else { QUIET },
            value,
        );
    }
    let button = rect(420., -286., 204., 36.);
    if let Some(reason) = d.game.relief_blocked(world.id) {
        c.rect(button, PANEL_DARK);
        c.center(button.center(), 16., QUIET, "Relief unavailable");
        c.label(vec2(DETAIL, -286.), 15., QUIET, reason);
    } else {
        c.button(button, Action::Relieve(world.id), "Dispatch relief", true);
        c.label(vec2(DETAIL, -286.), 15., LEAGUE, "Ready to dispatch");
    }
}

fn relief_change(amount: i32) -> String {
    if amount == 0 {
        "0".into()
    } else {
        format!("{amount:+}")
    }
}

fn header_stat(c: &mut Chart, x: f32, title: &str, value: String, hue: Color) {
    c.label(vec2(x, 281.), 14., QUIET, title);
    c.label(vec2(x, 242.), 31., hue, value);
}

fn meter(c: &mut Chart, y: f32, title: &str, value: u32, hue: Color) {
    c.label(vec2(DETAIL, y), 16., WHITE, title);
    c.label(vec2(425., y), 17., hue, format!("{value} / 100"));
    rule(c, 108., 412., y, 12., BLUE);
    if value > 0 {
        rule(
            c,
            108.,
            108. + 304. * value.min(100) as f32 / 100.,
            y,
            12.,
            hue,
        );
    }
}

fn severity(value: u32) -> Color {
    if value >= 60 {
        SYNOD
    } else if value >= 40 {
        WHITE
    } else {
        LEAGUE
    }
}

pub(super) fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.bytes().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(char::from(digit));
    }
    grouped
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_center_size(vec2(x, y), vec2(width, height))
}

fn rule(c: &mut Chart, left: f32, right: f32, y: f32, thickness: f32, hue: Color) {
    c.ink.line(vec2(left, y), vec2(right, y), thickness, hue);
}
