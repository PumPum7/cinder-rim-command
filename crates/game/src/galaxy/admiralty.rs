//! League orbital orders and the live maintenance board.
use super::{Action, Desk, Page, chart::*, dispatch::wrap};
use bevy::prelude::*;
use campaign::{Campaign, Fleet, OrbitReport, Phase, ShipClass, ShipRepair, Site, Stance};
use sim::Side::League;

const LEFT: f32 = -526.;
const RIGHT: f32 = 526.;
const DIVIDER: f32 = 160.;
const DOCTRINE: f32 = 182.;
const SLATE: Color = Color::srgb_u8(14, 33, 49);
const TRACK: Color = Color::srgb_u8(35, 57, 74);
const SHIP_CLASSES: [ShipClass; 5] = [
    ShipClass::Flagship,
    ShipClass::Frigate,
    ShipClass::Escort,
    ShipClass::Fighters,
    ShipClass::Bombers,
];

pub(super) fn draw(c: &mut Chart, d: &Desk) {
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1120., 670.)), NAVY);
    rule(c, -560., 560., 335., 3., LEAGUE);
    mark(c, vec2(LEFT + 26., 272.));
    c.label(
        vec2(LEFT + 72., 294.),
        14.,
        LEAGUE,
        format!("LEAGUE ORBITAL COMMAND  /  TURN {:02}", d.game.turn()),
    );
    c.label(vec2(LEFT + 72., 262.), 34., WHITE, "Admiralty");
    c.button(
        Rect::from_center_size(vec2(437., 271.), vec2(178., 40.)),
        Action::Page(Page::Inspect),
        "Back to Chart",
        false,
    );
    rule(c, LEFT, RIGHT, 226., 1., TRACK);
    c.ink
        .line(vec2(DIVIDER, 208.), vec2(DIVIDER, -196.), 1., TRACK);

    roster(c, &d.game);
    doctrine(c, &d.game);
    dispatch(c, &d.game);
}

fn roster(c: &mut Chart, game: &Campaign) {
    c.label(vec2(LEFT, 199.), 19., WHITE, "Ready room");
    let fleets = game.fleets().iter().filter(|fleet| fleet.side == League);
    let fleet_count = fleets.clone().count();
    c.label(
        vec2(-350., 199.),
        14.,
        LEAGUE,
        super::count(fleet_count, "fleet"),
    );
    band(c, LEFT, DIVIDER - 16., 179., 29., BLUE);
    c.label(vec2(LEFT + 14., 165.), 12., QUIET, "FORMATION / ORBIT");
    c.label(vec2(-328., 165.), 12., QUIET, "ADMIRAL / TRAIT");
    c.center(vec2(101., 165.), 12., QUIET, "HULL");
    ship_headings(c);

    for (index, fleet) in fleets.enumerate() {
        let y = 130. - index as f32 * 39.;
        if index % 2 == 0 {
            band(c, LEFT, DIVIDER - 16., y + 20., 39., SLATE);
        }
        c.label(
            vec2(LEFT + 14., y + 7.),
            16.,
            WHITE,
            fit_name(&fleet.name, 17),
        );
        c.label(
            vec2(LEFT + 14., y - 10.),
            13.,
            QUIET,
            fit_name(world_name(game, fleet.at), 20),
        );
        fleet_readiness(c, game, fleet, y);
    }
    if fleet_count == 0 {
        c.center(
            vec2(-191., 102.),
            15.,
            QUIET,
            "No League fleets are currently commissioned.",
        );
    }
    if fleet_count <= 5 {
        sequence(c);
    }
    c.label(
        vec2(LEFT, -179.),
        14.,
        QUIET,
        "Ship columns show surviving / assigned units, with hull bars by class.",
    );
    c.label(
        vec2(LEFT, -197.),
        14.,
        QUIET,
        "Per turn: yards +25% and replace losses; supply range +10%.",
    );
}

fn sequence(c: &mut Chart) {
    c.label(vec2(LEFT, -69.), 13., LEAGUE, "TURN SEQUENCE");
    rule(c, LEFT + 6., DIVIDER - 20., -94., 1., TRACK);
    for (i, (title, help)) in [
        ("Fleet movement", "Plot courses on Chart."),
        ("Orbital contact", "Clash on contact."),
        ("Ground operations", "Orbit governs fire."),
    ]
    .into_iter()
    .enumerate()
    {
        let x = LEFT + i as f32 * 225.;
        c.ink.disk(vec2(x + 6., -94.), 4., LEAGUE, LEAGUE);
        c.label(vec2(x, -116.), 16., WHITE, title);
        c.label(vec2(x, -138.), 14., QUIET, help);
    }
}

fn ship_column(index: usize) -> f32 {
    -164. + index as f32 * 51.
}

fn ship_headings(c: &mut Chart) {
    for (index, class) in SHIP_CLASSES.into_iter().enumerate() {
        let name = match class {
            ShipClass::Flagship => "Flag.",
            ShipClass::Frigate => "Frig.",
            ShipClass::Escort => "Escort",
            ShipClass::Fighters => "Fight.",
            ShipClass::Bombers => "Bomb.",
        };
        c.center(vec2(ship_column(index), 165.), 11., QUIET, name);
    }
}

fn fleet_readiness(c: &mut Chart, game: &Campaign, fleet: &Fleet, y: f32) {
    if let Some(officer) = game.commander(fleet) {
        let t = officer.traits;
        let (trait_name, value) = [
            ("Aggression", t.aggression),
            ("Caution", t.caution),
            ("Cunning", t.cunning),
            ("Loyalty", t.loyalty),
        ]
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("an admiral has four traits");
        c.label(
            vec2(-328., y + 7.),
            15.,
            WHITE,
            fit_name(&short_name(&officer.name), 14),
        );
        c.label(
            vec2(-328., y - 10.),
            13.,
            QUIET,
            format!("{trait_name} {:.0}%", value * 100.),
        );
    } else {
        c.label(vec2(-328., y), 14., QUIET, "No admiral");
    }
    let ships = game.ships(fleet.id);
    for (index, class) in SHIP_CLASSES.into_iter().enumerate() {
        let mut assigned = 0;
        let mut surviving = 0;
        let mut hull = 0;
        let mut max = 0;
        for ship in ships.iter().filter(|ship| ship.class == class) {
            assigned += 1;
            surviving += usize::from(ship.hull > 0);
            hull += u32::from(ship.hull);
            max += u32::from(ship.max);
        }
        let x = ship_column(index);
        let color = if hull == max { QUIET } else { SYNOD };
        c.center(
            vec2(x, y + 5.),
            14.,
            color,
            format!("{surviving}/{assigned}"),
        );
        let fraction = hull as f32 / max.max(1) as f32;
        rule(c, x - 15., x + 15., y - 9., 3., TRACK);
        if fraction > 0. {
            rule(
                c,
                x - 15.,
                x - 15. + 30. * fraction,
                y - 9.,
                3.,
                if hull == max { LEAGUE } else { SYNOD },
            );
        }
    }
    let percent = game.readiness(fleet.id);
    let color = if percent < 100 { SYNOD } else { LEAGUE };
    c.center(vec2(101., y + 7.), 15., color, format!("{percent}%"));
    let repair = match game.ship_repair(fleet.id) {
        ShipRepair::Yard => "Yard +25%",
        ShipRepair::Field => "Field +10%",
        ShipRepair::None => "No repair",
    };
    c.center(vec2(101., y - 10.), 12., QUIET, repair);
}

fn short_name(name: &str) -> String {
    if let Some((first, rest)) = name.split_once(' ')
        && let Some(initial) = first.chars().next()
    {
        format!("{initial}. {rest}")
    } else {
        name.to_owned()
    }
}

fn fit_name(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_owned();
    }
    let mut fitted: String = name.chars().take(max_chars - 2).collect();
    fitted.push_str("..");
    fitted
}

fn doctrine(c: &mut Chart, game: &Campaign) {
    let can_order = game.player() == Some(League) && game.phase() == Phase::Orders;
    c.label(vec2(DOCTRINE, 199.), 19., WHITE, "Fleet doctrine");
    c.center(
        vec2(RIGHT - 68., 199.),
        13.,
        QUIET,
        if can_order {
            "All fleets"
        } else {
            "Orders locked"
        },
    );
    for (index, stance) in Stance::ALL.into_iter().enumerate() {
        let top = 179. - index as f32 * 66.;
        stance_card(c, stance, top, game.stance() == stance, can_order);
    }
    rule(c, DOCTRINE, RIGHT, -96., 1., TRACK);
    if let Some(habit) = game.stance_habit() {
        c.label(
            vec2(DOCTRINE, -117.),
            13.,
            SYNOD,
            format!("SYNOD EXPECTS {}", habit.label().to_uppercase()),
        );
        let counter = Stance::ALL
            .into_iter()
            .find(|stance| stance.beats() == Some(habit));
        let advice = counter.map_or_else(
            || "Vary orders to stay unpredictable.".to_owned(),
            |stance| format!("They may use {}. Vary orders.", stance.label()),
        );
        c.label(vec2(DOCTRINE, -137.), 14., QUIET, advice);
    } else {
        c.label(vec2(DOCTRINE, -117.), 13., LEAGUE, "DECEPTION");
        c.label(
            vec2(DOCTRINE, -137.),
            14.,
            QUIET,
            "The Synod learns repeated orders.",
        );
    }
    c.label(
        vec2(DOCTRINE, -166.),
        14.,
        QUIET,
        "Clashes resolve after fleet movement.",
    );
    c.label(
        vec2(DOCTRINE, -185.),
        14.,
        QUIET,
        "Defeat denies orbital fire support.",
    );
}

fn stance_card(c: &mut Chart, stance: Stance, top: f32, selected: bool, can_order: bool) {
    let body = Rect::from_corners(vec2(DOCTRINE, top - 60.), vec2(RIGHT, top));
    let hot = can_order && c.mouse.is_some_and(|p| body.contains(p));
    if hot {
        c.hover = Some(Action::Stance(stance));
    }
    c.rect(body, if hot || selected { BLUE } else { SLATE });
    if selected || hot {
        c.ink
            .line(vec2(DOCTRINE, top), vec2(DOCTRINE, top - 60.), 3., LEAGUE);
    }
    let title = if selected {
        format!("{} / ACTIVE", stance.label())
    } else {
        stance.label().to_owned()
    };
    c.label(
        vec2(DOCTRINE + 12., top - 16.),
        16.,
        if selected { LEAGUE } else { WHITE },
        title,
    );
    if let Some(target) = stance.beats() {
        c.center(
            vec2(RIGHT - 65., top - 16.),
            12.,
            LEAGUE,
            format!("Counters {}", target.label()),
        );
    }
    let summary = stance.summary();
    let summary = summary
        .split_once(" Beats ")
        .map_or(summary, |(tactics, _)| tactics);
    for (i, line) in wrap(summary, 39).into_iter().take(2).enumerate() {
        c.label(
            vec2(DOCTRINE + 12., top - 34. - i as f32 * 15.),
            13.,
            QUIET,
            line,
        );
    }
}

fn dispatch(c: &mut Chart, game: &Campaign) {
    band(c, LEFT, RIGHT, -213., 89., SLATE);
    rule(c, LEFT, RIGHT, -213., 1., TRACK);
    if let Some(report) = game.orbit_report() {
        report_summary(c, game, report);
    } else {
        c.label(
            vec2(LEFT + 16., -235.),
            12.,
            LEAGUE,
            "COMBAT RECORDS   /   LATEST ORBITAL ACTION",
        );
        c.label(
            vec2(LEFT + 16., -260.),
            18.,
            WHITE,
            "No orbital engagement on record",
        );
        c.label(
            vec2(LEFT + 16., -282.),
            14.,
            QUIET,
            "Records appear when opposing fleets meet after movement.",
        );
    }
}

fn report_summary(c: &mut Chart, game: &Campaign, report: &OrbitReport) {
    let place = site_name(game, report.site);
    c.label(
        vec2(LEFT + 16., -231.),
        13.,
        LEAGUE,
        format!("TURN {:02}   /   {}", report.turn, place.to_uppercase()),
    );
    c.label(vec2(LEFT + 16., -251.), 18., WHITE, report.headline());
    for (i, line) in wrap(&report.effects(), 88).into_iter().take(2).enumerate() {
        c.label(vec2(LEFT + 16., -271. - i as f32 * 16.), 14., QUIET, line);
    }
    c.button(
        Rect::from_center_size(vec2(406., -249.), vec2(206., 40.)),
        Action::Replay,
        "Watch replay",
        true,
    );
    c.center(vec2(406., -285.), 13., QUIET, "AUTOMATIC RESOLUTION");
}

fn mark(c: &mut Chart, p: Vec2) {
    let tau = std::f32::consts::TAU;
    c.ink.arc(p, 26., 0.3, 0.5 * tau - 0.3, 1., TRACK);
    c.ink.arc(p, 26., 0.5 * tau + 0.3, tau - 0.3, 1., TRACK);
    let hull = [
        vec2(0., 19.),
        vec2(-11., -10.),
        vec2(0., -5.),
        vec2(11., -10.),
    ];
    c.ink
        .tri([hull[0], hull[1], hull[2]].map(|v| p + v), LEAGUE);
    c.ink.tri([hull[0], hull[2], hull[3]].map(|v| p + v), QUIET);
    for x in [-12., 0., 12.] {
        c.ink.line(p + vec2(x, -14.), p + vec2(x, -20.), 2., LEAGUE);
    }
}

fn rule(c: &mut Chart, left: f32, right: f32, y: f32, width: f32, color: Color) {
    c.ink.line(vec2(left, y), vec2(right, y), width, color);
}

fn band(c: &mut Chart, left: f32, right: f32, top: f32, height: f32, fill: Color) {
    c.rect(
        Rect::from_corners(vec2(left, top - height), vec2(right, top)),
        fill,
    );
}

fn world_name(game: &Campaign, world: campaign::WorldId) -> &str {
    game.world(world)
        .map_or("Unknown orbit", |world| world.name.as_str())
}

fn site_name(game: &Campaign, site: Site) -> String {
    match site {
        Site::World(at) => world_name(game, at).to_owned(),
        Site::Lane { from, to } => {
            format!("{} - {} lane", world_name(game, from), world_name(game, to))
        }
    }
}
