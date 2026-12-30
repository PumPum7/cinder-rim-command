use super::*;
use markers::Marker;

#[derive(Component)]
pub(super) enum Field {
    Clock,
    Brief,
    Pause,
    Speed,
    Owner(usize),
    Officer(SquadId, usize),
    Strength(SquadId),
    Readout(SquadId),
    Tag(SquadId, usize),
    Target,
    Point(usize),
    Prompt,
    CameraMode,
    Traffic,
}

pub(super) fn label(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextColor(color),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
    )
}

fn row() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(8),
        ..default()
    }
}

pub(super) fn panel() -> Node {
    Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        padding: UiRect::axes(px(10), px(7)),
        border_radius: BorderRadius::all(px(5)),
        ..default()
    }
}

pub(super) fn control(hit: Hit) -> impl Bundle {
    (
        hit,
        RelativeCursorPosition::default(),
        BackgroundColor(SLATE),
        BorderColor::all(RULE),
        Node {
            position_type: PositionType::Relative,
            align_items: AlignItems::Center,
            border: UiRect::bottom(px(2)),
            padding: UiRect::axes(px(11), px(5)),
            ..panel()
        },
    )
}

fn dock(node: Node) -> impl Bundle {
    (
        node,
        Hit::Panel,
        RelativeCursorPosition::default(),
        BackgroundColor(NAVY),
    )
}

fn roster(
    p: &mut ChildSpawnerCommands,
    battle: &sim::Battle,
    assets: &AssetServer,
    icons: &icons::Icons,
) {
    let league = battle
        .squads()
        .iter()
        .filter(|s| s.setup.side == Side::League);
    let count = league.clone().count();
    // At 800 logical pixels, twelve 44 px cards, gaps and one expanded
    // order line leave room for the console even at 1280x720 (UiScale 0.9).
    let dense = count > 8;
    let (width, height, gap) = match count {
        0..=6 => (260, 64., 4),
        7..=8 => (278, 58., 3),
        _ => (312, 44., 2),
    };
    p.spawn(Node {
        top: px(84),
        left: px(18),
        width: px(width),
        row_gap: px(gap),
        padding: UiRect::ZERO,
        ..panel()
    })
    .with_children(|p| {
        for (i, s) in league.enumerate() {
            let id = s.setup.id;
            p.spawn((
                Hit::Select(id),
                RelativeCursorPosition::default(),
                BackgroundColor(NAVY),
                BorderColor::all(RULE),
                Node {
                    position_type: PositionType::Relative,
                    flex_direction: FlexDirection::Row,
                    column_gap: px(5),
                    border: UiRect::left(px(4)),
                    padding: UiRect::right(px(5)),
                    ..panel()
                },
            ))
            .with_children(|p| {
                portraits::spawn(p, assets, s, height);
                p.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.,
                    flex_basis: px(0),
                    min_width: px(0),
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|p| {
                    if !dense {
                        p.spawn((label("", 15., INK), Field::Officer(id, i + 1)));
                    }
                    p.spawn(Node {
                        column_gap: px(4),
                        ..row()
                    })
                    .with_children(|p| {
                        if dense {
                            // Budget the line for the widest strength (all alive).
                            let n = s.setup.stats.soldiers;
                            let strength = format!("{} {n}/{n}", formation_name(battle, s));
                            let limit = 27usize.saturating_sub(strength.chars().count());
                            let mut name = format!("L{} {}", i + 1, short_name(s));
                            if name.chars().count() > limit {
                                name = format!(
                                    "{}...",
                                    name.chars()
                                        .take(limit.saturating_sub(3))
                                        .collect::<String>()
                                );
                            }
                            p.spawn((
                                Node {
                                    flex_grow: 1.,
                                    ..default()
                                },
                                label(name, 14., INK),
                            ));
                        }
                        p.spawn(icons::icon(&icons[&s.setup.kind], CYAN));
                        p.spawn((label("", 14., MUTED), Field::Strength(id)));
                    });
                    p.spawn((label("", 14., INK), Field::Readout(id)));
                    p.spawn((
                        Node {
                            height: px(3),
                            ..default()
                        },
                        BackgroundColor(RULE),
                    ))
                    .with_children(|p| {
                        p.spawn((
                            Node {
                                height: percent(100),
                                ..default()
                            },
                            BackgroundColor(CYAN),
                            Morale(id),
                        ));
                    });
                });
            });
        }
    });
}

#[derive(Component)]
pub(super) struct Morale(SquadId);

pub(super) fn spawn(
    mut commands: Commands,
    session: Res<BattleSession>,
    scale: Res<UiScale>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(Hud {
        original_scale: scale.0,
        ..default()
    });
    let battle = &session.battle;
    let icons = icons::draw(&mut images);
    let root = Node {
        width: percent(100),
        height: percent(100),
        position_type: PositionType::Absolute,
        ..default()
    };
    commands
        .spawn((DespawnOnExit(Screen::Battle), root))
        .with_children(|p| {
            for i in 0..battle.objectives().len() {
                markers::spawn(p, Marker::Objective(i), Field::Point(i), INK, None);
            }
            for side in [Side::League, Side::Synod] {
                for (i, s) in battle
                    .squads()
                    .iter()
                    .filter(|s| s.setup.side == side)
                    .enumerate()
                {
                    let id = s.setup.id;
                    markers::spawn(
                        p,
                        Marker::Squad(id),
                        Field::Tag(id, i + 1),
                        tint(side),
                        Some(&icons[&s.setup.kind]),
                    );
                }
            }
            markers::spawn(p, Marker::Target, Field::Target, CYAN, None);
            header(p, battle);
            roster(p, battle, &assets, &icons);
            console(p);
            coach::spawn(p);
            strike::spawn(p);
            traffic::spawn(p, battle.squads().len());
        });
}

fn header(p: &mut ChildSpawnerCommands, battle: &sim::Battle) {
    p.spawn(dock(Node {
        left: px(18),
        top: px(18),
        ..panel()
    }))
    .with_children(|p| {
        p.spawn(Node {
            column_gap: px(20),
            ..row()
        })
        .with_children(|p| {
            let title = if battle.name().chars().count() > 21 {
                format!("{}...", battle.name().chars().take(18).collect::<String>())
            } else {
                battle.name().to_owned()
            };
            p.spawn(label(title, 19., INK));
            for i in 0..battle.objectives().len() {
                p.spawn((label("", 15., INK), Field::Owner(i)));
            }
        });
        p.spawn((label("", 14., MUTED), Field::Brief));
    });
    let timer = Node {
        top: px(18),
        right: px(18),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: px(12),
        ..panel()
    };
    p.spawn(dock(timer)).with_children(|p| {
        p.spawn((label("", 22., INK), Field::Clock));
        p.spawn((
            control(Hit::Pause),
            children![(label("", 16., CYAN), Field::Pause)],
        ));
        p.spawn((
            control(Hit::Speed),
            children![(label("", 16., INK), Field::Speed)],
        ));
    });
}

#[derive(Component)]
pub(super) struct SelectedOnly;

fn console(p: &mut ChildSpawnerCommands) {
    p.spawn(dock(Node {
        max_width: px(718),
        bottom: px(18),
        left: px(18),
        ..panel()
    }))
    .with_children(|p| {
        p.spawn(row()).with_children(|p| {
            p.spawn((
                control(Hit::Guide),
                children![(
                    label("F1  Field guide", 16., CYAN),
                    TextLayout::default().with_no_wrap()
                )],
            ));
            p.spawn((label("", 16., INK), Field::Prompt));
        });
        p.spawn((row(), SelectedOnly)).with_children(|p| {
            for (intent, _, key) in orders::INTENTS {
                let text = label(format!("{key}  {}", intent.name()), 16., CYAN);
                p.spawn((control(Hit::Arm(intent)), children![text]));
            }
        });
        p.spawn((label("", 14., MUTED), Field::CameraMode));
    });
}

fn owner(side: Option<Side>) -> &'static str {
    match side {
        None => "Open",
        Some(Side::League) => "League",
        Some(Side::Synod) => "Synod",
    }
}

fn short_name(squad: &Squad) -> &str {
    let name = squad.setup.officer.name.trim();
    match name.split_whitespace().next_back() {
        // Neutral field exercises use callsigns such as "Anchors 5".
        Some(last) if last.bytes().all(|b| b.is_ascii_digit()) => name,
        Some(last) => last,
        None => "Officer",
    }
}

fn prompt(hud: &Hud, session: &BattleSession) -> String {
    if let Some(intent) = hud.armed {
        return format!("{}: click inside the field   Esc Cancel", intent.name());
    }
    let Some(s) = selected(session) else {
        return if session.battle.highwater() {
            "Select: 1-9, 0, -, = or card   Home Overview"
        } else {
            "Select: number, card or marker   Home Overview"
        }
        .into();
    };
    let intent = Intent::unpack(s.order).0;
    let action = match s.decision {
        _ if hud.issued_at.get(&s.setup.id) == Some(&session.battle.tick()) => "Order sent".into(),
        None => "Awaiting response".into(),
        Some(_) if s.routed => "Routed".into(),
        Some(d) if d.stance == sim::Stance::Retreat && intent != Intent::FallBack => {
            format!("Own judgement: {}", traffic::decision(d))
        }
        Some(d) => traffic::decision(d),
    };
    format!("{}: {action}", short_name(s))
}

pub(super) fn update(
    session: Res<BattleSession>,
    hud: Res<Hud>,
    rig: Single<&crate::battle_view::Rig>,
    mut labels: Query<(&Field, &mut Text, &mut TextColor)>,
    mut details: Query<&mut Node, (With<SelectedOnly>, Without<Morale>)>,
    mut bars: Query<(&Morale, &mut Node)>,
) {
    let battle = &session.battle;
    for (Morale(id), mut node) in &mut bars {
        if let Some(s) = battle.squad(*id) {
            let width = percent(
                if s.alive() == 0 || s.exit.is_some() || battle.in_reserve(*id) {
                    0.
                } else {
                    100. * s.morale
                },
            );
            if node.width != width {
                node.width = width;
            }
        }
    }
    let detail_mode = if selected(&session).is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut details {
        if node.display != detail_mode {
            node.display = detail_mode;
        }
    }
    for (field, mut text, mut color) in &mut labels {
        let prefix = |id| {
            if session.selected == Some(id) {
                "> "
            } else {
                ""
            }
        };
        let value = match *field {
            Field::Officer(id, i) => {
                let Some(s) = battle.squad(id) else {
                    continue;
                };
                color.set_if_neq(TextColor(if battle.in_reserve(id) { MUTED } else { INK }));
                format!("{}L{i} {}", prefix(id).trim_end(), short_name(s))
            }
            Field::Strength(id) => {
                let Some(s) = battle.squad(id) else { continue };
                format!(
                    "{} {}/{}",
                    formation_name(battle, s),
                    s.alive(),
                    s.setup.stats.soldiers
                )
            }
            Field::Readout(id) => {
                let Some(s) = battle.squad(id) else {
                    continue;
                };
                if let Some(tick) = battle.arrival_tick(id) {
                    let eta = tick
                        .saturating_sub(battle.tick())
                        .div_ceil(sim::TICKS_PER_SECOND);
                    format!("Reserve ETA {eta}s{}", near(battle, s.setup.pos))
                } else if let Some(exit) = s.exit {
                    match exit {
                        sim::Exit::Surrendered => "Surrendered",
                        sim::Exit::Recovered => "Recovered",
                    }
                    .into()
                } else if s.alive() == 0 {
                    "Formation lost".into()
                } else {
                    let stance = if s.routed {
                        "Routed".into()
                    } else if let Some(status) = hud.log.status(s, battle) {
                        status.to_owned()
                    } else {
                        s.decision
                            .map_or("Ready".into(), |d| format!("{:?}", d.stance))
                    };
                    let mut line = format!("{stance}  Morale {:.0}%", s.morale * 100.);
                    if session.selected == Some(id) {
                        let status = if s.suppression >= sim::rules::Rules::standard().pinned {
                            "Pinned"
                        } else {
                            "Supp."
                        };
                        line.push_str(&format!(
                            "\n{}  {status} {:.0}%",
                            Intent::unpack(s.order).0.name(),
                            s.suppression * 100.
                        ));
                    }
                    line
                }
            }
            Field::Tag(id, i) => {
                let side = if battle
                    .squad(id)
                    .is_some_and(|s| s.setup.side == Side::League)
                {
                    "L"
                } else {
                    "S"
                };
                format!("{}{side}{i}", prefix(id))
            }
            Field::Target => selected(&session).map_or(String::new(), |s| {
                Intent::unpack(s.order).0.name().to_owned()
            }),
            Field::Brief if battle.outcome().is_some() => "Battle concluded".into(),
            Field::Brief => {
                let mut brief = match battle.countdown() {
                    None if battle.highwater() => {
                        let (count, seconds) = battle.hold_requirement();
                        let total: usize = (0..battle.objectives().len())
                            .map(|i| battle.objective_weight(i))
                            .sum();
                        format!("Hold {count}/{total} pts for {seconds:.0}s")
                    }
                    Some((side, seconds)) if battle.highwater() => {
                        format!("{} wins in {:.0}s", owner(Some(side)), seconds.ceil())
                    }
                    Some((side, seconds)) => format!(
                        "{} wins in {:.0}s if it retains control",
                        faction(side),
                        seconds.ceil()
                    ),
                    None => {
                        let (count, seconds) = battle.hold_requirement();
                        format!(
                            "Infantry: hold {count}/{} for {seconds:.0}s or break the enemy.",
                            battle.objectives().len()
                        )
                    }
                };
                if battle.highwater() {
                    let elapsed = battle.tick() / sim::TICKS_PER_SECOND;
                    let stage = match battle.stage() {
                        1 => format!(
                            "1 Landing / Centre x2 in {}s",
                            40u32.saturating_sub(elapsed)
                        ),
                        2 => format!("2 Breach / Flanks x2 in {}s", 85u32.saturating_sub(elapsed)),
                        _ => "3 High tide / Flanks x2".into(),
                    };
                    brief = format!(
                        "{stage} / L {}:{} S / {brief}",
                        battle.held(Side::League),
                        battle.held(Side::Synod)
                    );
                }
                if let Some(status) = operations(battle) {
                    brief.push_str(" / ");
                    brief.push_str(&status);
                }
                brief
            }
            Field::Owner(i) | Field::Point(i) => {
                let mut side = battle.objectives()[i].owner;
                let mut extra = String::new();
                if matches!(field, Field::Owner(_))
                    && let Some((taking, fraction)) = battle.capture(i)
                {
                    side = Some(taking);
                    extra = if battle.highwater() {
                        format!(" {:.0}%", fraction * 100.)
                    } else {
                        format!(" taking {:.0}%", fraction * 100.)
                    };
                }
                let ink = side.map_or(INK, tint);
                if color.0 != ink {
                    color.0 = ink;
                }
                let value = if battle.objective_weight(i) > 1 {
                    " x2"
                } else {
                    ""
                };
                format!("{:02}{value} {}{extra}", i + 1, owner(side))
            }
            Field::Clock => clock(
                session
                    .time_limit_seconds
                    .saturating_sub(battle.tick() / sim::TICKS_PER_SECOND),
            ),
            Field::Pause => if session.paused {
                "Space Resume"
            } else {
                "Space Pause"
            }
            .into(),
            Field::Speed => format!("X {}x", session.speed),
            Field::Prompt => prompt(&hud, &session),
            Field::CameraMode if rig.approaching() => {
                "Insertion camera   Click, move camera or press F2 to skip".into()
            }
            Field::CameraMode if rig.cinematic() => {
                "F2 Cinema: on   Click or move camera to return to manual".into()
            }
            Field::CameraMode => {
                "F2 Cinema: off   WASD Pan   QE Orbit   Wheel Zoom   C Focus   V Follow".into()
            }
            Field::Traffic => format!(
                "OFFICER TRAFFIC   L {}",
                if hud.log.expanded {
                    "Collapse"
                } else {
                    "Expand"
                }
            ),
        };
        text.set_if_neq(Text::new(value));
    }
}

pub(super) fn highlight(
    session: Res<BattleSession>,
    hud: Res<Hud>,
    mut buttons: Query<(
        &Hit,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    for (hit, hover, mut bg, mut border) in &mut buttons {
        let suggested = hud.suggested == Some(*hit);
        match hit {
            Hit::Tag(_) => continue,
            Hit::Objective(_) => {
                let targeting = hud.armed.is_some() && hover.cursor_over;
                bg.set_if_neq(BackgroundColor(if suggested || targeting {
                    Color::srgb_u8(17, 79, 91)
                } else {
                    NAVY
                }));
                border.set_if_neq(BorderColor::all(if suggested { CYAN } else { INK }));
                continue;
            }
            _ => {}
        }
        let active = match hit {
            Hit::Arm(i) => hud.armed == Some(*i),
            Hit::Select(id) => session.selected == Some(*id),
            Hit::Pause => session.paused,
            Hit::Traffic => hud.log.expanded,
            _ => false,
        };
        let reserve = matches!(hit, Hit::Select(id) if session.battle.in_reserve(*id));
        let hovered =
            !reserve && hover.cursor_over && (hud.modal.is_none() || matches!(hit, Hit::Modal));
        let fill = if suggested {
            Color::srgb_u8(18, 92, 102)
        } else if active {
            Color::srgb_u8(17, 79, 91)
        } else if hovered {
            Color::srgb_u8(36, 71, 90)
        } else if matches!(hit, Hit::Select(_)) {
            NAVY
        } else {
            SLATE
        };
        bg.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(if suggested {
            INK
        } else if active {
            CYAN
        } else if hovered {
            INK
        } else {
            RULE
        }));
    }
}
