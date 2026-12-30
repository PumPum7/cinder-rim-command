use super::*;

#[derive(Component)]
pub(super) struct Stem(Entity);

#[derive(Component)]
pub(super) enum Marker {
    Squad(SquadId),
    Target,
    Objective(usize),
}

pub(super) fn spawn(
    p: &mut ChildSpawnerCommands,
    marker: Marker,
    field: Field,
    color: Color,
    icon: Option<&Handle<Image>>,
) {
    let glow = match color {
        c if c == CYAN => Color::srgb_u8(46, 242, 208),
        c if c == AMBER => Color::srgb_u8(255, 106, 26),
        _ => INK,
    };
    let mut entity = p.spawn((
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            height: px(24),
            column_gap: px(4),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::bottom(px(2)),
            ..default()
        },
        BackgroundColor(NAVY),
        BorderColor::all(glow),
    ));
    entity.with_children(|p| {
        if let Some(handle) = icon {
            p.spawn(icons::icon(handle, color));
        }
        p.spawn((label("", 14., color), field));
    });
    if let Marker::Squad(id) = marker {
        let parent = entity.id();
        let stem = entity
            .commands()
            .spawn((
                ChildOf(parent),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(23),
                    width: px(1),
                    height: px(9),
                    ..default()
                },
                BackgroundColor(glow.with_alpha(0.7)),
            ))
            .id();
        entity.insert(Stem(stem));
        entity.insert((Hit::Tag(id), RelativeCursorPosition::default()));
    } else if let Marker::Objective(i) = marker {
        entity.insert((Hit::Objective(i), RelativeCursorPosition::default()));
    }
    entity.insert(marker);
}

pub(super) fn project(
    session: Res<BattleSession>,
    scale: Res<UiScale>,
    hud: Res<Hud>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    docks: Query<(&Hit, &ComputedNode, &UiGlobalTransform)>,
    mut markers: Query<(&Marker, &mut Node, Option<&Stem>)>,
    mut stems: Query<&mut Node, Without<Marker>>,
) {
    let (camera, transform) = *camera;
    let Some(size) = camera.logical_viewport_size() else {
        return;
    };
    let panels: Vec<Rect> = docks
        .iter()
        .filter(|(hit, _, _)| matches!(hit, Hit::Panel | Hit::Select(_)))
        .map(|(_, node, tf)| {
            let units = node.inverse_scale_factor();
            Rect::from_center_size(
                bevy::math::Affine2::from(tf).translation * units,
                node.size() * units,
            )
            .inflate(3.)
        })
        .collect();
    let mut placed: Vec<Rect> = Vec::new();
    // Reserve fixed labels first, then raise overlapping squad tags on their stems.
    let mut tags = markers.iter_mut().collect::<Vec<_>>();
    tags.sort_by_key(|(m, _, _)| matches!(m, Marker::Squad(_)));
    for (marker, mut node, stem) in tags {
        node.display = Display::None;
        if hud.modal.is_some() {
            continue;
        }
        let (p, h, width) = match *marker {
            Marker::Squad(id) => {
                let Some(s) = session.battle.squad(id).filter(|s| {
                    s.alive() > 0
                        && s.carrier.is_none()
                        && s.exit.is_none()
                        && !session.battle.in_reserve(id)
                }) else {
                    continue;
                };
                (
                    s.centre(),
                    if s.setup.kind == sim::UnitKind::Walker {
                        6.
                    } else {
                        3.
                    },
                    if session.selected == Some(id) {
                        68.
                    } else {
                        54.
                    },
                )
            }
            Marker::Target => {
                let Some(s) = selected(&session) else {
                    continue;
                };
                (Intent::unpack(s.order).1, 0., 96.)
            }
            Marker::Objective(i) => {
                let width = if session.battle.objective_weight(i) > 1 {
                    110.
                } else {
                    84.
                };
                (session.battle.objectives()[i].pos, 0., width)
            }
        };
        let Ok(at) = camera.world_to_viewport(transform, Vec3::new(p.x, h, p.y)) else {
            continue;
        };
        if !Rect::from_corners(Vec2::ZERO, size).contains(at) {
            continue;
        }
        let mut pt = at / scale.0;
        pt.y += match marker {
            Marker::Squad(_) => -34.,
            Marker::Target => 4.,
            Marker::Objective(_) => {
                // Leave the beacon and the formation directly over it unobstructed.
                pt.x += if pt.x + 115. < size.x / scale.0 {
                    58.
                } else {
                    -58.
                };
                -22.
            }
        };
        let bounds = |pt: Vec2| Rect::from_center_size(pt + Vec2::Y * 12., Vec2::new(width, 24.));
        let mut rect = bounds(pt);
        while placed.iter().any(|q| !q.intersect(rect).is_empty()) {
            pt.y += if matches!(marker, Marker::Target) {
                29.
            } else {
                -29.
            };
            rect = bounds(pt);
        }
        if rect.min.y < 0.
            || rect.max.y > size.y / scale.0
            || rect.min.x < 0.
            || rect.max.x > size.x / scale.0
            || panels.iter().any(|q| !q.intersect(rect).is_empty())
        {
            continue;
        }
        if let Some(Stem(id)) = stem
            && let Ok(mut line) = stems.get_mut(*id)
        {
            line.height = px(at.y / scale.0 - pt.y - 23.);
        }
        placed.push(rect.inflate(4.));
        node.display = Display::Flex;
        node.left = px(pt.x - width * 0.5);
        node.top = px(pt.y);
        node.width = px(width);
    }
}
