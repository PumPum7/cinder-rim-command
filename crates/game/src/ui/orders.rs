use super::*;
use bevy::{ecs::system::SystemParam, window::PrimaryWindow};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Intent {
    Take,
    Hold,
    Harass,
    FallBack,
}

pub(super) const INTENTS: [(Intent, KeyCode, &str); 4] = [
    (Intent::Take, KeyCode::KeyT, "T"),
    (Intent::Hold, KeyCode::KeyH, "H"),
    (Intent::Harass, KeyCode::KeyJ, "J"),
    (Intent::FallBack, KeyCode::KeyF, "F"),
];

impl Intent {
    pub fn name(self) -> &'static str {
        match self {
            Self::Take => "Take",
            Self::Hold => "Hold",
            Self::Harass => "Harass",
            Self::FallBack => "Fall back",
        }
    }
    pub fn unpack(order: Order) -> (Self, Pos) {
        match order {
            Order::Take(p) => (Self::Take, p),
            Order::Hold(p) => (Self::Hold, p),
            Order::Harass(p) => (Self::Harass, p),
            Order::FallBack(p) => (Self::FallBack, p),
        }
    }
    fn at(self, p: Pos) -> Order {
        match self {
            Self::Take => Order::Take(p),
            Self::Hold => Order::Hold(p),
            Self::Harass => Order::Harass(p),
            Self::FallBack => Order::FallBack(p),
        }
    }
}

fn shortcut(keys: &ButtonInput<KeyCode>, battle: &sim::Battle) -> Option<Hit> {
    use KeyCode::*;
    for (key, hit) in [
        (Escape, Hit::Cancel),
        (Space, Hit::Pause),
        (KeyX, Hit::Speed),
        (KeyL, Hit::Traffic),
    ] {
        if keys.just_pressed(key) {
            return Some(hit);
        }
    }
    for (intent, key, _) in INTENTS {
        if keys.just_pressed(key) {
            return Some(Hit::Arm(intent));
        }
    }
    let roster_keys = [
        Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus,
        Equal,
    ];
    roster_keys
        .into_iter()
        .zip(
            battle
                .squads()
                .iter()
                .filter(|s| s.setup.side == Side::League),
        )
        .find_map(|(key, s)| keys.just_pressed(key).then_some(Hit::Select(s.setup.id)))
}

#[derive(SystemParam)]
pub(super) struct Controls<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    targets: Query<'w, 's, (&'static Hit, &'static RelativeCursorPosition, &'static Node)>,
}

impl Controls<'_, '_> {
    /// Panel controls beat their backgrounds, which in turn cover projected tags.
    fn pointer_hit(&self) -> Option<Hit> {
        self.targets
            .iter()
            .filter(|(_, r, node)| r.cursor_over && node.display != Display::None)
            .map(|(hit, _, _)| *hit)
            .max_by_key(|hit| match hit {
                Hit::Tag(_) | Hit::Objective(_) => 0,
                Hit::Panel => 1,
                _ => 2,
            })
    }

    pub fn guide_requested(&self) -> bool {
        self.keys.just_pressed(KeyCode::F1)
            || (self.mouse.just_pressed(MouseButton::Left)
                && matches!(self.pointer_hit(), Some(Hit::Guide)))
    }
}

fn destination(
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
    bounds: Pos,
) -> Option<Pos> {
    let ray = camera.viewport_to_world(transform, cursor).ok()?;
    let point = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Dir3::Y))?;
    (point.x.abs() <= bounds.x && point.z.abs() <= bounds.y).then_some(Pos::new(point.x, point.z))
}

pub(super) fn input(
    controls: Controls,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<(&Camera, &GlobalTransform, &mut crate::battle_view::Rig), With<Camera3d>>,
    mut session: ResMut<BattleSession>,
    mut hud: ResMut<Hud>,
    mut sounds: MessageWriter<crate::audio::UiSound>,
) {
    if hud.modal.is_some() || session.battle.outcome().is_some() {
        return;
    }
    if session.selected.is_some() && selected(&session).is_none() {
        session.selected = None;
        hud.armed = None;
    }
    let hit = if controls.mouse.just_pressed(MouseButton::Left) {
        match controls.pointer_hit() {
            Some(Hit::Tag(id)) if hud.armed.is_none() => Some(Hit::Select(id)),
            // A tag must not swallow a destination click.
            marker @ (None | Some(Hit::Tag(_) | Hit::Objective(_))) => {
                let Some(cursor) = window.cursor_position() else {
                    return;
                };
                let (camera, transform, _) = *camera;
                if let (Some(intent), Some(squad)) = (hud.armed, selected(&session)) {
                    let id = squad.setup.id;
                    let bounds = session.battle.terrain().half_size;
                    // Objective labels sit to the side of their circles. Aim at the
                    // beacon rather than the patch of ground behind the text.
                    let target = match marker {
                        Some(Hit::Objective(i)) => Some(session.battle.objectives()[i].pos),
                        _ => destination(camera, transform, cursor, bounds),
                    };
                    if let Some(point) = target
                        && session.battle.set_order(id, intent.at(point))
                    {
                        hud.coach.ordered(&session.battle, id);
                        hud.issued_at.insert(id, session.battle.tick());
                        hud.armed = None;
                    } else {
                        sounds.write(crate::audio::UiSound::Deny);
                    }
                    return;
                }
                crate::battle_view::pick_squad(camera, transform, cursor, &session).map(Hit::Select)
            }
            control => control,
        }
    } else {
        shortcut(&controls.keys, &session.battle)
    };
    match hit {
        Some(Hit::Pause) => session.paused = !session.paused,
        Some(Hit::Speed) => {
            session.speed = if session.speed >= 2. {
                0.5
            } else {
                session.speed * 2.
            }
        }
        Some(Hit::Traffic) => hud.log.toggle(),
        Some(Hit::HideTips) => hud.coach = coach::Coach::Off,
        Some(Hit::Overview) => camera.2.overview(&session.battle),
        Some(Hit::Select(id)) if commandable(&session.battle, id).is_some() => {
            session.selected = Some(id);
            hud.armed = None;
        }
        Some(Hit::Arm(intent)) if selected(&session).is_some() => hud.armed = Some(intent),
        Some(Hit::Arm(_) | Hit::Select(_)) => {
            sounds.write(crate::audio::UiSound::Deny);
        }
        Some(Hit::Cancel) if hud.armed.is_some() => hud.armed = None,
        Some(Hit::Cancel) => session.selected = None,
        _ => {}
    }
}

fn commandable(battle: &sim::Battle, id: SquadId) -> Option<&Squad> {
    battle.squad(id).filter(|s| {
        s.setup.side == Side::League && s.alive() > 0 && s.exit.is_none() && !battle.in_reserve(id)
    })
}

pub(super) fn selected(session: &BattleSession) -> Option<&Squad> {
    commandable(&session.battle, session.selected?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_shortcuts_keep_their_roster_numbers_before_landing() {
        let battle = sim::Battle::new(sim::data::highwater(), 1);
        for (index, key) in [KeyCode::Digit0, KeyCode::Minus, KeyCode::Equal]
            .into_iter()
            .enumerate()
        {
            let mut keys = ButtonInput::default();
            keys.press(key);
            let Some(Hit::Select(id)) = shortcut(&keys, &battle) else {
                panic!("missing squad key {key:?}");
            };
            assert_eq!(dispatch::code(&battle, id), format!("L{}", index + 10));
            assert!(commandable(&battle, id).is_none());
        }
    }
}
