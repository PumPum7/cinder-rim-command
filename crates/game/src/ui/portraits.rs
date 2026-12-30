use super::*;
use sim::OfficerFate;

#[derive(Component)]
pub(super) struct Poster {
    id: SquadId,
    normal: Handle<Image>,
    wounded: Handle<Image>,
    captured: Handle<Image>,
}

pub(super) fn spawn(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    squad: &Squad,
    height: f32,
) {
    let key = squad
        .setup
        .officer
        .name
        .to_ascii_lowercase()
        .replace(' ', "_");
    let frame = Node {
        width: px(height * 0.8),
        height: px(height),
        flex_shrink: 0.,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let load = |suffix: &str| {
        if !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return None;
        }
        let path = format!("portraits/{key}{suffix}.png");
        crate::ASSETS
            .join(&path)
            .is_file()
            .then(|| assets.load::<Image>(path))
    };
    let Some(normal) = load("") else {
        // A neutral tide gauge, not another officer's face or a unit insignia.
        p.spawn((frame, BackgroundColor(SLATE))).with_children(|p| {
            p.spawn((
                Node {
                    width: px(height * 0.52),
                    height: px(height * 0.52),
                    border_radius: BorderRadius::all(percent(50)),
                    border: UiRect::all(px(2)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(height * 0.05),
                    ..default()
                },
                BorderColor::all(RULE),
            ))
            .with_children(|p| {
                for width in [0.19, 0.34, 0.19] {
                    p.spawn((
                        Node {
                            width: px(height * width),
                            height: px(2),
                            ..default()
                        },
                        BackgroundColor(MUTED),
                    ));
                }
            });
        });
        return;
    };
    p.spawn((
        frame,
        ImageNode::new(normal.clone()),
        Poster {
            id: squad.setup.id,
            wounded: load("_wounded").unwrap_or_else(|| normal.clone()),
            captured: load("_captured").unwrap_or_else(|| normal.clone()),
            normal,
        },
    ));
}

pub(super) fn update(session: Res<BattleSession>, mut posters: Query<(&Poster, &mut ImageNode)>) {
    let battle = &session.battle;
    let result = battle.result();
    for (poster, mut image) in &mut posters {
        let fate = result.as_ref().and_then(|r| {
            r.squads
                .iter()
                .find(|s| s.id == poster.id)
                .map(|s| s.officer)
        });
        let handle = match fate {
            Some(OfficerFate::Captured) => &poster.captured,
            Some(OfficerFate::Wounded) => &poster.wounded,
            None if battle
                .squad(poster.id)
                .is_some_and(|s| s.exit == Some(sim::Exit::Surrendered)) =>
            {
                &poster.captured
            }
            None if battle.squad(poster.id).is_some_and(|s| {
                s.soldiers
                    .first()
                    .is_some_and(|o| o.health < s.setup.stats.health * 0.5)
            }) =>
            {
                &poster.wounded
            }
            _ => &poster.normal,
        };
        if image.image != *handle {
            image.image = handle.clone();
        }
    }
}
