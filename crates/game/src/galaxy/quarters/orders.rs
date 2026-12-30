//! What needs the commander, most pressing first.
use super::*;
use campaign::{FleetOrder, Phase};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Level {
    Alarm,
    Due,
    Advice,
}

pub(super) struct Order {
    pub level: Level,
    pub title: String,
    pub detail: String,
    pub action: Action,
}

pub(super) fn collect(d: &Desk) -> Vec<Order> {
    let game = &d.game;
    let mut out = vec![];
    let mut add = |level, title: String, detail: String, action| {
        out.push(Order {
            level,
            title,
            detail,
            action,
        });
    };
    match game.phase() {
        Phase::Over(_) => {
            add(
                Level::Advice,
                "The war is over".into(),
                "Read the final account.".into(),
                Action::Page(Page::Final),
            );
            return out;
        }
        Phase::Battles => {
            let n = game.pending_battles().len();
            add(
                Level::Alarm,
                plural(n, "battle waiting", "battles waiting"),
                "The turn is held until each one is settled.".into(),
                Action::Page(Page::Brief),
            );
        }
        Phase::Orders => {}
    }

    let mut occupied: Vec<_> = game
        .worlds()
        .iter()
        .filter(|w| w.owner == Some(League))
        .filter_map(|w| Some((w, w.occupation.filter(|o| o.by != League)?)))
        .collect();
    occupied.sort_by_key(|(w, o)| (w.capital_of != Some(League), o.turns_left));
    for (w, o) in occupied {
        add(
            Level::Alarm,
            format!("{} occupied", w.name),
            format!(
                "It falls in {} unless relieved.",
                plural(o.turns_left as usize, "turn", "turns")
            ),
            Action::World(w.id),
        );
    }

    for w in game.worlds() {
        if w.owner == Some(League) && game.civil(w.id).warned {
            add(
                Level::Alarm,
                format!("{} near revolt", w.name),
                "Civil pressure is at 100. Send relief this turn.".into(),
                Action::Page(Page::Homefront(0)),
            );
        }
    }

    // The staff's estimate uses reported sightings, not enemy orders.
    if let Some(f) = game
        .front_intel(League)
        .forecast
        .iter()
        .find(|f| f.closing > 0)
    {
        add(
            Level::Alarm,
            format!("Contacts near {}", d.name(f.at)),
            format!(
                "{} seen closing. Check the signals.",
                plural(f.closing as usize, "fleet", "fleets")
            ),
            Action::Page(Page::Intelligence),
        );
    }

    let ordering = game.phase() == Phase::Orders;
    let questions = game.dilemmas().len();
    if ordering && questions > 0 {
        add(
            Level::Due,
            plural(questions, "decision open", "decisions open"),
            "Staff will settle any you leave.".into(),
            Action::Page(Page::Decisions(0)),
        );
    }
    let council = game.council();
    if council.pending {
        let closes = game.motion(council.index).map_or(0, |m| m.closes);
        add(
            Level::Due,
            "Council vote open".into(),
            format!("Voting closes after turn {closes:02}."),
            Action::Page(Page::Council(council.index)),
        );
    }
    if ordering && let Some(letter) = game.letter().filter(|l| l.options.is_some()) {
        let author = game
            .officer(letter.author)
            .map_or("An officer", |o| o.name.as_str());
        add(
            Level::Due,
            "Letter needs a reply".into(),
            format!("{author}, by end of turn {:02}.", letter.due),
            Action::Page(Page::Letters),
        );
    }

    for f in game.fleets().iter().filter(|f| f.side == League) {
        if f.hungry > 0 || !game.in_supply(League, f.at) {
            let detail = if f.hungry > 0 || f.supply == 0 {
                "On short rations. Bring it back into supply.".into()
            } else {
                format!(
                    "Out of supply. Stores last {}.",
                    plural(f.supply as usize, "turn", "turns")
                )
            };
            add(Level::Due, f.name.clone(), detail, Action::Fleet(f.id));
        }
    }

    let restless = game
        .worlds()
        .iter()
        .filter(|w| w.owner == Some(League) && w.resisting())
        .count();
    if restless > 0 {
        add(
            Level::Due,
            plural(restless, "world resisting", "worlds resisting"),
            "Support is below 40. Output suffers.".into(),
            Action::Page(Page::Homefront(0)),
        );
    }
    let net = net_income(game);
    if net < 0 {
        add(
            Level::Due,
            "Upkeep exceeds income".into(),
            format!("Reserves drop by {} each turn.", -net),
            Action::Page(Page::Survey),
        );
    }
    let exhaustion = game.exhaustion(League);
    if exhaustion >= WEARY {
        add(
            Level::Due,
            format!("War exhaustion at {exhaustion}"),
            "It feeds unrest. Relief or a treaty can help.".into(),
            Action::Page(Page::Embassy(0)),
        );
    }

    if ordering {
        let mut fleets = game.fleets().iter().filter(|f| f.side == League);
        if fleets.all(|f| !matches!(f.order, FleetOrder::Move(_))) {
            add(
                Level::Advice,
                "No fleet has a course".into(),
                "Set one on the chart before ending the turn.".into(),
                Action::Page(Page::Inspect),
            );
        }
        let funds = game.materiel(League);
        let yard = game
            .worlds()
            .iter()
            .find(|w| w.owner == Some(League) && w.yard_works() && w.building.is_empty());
        if funds >= 8
            && net >= 0
            && let Some(yard) = yard
        {
            add(
                Level::Advice,
                format!("{} yard idle", yard.name),
                format!("{funds} materiel is in reserve."),
                Action::World(yard.id),
            );
        }
    }
    out
}
