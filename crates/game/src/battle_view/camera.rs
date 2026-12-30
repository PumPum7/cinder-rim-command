use super::{
    BattleSession,
    approach::{Approach, Director},
    terrain::FieldKit,
    world,
};
use crate::{Screen, session::SimEvent};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    post_process::bloom::Bloom,
    prelude::*,
};

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub(super) centre: Vec3,
    pub(super) yaw: f32,
    pub(super) elevation: f32,
    pub(super) distance: f32,
}

impl Pose {
    pub(super) fn blend(self, next: Self, t: f32) -> Self {
        let turn = (next.yaw - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        Self {
            centre: self.centre.lerp(next.centre, t),
            yaw: self.yaw + turn * t,
            elevation: self.elevation + (next.elevation - self.elevation) * t,
            distance: self.distance + (next.distance - self.distance) * t,
        }
    }

    fn transform(self) -> Transform {
        let arm =
            Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.elevation) * Vec3::Z;
        Transform::from_translation(self.centre + arm * self.distance)
            .looking_at(self.centre, Vec3::Y)
    }
}

#[derive(Component)]
pub(crate) struct Rig {
    current: Pose,
    goal: Pose,
    follow: bool,
    selection: Option<sim::SquadId>,
    opening: Option<sim::SquadId>,
    approach: Option<Approach>,
    cinema: bool,
    director: Director,
}

impl Rig {
    pub(crate) fn overview(&mut self, battle: &sim::Battle) {
        self.approach = None;
        self.cinema = false;
        self.director.release();
        self.opening = None;
        self.follow = false;
        self.goal = overview(battle.terrain().half_size);
    }

    pub(crate) fn approaching(&self) -> bool {
        self.approach.is_some()
    }

    pub(crate) fn cinematic(&self) -> bool {
        self.cinema
    }
}

pub(super) fn on_field(battle: &sim::Battle, squad: &sim::Squad) -> bool {
    !battle.in_reserve(squad.setup.id)
        && squad.alive() > 0
        && squad.exit.is_none()
        && squad.carrier.is_none()
}

pub(super) fn overview(size: sim::Pos) -> Pose {
    Pose {
        centre: Vec3::NEG_Z * (size.y * 0.23),
        yaw: 3.22,
        elevation: 0.79,
        distance: size.y.max(size.x) * 1.9,
    }
}

fn deployment(squad: &sim::Squad, distance: f32) -> Pose {
    let yaw = 3.46;
    let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
    Pose {
        centre: world(squad.centre(), 0.55) + ahead * 7.,
        yaw,
        elevation: (0.235 + (distance - 23.) * 0.008).clamp(0.20, 0.82),
        distance,
    }
}

pub(super) fn spawn(
    mut commands: Commands,
    session: Res<BattleSession>,
    initial: Option<Res<crate::OpeningDistance>>,
    cinematic: Option<Res<crate::CinematicStart>>,
) {
    let distance = initial.map(|d| d.0);
    let battle = &session.battle;
    let size = battle.terrain().half_size;
    let selected = session
        .selected
        .and_then(|id| battle.squad(id))
        .filter(|s| on_field(battle, s));
    let opening = battle.squads().iter().find(|s| {
        selected.is_none()
            && s.setup.side == sim::Side::League
            && s.setup.kind == sim::UnitKind::Line
            && on_field(battle, s)
    });
    let approach =
        (selected.is_none() && distance.is_none() && (battle.highwater() || cinematic.is_some()))
            .then(|| Approach::new(battle, overview(size)));
    let goal = if let Some(squad) = selected {
        Pose {
            centre: world(squad.centre(), 0.8),
            yaw: 3.88,
            elevation: 0.32,
            distance: distance.unwrap_or(17.),
        }
    } else {
        opening.map_or_else(
            || overview(size),
            |s| deployment(s, distance.unwrap_or(52.)),
        )
    };
    let current = approach.as_ref().map_or(goal, Approach::pose);
    let opening = opening.filter(|_| approach.is_none()).map(|s| s.setup.id);
    let sky = Color::srgb_u8(74, 88, 120);
    commands.spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(sky),
            ..default()
        },
        Msaa::Off,
        DistanceFog {
            color: sky,
            falloff: FogFalloff::Linear {
                start: 80.,
                end: 530.,
            },
            ..default()
        },
        Bloom {
            intensity: 0.17,
            ..Bloom::NATURAL
        },
        AmbientLight {
            color: Color::srgb_u8(90, 112, 160),
            brightness: 500.,
            ..default()
        },
        Rig {
            current,
            goal: current,
            follow: selected.is_some(),
            selection: session.selected,
            opening,
            approach,
            cinema: cinematic.is_some(),
            director: Director::default(),
        },
        current.transform(),
        DespawnOnExit(Screen::Battle),
    ));
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Controls<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scroll: Res<'w, AccumulatedMouseScroll>,
}

impl Controls<'_> {
    fn axis(&self, a: KeyCode, b: KeyCode) -> f32 {
        self.keys.pressed(a) as i32 as f32 - self.keys.pressed(b) as i32 as f32
    }

    fn pan(&self) -> Vec3 {
        Vec3::new(
            self.axis(KeyCode::KeyD, KeyCode::KeyA),
            0.,
            self.axis(KeyCode::KeyS, KeyCode::KeyW),
        )
        .normalize_or_zero()
    }

    fn takes_over(&self) -> bool {
        self.pan() != Vec3::ZERO
            || self.mouse.pressed(MouseButton::Middle)
            || self
                .mouse
                .any_just_pressed([MouseButton::Left, MouseButton::Right])
            || self.scroll.delta.y != 0.
            || self.keys.any_pressed([KeyCode::KeyQ, KeyCode::KeyE])
            || self
                .keys
                .any_just_pressed([KeyCode::Home, KeyCode::KeyC, KeyCode::KeyV])
    }
}

pub(super) fn update(
    mut camera: Single<(&mut Rig, &mut Transform, &mut DistanceFog)>,
    field: Single<&FieldKit>,
    controls: Controls,
    time: Res<Time>,
    session: Res<BattleSession>,
    mut events: MessageReader<SimEvent>,
) {
    let (rig, transform, fog) = &mut *camera;
    let dt = time.delta_secs();
    rig.director.observe(&mut events, &session.battle);
    let toggle = controls.keys.just_pressed(KeyCode::F2);
    let manual = controls.takes_over() || rig.selection != session.selected;
    rig.selection = session.selected;
    let battle_ended = session.battle.outcome().is_some();
    let live_clock = !session.paused && session.battle.pending().is_none() && !battle_ended;
    let take_control = (rig.cinematic() || rig.approaching()) && (toggle || manual);
    if take_control || (rig.approaching() && battle_ended) {
        rig.approach = None;
        rig.cinema = false;
        rig.director.release();
        // Take control from the displayed pose, not the last cinematic target.
        rig.goal = rig.current;
        rig.follow = false;
        rig.opening = None;
    } else if toggle && !manual {
        rig.cinema = true;
        rig.opening = None;
        rig.follow = false;
    }
    let clock_dt = if live_clock { dt } else { 0. };
    let current = if let Some(approach) = &mut rig.approach {
        let ended = approach.advance(clock_dt);
        let pose = approach.pose();
        if ended {
            rig.approach = None;
        }
        rig.goal = pose;
        pose
    } else {
        let goal = if rig.cinematic() {
            let current = rig.current;
            rig.director.pose(&session, &field, current, clock_dt)
        } else {
            manual_goal(rig, &controls, &session, dt)
        };
        rig.goal = goal;
        let response: f32 = if rig.cinematic() { 2.7 } else { 9. };
        // Interpolate the elevated arm in pose space, not a Cartesian fly-through.
        rig.current.blend(goal, 1. - (-response * dt).exp())
    };
    rig.current = current;
    transform.set_if_neq(current.transform());
    // Preserve each world's haze at ground level, but keep the field readable from orbit.
    let (near, far) = field.fog_range;
    fog.falloff = FogFalloff::Linear {
        start: (current.distance * 0.91).max(near),
        end: (current.distance * 1.6 + 190.).max(far),
    };
}

fn manual_goal(rig: &mut Rig, controls: &Controls, session: &BattleSession, dt: f32) -> Pose {
    let Controls {
        keys,
        mouse,
        motion,
        scroll,
    } = controls;
    let mut goal = rig.goal;
    let pan = controls.pan();
    let battle = &session.battle;
    let size = battle.terrain().half_size;
    if pan != Vec3::ZERO
        || mouse.pressed(MouseButton::Middle)
        || scroll.delta.y != 0.
        || keys.any_pressed([KeyCode::KeyQ, KeyCode::KeyE, KeyCode::Home])
        || session.selected.is_some()
    {
        rig.opening = None;
    }
    if let Some(squad) = rig.opening.and_then(|id| battle.squad(id)) {
        if !on_field(battle, squad) || squad.routed {
            rig.opening = None;
            goal = overview(size);
        } else {
            goal = deployment(squad, goal.distance);
        }
    }
    if keys.just_pressed(KeyCode::Home) {
        goal = overview(size);
        rig.follow = false;
    }
    if pan != Vec3::ZERO {
        rig.follow = false;
        goal.centre += Quat::from_rotation_y(goal.yaw) * pan * (goal.distance.max(25.) * dt * 0.68);
        goal.centre.x = goal.centre.x.clamp(-size.x, size.x);
        goal.centre.z = goal.centre.z.clamp(-size.y, size.y);
    }
    if keys.just_pressed(KeyCode::KeyV) {
        rig.follow = !rig.follow;
    }
    let selected = session
        .selected
        .and_then(|id| battle.squad(id))
        .filter(|sq| on_field(battle, sq));
    if let Some(squad) = selected {
        if rig.follow || keys.just_pressed(KeyCode::KeyC) {
            goal.centre = world(squad.centre(), if rig.follow { 0.8 } else { 0. });
        }
        if keys.just_pressed(KeyCode::KeyC) {
            goal.distance = 38.;
            goal.elevation = 0.76;
            rig.follow = false;
        }
        if rig.follow && keys.just_pressed(KeyCode::KeyV) {
            goal.distance = 17.;
            goal.elevation = 0.32;
        }
    } else {
        rig.follow = false;
    }
    goal.yaw += controls.axis(KeyCode::KeyQ, KeyCode::KeyE) * dt * 1.6;
    if mouse.pressed(MouseButton::Middle) {
        goal.yaw -= motion.delta.x * 0.006;
        goal.elevation = (goal.elevation + motion.delta.y * 0.006).clamp(0.16, 1.52);
    }
    let sensitivity = match scroll.unit {
        MouseScrollUnit::Line => 0.14,
        MouseScrollUnit::Pixel => 0.003,
    };
    if scroll.delta.y != 0. {
        let wide = overview(size);
        let old = goal.distance;
        goal.distance =
            (old * (-scroll.delta.y * sensitivity).exp()).clamp(6., wide.distance.max(40.));
        if goal.distance > old && goal.distance > 40. {
            let t = (goal.distance - old) / (wide.distance - old).max(0.01);
            goal.centre = goal.centre.lerp(wide.centre, t);
            goal.elevation += (wide.elevation - goal.elevation) * t;
        }
    }
    goal
}
