//! Optional practice briefing and live prompts. Only normal player input issues orders.
use super::*;

pub(super) fn briefing(p: &mut ChildSpawnerCommands, battle: &sim::Battle) {
    let (points, seconds) = battle.hold_requirement();
    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|row| {
        row.spawn(label(
            format!("{}   /   BEFORE DEPLOYMENT", battle.name().to_uppercase()),
            16.,
            CYAN,
        ));
        row.spawn(label("PAUSED", 16., MUTED));
    });
    p.spawn(label("Capture the numbered circles", 30., INK));
    p.spawn(label(
        "You command the Tidal League. Your officers already have orders. They move, find cover and fire on their own.",
        19., INK,
    ));
    p.spawn(Node {
        column_gap: px(32),
        ..default()
    })
    .with_children(|row| {
        row.spawn(label("L   Your squads", 17., CYAN));
        row.spawn(label("S   Enemy squads", 17., AMBER));
        row.spawn(label("Open   Nobody holds it", 17., MUTED));
    });

    p.spawn((
        Node {
            padding: UiRect::all(px(16)),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            ..default()
        },
        BackgroundColor(SLATE),
    )).with_children(|p| {
        p.spawn(label(
            format!("Aim for {points} circles. Only infantry on foot can capture them."),
            18., INK,
        ));
        if battle.highwater() {
            p.spawn(label("Time since landing", 15., MUTED));
            for (time, wave, goal) in [
                ("0:00", "6 squads", "Take 02 and either outer circle."),
                ("0:40", "+3 land", "02 doubles. Keep it and one other."),
                ("1:25", "+3 land", "01 and 03 double. Any two will do."),
            ] {
                p.spawn(Node {column_gap: px(20), ..default()}).with_children(|row| {
                    row.spawn((Node {width:px(72), ..default()}, label(time, 17., CYAN)));
                    row.spawn((Node {width:px(112), ..default()}, label(wave, 17., MUTED)));
                    row.spawn(label(goal, 17., INK));
                });
            }
        } else if battle.orbital_support().contains(&true) {
            p.spawn(label("Two more squads will land. Keep clear of strike warnings, even when your side is firing.", 17., MUTED));
        } else {
            p.spawn(label("02 is open. Send infantry there, then challenge the Synod for 03.", 17., MUTED));
        }
    });
    p.spawn(label(
        format!("Hold a majority of points for {seconds:.0} seconds to win. If time runs out, the side with more points wins."),
        18., INK,
    ));
    p.spawn(Node {
        column_gap: px(18),
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            control(Hit::Modal),
            dialog::Choice::Coach,
            children![label("Enter   Guide my first order", 19., CYAN)],
        ));
        row.spawn((
            control(Hit::Modal),
            dialog::Choice::CloseGuide,
            children![label("Esc   Start without guide", 19., INK)],
        ));
    });
    p.spawn(label(
        "Space pauses play. Open the Field guide with F1 at any time during combat.",
        15.,
        MUTED,
    ));
}

#[derive(Default, PartialEq)]
pub(super) enum Coach {
    #[default]
    Off,
    Order,
    Resume,
    Watch,
}

fn infantry(s: &Squad) -> bool {
    !s.setup.kind.is_vehicle() && !s.routed && s.carrier.is_none()
}

fn example(battle: &sim::Battle) -> Option<&Squad> {
    battle
        .squads()
        .iter()
        .filter(|s| {
            s.setup.side == Side::League
                && infantry(s)
                && !battle.in_reserve(s.setup.id)
                && s.alive() > 0
                && s.exit.is_none()
        })
        .min_by_key(|s| s.setup.kind != sim::UnitKind::Line)
}

impl Coach {
    pub(super) fn ordered(&mut self, battle: &sim::Battle, id: SquadId) {
        if *self == Self::Order
            && let Some(squad) = battle.squad(id).filter(|s| infantry(s))
            && let Order::Take(p) = squad.order
            && battle
                .objectives()
                .iter()
                .any(|o| o.pos.distance(p) <= o.radius)
        {
            *self = Self::Resume;
        }
    }
}

#[derive(Component)]
pub(super) struct Tips;

#[derive(Component)]
pub(super) enum Line {
    Title,
    Body,
}

pub(super) fn spawn(p: &mut ChildSpawnerCommands) {
    p.spawn((
        Tips,
        Hit::Panel,
        RelativeCursorPosition::default(),
        Node {
            display: Display::None,
            right: px(18),
            top: px(84),
            width: px(312),
            padding: UiRect::all(px(14)),
            row_gap: px(10),
            border: UiRect::top(px(3)),
            ..panel()
        },
        BorderColor::all(CYAN),
        BackgroundColor(NAVY),
    ))
    .with_children(|p| {
        p.spawn((label("", 19., CYAN), Line::Title));
        p.spawn((label("", 17., INK), Line::Body));
        p.spawn(Node {
            column_gap: px(12),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                control(Hit::Overview),
                children![label("Overview", 15., CYAN)],
            ));
            row.spawn((
                control(Hit::HideTips),
                children![label("Hide tips", 15., MUTED)],
            ));
        });
    });
}

fn lesson(session: &BattleSession, hud: &Hud) -> (Option<Hit>, &'static str, String) {
    let battle = &session.battle;
    if hud.coach == Coach::Resume {
        return (
            Some(Hit::Pause),
            "Order sent",
            "Press Space or click Resume. Watch your squad move. The other officers will keep fighting on their own.".into(),
        );
    }
    if hud.coach == Coach::Order {
        if let Some(squad) = selected(session).filter(|s| infantry(s)) {
            if hud.armed != Some(Intent::Take) {
                return (
                    Some(Hit::Arm(Intent::Take)),
                    "2 / 3   Choose Take",
                    "Click Take at the bottom left or press T. This tells the squad to advance. Next you'll pick the destination.".into(),
                );
            }
            let pos = squad.centre();
            if let Some((i, _)) = battle
                .objectives()
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.pos.distance(pos).total_cmp(&b.pos.distance(pos)))
            {
                return (
                    Some(Hit::Objective(i)),
                    "3 / 3   Pick a circle",
                    format!(
                        "Click the {:02} label on the field, or inside any circle. The dotted line shows the squad's current order. Esc cancels targeting.",
                        i + 1
                    ),
                );
            }
        }
        if let Some(s) = example(battle) {
            return (
                Some(Hit::Select(s.setup.id)),
                "1 / 3   Pick infantry",
                format!(
                    "Click the {} card on the left. That's your {} squad. Vehicles can cover an advance but can't capture a circle.",
                    dispatch::code(battle, s.setup.id),
                    formation_name(battle, s)
                ),
            );
        }
        return (
            None,
            "No free infantry",
            "Wait for infantry to rally, dismount or land. Space pauses or resumes play.".into(),
        );
    }
    let (title, body) = watch(battle);
    (None, title, body)
}

fn watch(battle: &sim::Battle) -> (&'static str, String) {
    if let Some((side, seconds)) = battle.countdown() {
        let (title, tip) = if side == Side::League {
            (
                "Defend your lead",
                "Keep enemy infantry out of your circles. A contested circle pauses your victory timer.",
            )
        } else {
            (
                "Break their lead",
                "Contest an enemy-held circle with infantry to pause their timer. Taking away their majority resets it.",
            )
        };
        return (
            title,
            format!("{}: {:.0}s to win. {tip}", faction(side), seconds.ceil()),
        );
    }
    if battle.highwater() {
        return match battle.stage() {
            1 => ("Watch the circles", "Infantry need 10 uncontested seconds inside a circle to capture it. Watch the percentages at the top left. Reserves unlock on landing.".into()),
            2 => ("Breach   /   Centre x2", "Take the double circle and one outer circle. Together they give you the 3 points needed to start the victory timer.".into()),
            _ => ("High tide   /   Sides x2", "Any two circles give you at least 3 points. Reinforce a weak flank or send infantry to the less defended circle.".into()),
        };
    }
    ("Watch the circles", "Check capture progress at the top left. Infantry need time without enemy infantry inside. Press Space to pause and give another order.".into())
}

pub(super) fn update(
    session: Res<BattleSession>,
    mut hud: ResMut<Hud>,
    mut panel: Single<&mut Node, With<Tips>>,
    mut lines: Query<(&Line, &mut Text)>,
) {
    if hud.coach == Coach::Off || hud.modal.is_some() || hud.log.expanded {
        if hud.suggested.is_some() {
            hud.suggested = None;
        }
        if panel.display != Display::None {
            panel.display = Display::None;
        }
        return;
    }
    if panel.display != Display::Flex {
        panel.display = Display::Flex;
    }
    if hud.coach == Coach::Resume && !session.paused {
        hud.coach = Coach::Watch;
    }
    let (suggested, title, body) = lesson(&session, &hud);
    if hud.suggested != suggested {
        hud.suggested = suggested;
    }
    for (line, mut text) in &mut lines {
        let value = match line {
            Line::Title => title,
            Line::Body => &body,
        };
        if text.0 != value {
            text.0 = value.into();
        }
    }
}
