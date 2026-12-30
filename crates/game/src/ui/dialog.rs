use super::*;
use crate::{galaxy::InCampaign, session::RestartBattle};

pub(super) struct Modal {
    root: Entity,
    was_paused: bool,
    guide: bool,
}

#[derive(Component)]
pub(super) enum Choice {
    Continue,
    Menu,
    CloseGuide,
    Coach,
    Answer(u32, sim::Choice),
}

fn result(
    p: &mut ChildSpawnerCommands,
    session: &BattleSession,
    winner: Option<Side>,
    campaign: bool,
) {
    let (headline, color) = match winner {
        None => ("Stalemate", INK),
        Some(Side::League) => ("League victory", CYAN),
        Some(Side::Synod) => ("Synod victory", AMBER),
    };
    p.spawn(label(
        format!(
            "{}   {} elapsed",
            session.battle.name(),
            clock(session.battle.tick() / sim::TICKS_PER_SECOND)
        ),
        16.,
        MUTED,
    ));
    p.spawn(label(headline, 32., color));
    let Some(result) = session.battle.result() else {
        return;
    };
    {
        let reason = match result.end {
            sim::EndReason::Objectives => "The winning side held enough objectives.",
            sim::EndReason::Collapse => "No fighting squads remain on the losing side.",
            sim::EndReason::TimeLimit => "Time expired. Control of objectives decided the result.",
        };
        p.spawn(label(reason, 16., INK));
    }
    for side in [Side::League, Side::Synod] {
        let squads = result
            .squads
            .iter()
            .filter(|s| s.side == side && !result.unlanded.contains(&s.id));
        let started: u32 = squads.clone().map(|s| s.started).sum();
        let captured: u32 = squads.clone().map(|s| s.captured).sum();
        let alive: u32 = squads.map(|s| s.survivors).sum();
        let held = session.battle.held(side);
        p.spawn(label(
            format!(
                "{}   {} lost   {captured} captured   {alive} left   {held} points",
                faction(side),
                started - alive - captured
            ),
            15.,
            tint(side),
        ));
    }
    let waiting = result
        .unlanded
        .iter()
        .copied()
        .filter(|&id| {
            session
                .battle
                .squad(id)
                .is_some_and(|s| s.setup.side == Side::League)
        })
        .map(|id| dispatch::code(&session.battle, id))
        .collect::<Vec<_>>();
    if !waiting.is_empty() {
        p.spawn(label(
            format!("Did not land: {}", waiting.join(", ")),
            15.,
            MUTED,
        ));
    }
    if !result.destroyed.is_empty() {
        let structures = result
            .destroyed
            .iter()
            .filter(|&&i| session.battle.is_structure(i))
            .count();
        let walls = result.destroyed.len() - structures;
        p.spawn(label(
            format!("New ruins   /   Structures: {structures}   Low walls: {walls}"),
            15.,
            MUTED,
        ));
    }
    let action = if campaign {
        "Enter    Return to map"
    } else {
        "Enter    Restart battle"
    };
    p.spawn(Node {
        column_gap: px(12),
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            control(Hit::Modal),
            Choice::Continue,
            children![label(action, 18., INK)],
        ));
        if !campaign {
            row.spawn((
                control(Hit::Modal),
                Choice::Menu,
                children![label("Main menu", 18., INK)],
            ));
        }
    });
}

pub(super) fn show(
    mut commands: Commands,
    mut session: ResMut<BattleSession>,
    mut hud: ResMut<Hud>,
    campaign: Option<Res<InCampaign>>,
    assets: Res<AssetServer>,
    controls: orders::Controls,
    mut sounds: MessageWriter<crate::audio::UiSound>,
) {
    let outcome = session.battle.outcome();
    let request = session.battle.pending();
    let guide = outcome.is_none() && request.is_none();
    if hud.modal.is_some() || (guide && !session.briefing && !controls.guide_requested()) {
        return;
    }
    let width = if session.briefing {
        816
    } else if guide {
        1080
    } else if request.is_some() {
        760
    } else {
        620
    };
    let root = commands
        .spawn((
            DespawnOnExit(Screen::Battle),
            GlobalZIndex(20),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba_u8(3, 10, 19, 188)),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(width),
                    position_type: PositionType::Relative,
                    padding: UiRect::all(px(28)),
                    row_gap: px(if request.is_some() { 12 } else { 16 }),
                    border: UiRect::top(px(3)),
                    ..panel()
                },
                BorderColor::all(CYAN),
                BackgroundColor(if guide { NAVY.with_alpha(1.) } else { NAVY }),
            ))
            .with_children(|p| {
                if let Some(winner) = outcome {
                    result(p, &session, winner, campaign.is_some());
                } else if let Some(d) = request {
                    sounds.write(crate::audio::UiSound::Decision);
                    decision(p, &session.battle, d, &assets);
                } else if session.briefing {
                    coach::briefing(p, &session.battle);
                } else {
                    guide::spawn(p, &session.battle);
                }
            });
        })
        .id();
    hud.modal = Some(Modal {
        root,
        was_paused: session.paused && !session.briefing,
        guide,
    });
    session.paused = true;
}

#[allow(clippy::too_many_arguments)]
pub(super) fn respond(
    mut commands: Commands,
    mut session: ResMut<BattleSession>,
    mut hud: ResMut<Hud>,
    campaign: Option<Res<InCampaign>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    choices: Query<(&Choice, &RelativeCursorPosition)>,
    mut rig: Single<&mut crate::battle_view::Rig>,
    mut events: MessageWriter<SimEvent>,
    mut restart: MessageWriter<RestartBattle>,
    mut next: ResMut<NextState<Screen>>,
) {
    let Some(modal) = hud.modal.as_ref() else {
        return;
    };
    let clicked = choices
        .iter()
        .find(|(_, r)| r.cursor_over && mouse.just_pressed(MouseButton::Left));
    if session.battle.outcome().is_some() {
        if clicked.is_some() || keys.just_pressed(KeyCode::Enter) {
            if campaign.is_some() {
                next.set(Screen::Galaxy);
            } else if clicked.is_some_and(|(choice, _)| matches!(choice, Choice::Menu)) {
                next.set(Screen::Start);
            } else {
                restart.write(RestartBattle);
            }
        }
        return;
    }
    let mut pause = modal.was_paused;
    let root = modal.root;
    if modal.guide {
        if matches!(clicked, Some((Choice::Coach, _)))
            || (session.briefing && keys.just_pressed(KeyCode::Enter))
        {
            hud.coach = coach::Coach::Order;
            hud.log.expanded = false;
            rig.overview(&session.battle);
            pause = true;
        } else if !keys.just_pressed(KeyCode::Escape)
            && !matches!(clicked, Some((Choice::CloseGuide, _)))
        {
            return;
        }
        session.briefing = false;
    } else {
        let Some((Choice::Answer(id, answer), _)) = clicked else {
            return;
        };
        if !session.battle.answer(*id, *answer) {
            return;
        }
        for event in session.battle.drain_events() {
            events.write(SimEvent(event));
        }
    }
    session.paused = pause;
    commands.entity(root).despawn();
    hud.modal = None;
}

fn decision(
    p: &mut ChildSpawnerCommands,
    battle: &sim::Battle,
    d: &sim::PendingDecision,
    assets: &AssetServer,
) {
    let text = dispatch::Dispatch {
        battle,
        squad: d.squad,
        ally: d.ally,
        prize: d.prize,
        situation: d.situation,
    };
    p.spawn(label(
        format!(
            "TIME SUSPENDED    /    {}    {}    /    Click an option",
            dispatch::code(battle, d.squad),
            text.line("title")
        ),
        16.,
        CYAN,
    ));
    p.spawn(Node {
        column_gap: px(18),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        if let Some(squad) = battle.squad(d.squad) {
            portraits::spawn(row, assets, squad, 120.);
        }
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            flex_grow: 1.,
            flex_basis: px(0),
            min_width: px(0),
            ..default()
        })
        .with_children(|body| {
            if let Some(line) = dispatch::participants(battle, d) {
                body.spawn(label(line, 14., CYAN));
            }
            body.spawn(label(text.line("brief"), 19., INK));
            body.spawn(label(
                text.line(&format!("ask.{}", d.prefers.id())),
                16.,
                MUTED,
            ));
        });
    });
    for opt in &d.options {
        let letter = opt.choice.id();
        let mut action = text.line(&format!("option.{letter}"));
        if opt.choice == d.prefers {
            action.push_str("   /   Officer's preference");
        }
        p.spawn((control(Hit::Modal), Choice::Answer(d.id, opt.choice)))
            .with_children(|button| {
                button.spawn(label(action, 18., CYAN));
                button.spawn(label(text.line(&format!("cost.{letter}")), 16., INK));
                if !opt.costs.is_empty() {
                    let costs = opt
                        .costs
                        .iter()
                        .map(|cost| dispatch::cost(battle, d.situation, *cost))
                        .collect::<Vec<_>>()
                        .join("   /   ");
                    button.spawn(label(costs, 14., AMBER));
                }
            });
    }
}
