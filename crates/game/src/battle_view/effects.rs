//! Cosmetic only. Particle meshes share materials and reuse a high-water pool;
//! a separate budget of unshadowed lights follows the nearest visible projectiles.
use super::{
    BattleSession, Palette,
    units::{Actor, Muzzle, Vent},
    world,
};
use crate::{Screen, session::SimEvent};
use bevy::{light::NotShadowCaster, prelude::*};
use sim::{EventKind, Side, UnitKind};

#[derive(Clone, Copy)]
enum Warning {
    Perimeter,
    Countdown,
    Tick(f32),
}

#[derive(Clone, Copy)]
enum Motion {
    Shot {
        end: Vec3,
        side: Side,
        kind: UnitKind,
        hit: bool,
    },
    Shell {
        end: Vec3,
        side: Side,
        launch: u32,
        lands: u32,
        rise: f32,
    },
    Warning {
        launch: u32,
        lands: u32,
        part: Warning,
    },
    Lance,
    Flash(Side),
    MuzzleFlash(Side),
    Signal(Vec3),
    Wave,
    Heal,
    Fragment {
        velocity: Vec3,
        debris: bool,
    },
    Girder(Vec3),
    Puff(Vec3),
    Smoulder(f32),
}

#[derive(Component)]
pub(super) struct Effect {
    start: Vec3,
    age: f32,
    duration: f32,
    size: f32,
    motion: Motion,
}

#[derive(Component)]
pub(super) struct Radiance;

struct Spawn {
    fx: Effect,
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
pub(super) struct Pool {
    pending: Vec<Spawn>,
    free: Vec<Entity>,
    lights: Vec<(f32, Vec3, Side, f32)>,
    low: bool,
}

pub(super) fn setup(mut commands: Commands) {
    let low = std::env::var("CINDER_LOW").is_ok_and(|s| s == "1");
    commands.insert_resource(Pool { low, ..default() });
    for _ in 0..if low { 3 } else { 12 } {
        commands.spawn((
            Radiance,
            PointLight {
                intensity: 0.,
                radius: 0.36,
                shadow_maps_enabled: false,
                ..default()
            },
            Visibility::Hidden,
            DespawnOnExit(Screen::Battle),
        ));
    }
}

impl Pool {
    fn add(
        &mut self,
        art: &Palette,
        start: Vec3,
        size: f32,
        duration: f32,
        motion: Motion,
        mat: &Handle<StandardMaterial>,
    ) {
        let mesh = match motion {
            Motion::Shot {
                side: Side::Synod, ..
            }
            | Motion::Fragment { debris: true, .. }
            | Motion::Girder(_)
            | Motion::Warning {
                part: Warning::Tick(_),
                ..
            } => &art.cube,
            Motion::Lance => &art.drum,
            Motion::MuzzleFlash(_) => &art.spark,
            Motion::Wave | Motion::Heal | Motion::Warning { .. } => &art.ring,
            _ => &art.crystal,
        };
        self.pending.push(Spawn {
            fx: Effect {
                start,
                size,
                duration,
                motion,
                age: 0.,
            },
            mesh: mesh.clone(),
            mat: mat.clone(),
        });
    }
    fn puff(&mut self, art: &Palette, p: Vec3, size: f32, drift: Vec3) {
        self.add(art, p, size, 0.78, Motion::Puff(drift), &art.smoke);
    }
    // Short, upright flecks travel together. No ground decals, target lines or lights.
    fn transfer(&mut self, art: &Palette, carrier: &sim::Squad, unload: Option<sim::Pos>) {
        let roof = world(carrier.centre(), 3.2);
        let facing = world(carrier.soldiers[0].facing, 0.);
        let ramp = unload
            .map_or(roof - 4.5 * facing, |p| world(p, 0.))
            .with_y(1.);
        let across = (ramp - roof).cross(Vec3::Y).normalize_or(Vec3::X);
        for lane in [-1., 0., 1.] {
            let outer = ramp + across * (lane * 2.4);
            let inner = roof + across * (lane * 0.6);
            let (start, end) = if unload.is_some() {
                (inner, outer)
            } else {
                (outer, inner)
            };
            self.add(
                art,
                start,
                1.,
                0.58,
                Motion::Signal(end),
                art.glow(carrier.setup.side),
            );
        }
    }

    fn warning(
        &mut self,
        art: &Palette,
        p: Vec3,
        radius: f32,
        side: Side,
        launch: u32,
        lands: u32,
    ) {
        let duration = (lands - launch) as f32 / sim::TICKS_PER_SECOND as f32;
        let mut mark = |part, material: &Handle<StandardMaterial>| {
            self.add(
                art,
                p,
                radius,
                duration,
                Motion::Warning {
                    launch,
                    lands,
                    part,
                },
                material,
            );
        };
        mark(Warning::Perimeter, &art.hot);
        mark(Warning::Countdown, art.glow(side));
        for i in 0..8 {
            mark(
                Warning::Tick(i as f32 * std::f32::consts::FRAC_PI_4),
                &art.hot,
            );
        }
    }

    fn strike(&mut self, art: &Palette, p: Vec3, radius: f32, side: Side) {
        // A brief hot core and a longer faction-coloured afterimage. The shock
        // front stops at the actual blast radius, independent of graphics quality.
        self.add(art, p, 2.4, 0.17, Motion::Lance, &art.hot);
        self.add(art, p, 1.35, 0.37, Motion::Lance, art.glow(side));
        self.add(art, p, radius, 0.56, Motion::Wave, art.glow(side));
        self.burst(art, p, radius * 0.32, side);
        let count = if self.low { 5 } else { 10 };
        for i in 0..count {
            let angle = std::f32::consts::TAU * i as f32 / count as f32;
            let ray = Vec3::new(angle.sin(), 0., angle.cos());
            let start = p + ray * (radius * 0.21);
            self.add(
                art,
                start,
                radius * 0.27,
                1.5 + 0.16 * (i % 3) as f32,
                Motion::Puff(ray * 2.3 + Vec3::Y * 0.84),
                &art.smoke,
            );
        }
    }

    fn collapse(&mut self, art: &Palette, p: Vec3, radius: f32) {
        // Replace the blocker immediately. Only short-lived fragments fall
        // through its old footprint, never a standing shell over a clear path.
        let count = if self.low { 3 } else { 6 };
        for i in 0..count {
            let angle = p.x + std::f32::consts::TAU * i as f32 / count as f32;
            let ray = Vec3::new(angle.sin(), 0., angle.cos());
            let start = p + ray * (0.25 * radius);
            let stagger = (i % 3) as f32;
            self.add(
                art,
                start,
                radius,
                0.58 + 0.09 * stagger,
                Motion::Girder(ray),
                &art.dark,
            );
            self.add(
                art,
                start,
                radius * 0.75,
                1.65 + 0.24 * stagger,
                Motion::Puff(ray * 1.35 + Vec3::Y * 0.73),
                &art.smoke,
            );
            self.add(
                art,
                start + Vec3::Y * 1.6,
                1.5,
                0.72,
                Motion::Fragment {
                    velocity: ray * 2. + Vec3::Y * 2.5,
                    debris: false,
                },
                &art.hot,
            );
        }
        self.add(
            art,
            p,
            radius,
            2.8,
            Motion::Puff(Vec3::new(-0.54, 2.3, 0.)),
            &art.smoke,
        );
    }

    pub(super) fn strafe(
        &mut self,
        art: &Palette,
        muzzle: Vec3,
        end: Vec3,
        side: Side,
        lands: u32,
    ) {
        self.add(
            art,
            muzzle,
            1.8,
            0.13,
            Motion::MuzzleFlash(side),
            art.flash(side),
        );
        self.add(
            art,
            muzzle,
            1.6,
            0.5,
            Motion::Shell {
                end,
                side,
                launch: lands - super::gunship::FLIGHT_TICKS,
                lands,
                rise: if side == Side::League { 1.2 } else { 0. },
            },
            art.glow(side),
        );
    }

    fn wreck(&mut self, art: &Palette, p: Vec3, side: Side) {
        // A venting seam under a finite, thinning smoke column. Recycle the same
        // wisps through the column rather than spawning new effects every frame.
        let count = if self.low { 2 } else { 5 };
        for i in 0..count {
            let phase = i as f32 / count as f32;
            self.add(art, p, 2.1, 11., Motion::Smoulder(phase), &art.smoke);
        }
        if !self.low {
            self.add(art, p, 0.88, 3.3, Motion::Smoulder(0.), art.flash(side));
        }
    }

    pub(super) fn burst(&mut self, art: &Palette, p: Vec3, size: f32, side: Side) {
        let tint = if side == Side::League {
            &art.violet
        } else {
            art.glow(side)
        };
        if size > 0.6 {
            self.puff(art, p, size, Vec3::new(-0.74, 1.3, 0.));
        }
        if size > 1.3 {
            self.add(art, p, size, 0.24, Motion::Flash(side), &art.hot);
            self.add(art, p.with_y(0.13), size * 2., 0.38, Motion::Wave, tint);
        }
        if size >= 2. {
            // The core extinguishes first, leaving slower pockets of hot gas
            // rolling outward under the debris. Keep their spread inside the wave.
            let lobes = if self.low { 1 } else { 4 };
            for i in 0..lobes {
                let a = p.z + i as f32 * std::f32::consts::TAU / lobes as f32;
                let drift = Vec3::new(a.sin(), 1. + 0.44 * a.cos(), a.cos());
                self.add(
                    art,
                    p,
                    size * 0.83,
                    0.39 + 0.07 * i as f32,
                    Motion::Puff(drift),
                    &art.flame,
                );
            }
        }
        let count = if self.low {
            3
        } else if size > 1.3 {
            11
        } else {
            5
        };
        for i in 0..count {
            let angle = i as f32 * 2.4 + p.x;
            let velocity = Vec3::new(angle.sin(), 1. + angle.cos().abs(), angle.cos()) * 2.;
            let debris = i % 3 == 0 && size > 0.8;
            let mat = if debris {
                &art.dark
            } else if i % 2 == 0 {
                &art.hot
            } else {
                tint
            };
            self.add(
                art,
                p,
                size,
                if debris { 1.2 + size * 0.23 } else { 0.33 },
                Motion::Fragment { velocity, debris },
                mat,
            );
        }
    }
}

/// Radius and length are visual cues, not hitboxes.
fn profile(kind: UnitKind) -> (f32, f32) {
    match kind {
        UnitKind::Line => (1., 3.7),
        UnitKind::Skirmisher => (0.81, 2.1),
        UnitKind::Heavy => (1.38, 5.6),
        UnitKind::Walker => (2.25, 7.2),
        UnitKind::Breacher => (1.55, 1.95),
        UnitKind::Support => (0.9, 2.8),
        UnitKind::Carrier => (1.13, 3.35),
        UnitKind::Siege => (2.5, 1.3),
    }
}

pub(super) fn emit(
    mut pool: ResMut<Pool>,
    session: Res<BattleSession>,
    art: Res<Palette>,
    mut events: MessageReader<SimEvent>,
    muzzles: Query<(&Muzzle, &GlobalTransform)>,
    vents: Query<(&Vent, &GlobalTransform)>,
    actors: Query<&Actor>,
) {
    let battle = &session.battle;
    for actor in &actors {
        if let Some(p) = actor.footfall {
            for sign in [-1., 1.] {
                pool.puff(&art, p, 0.86, Vec3::new(sign * 0.84, 0.53, 0.27));
            }
        }
    }
    for SimEvent(event) in events.read() {
        match event.kind {
            EventKind::Shot {
                squad,
                soldier,
                from,
                to,
                ..
            }
            | EventKind::ShellLaunched {
                squad,
                soldier,
                from,
                to,
                ..
            } => {
                let Some(shooter) = battle.squad(squad) else {
                    continue;
                };
                let side = shooter.setup.side;
                let kind = shooter.setup.kind;
                let (mut size, _) = profile(kind);
                if matches!(battle.variant(squad), Some("Bastion" | "Howitzer")) {
                    size *= 1.28;
                }
                let start = muzzles
                    .iter()
                    .find(|(m, _)| m.0 == squad && m.1 == soldier as usize)
                    .map_or_else(
                        || world(from, if kind.is_vehicle() { 3.9 } else { 1.55 }),
                        |(_, t)| t.translation(),
                    );
                let (motion, duration) = match event.kind {
                    EventKind::Shot { target, hit, .. } => {
                        let height = if !hit {
                            0.08
                        } else if battle
                            .squad(target)
                            .is_some_and(|s| s.setup.kind.is_vehicle())
                        {
                            3.
                        } else {
                            1.38
                        };
                        let end = world(to, height);
                        (
                            Motion::Shot {
                                end,
                                side,
                                kind,
                                hit,
                            },
                            (start.distance(end) / 165.).clamp(0.09, 0.38),
                        )
                    }
                    EventKind::ShellLaunched { lands, .. } => (
                        Motion::Shell {
                            end: world(to, 0.1),
                            rise: (world(to, 0.1).distance(start) * 0.32).clamp(9., 36.),
                            side,
                            launch: event.tick,
                            lands,
                        },
                        (lands - event.tick) as f32 / sim::TICKS_PER_SECOND as f32,
                    ),
                    _ => unreachable!(),
                };
                pool.add(
                    &art,
                    start,
                    size,
                    0.085,
                    Motion::MuzzleFlash(side),
                    art.flash(side),
                );
                pool.add(&art, start, size, duration, motion, art.glow(side));
                if side == Side::Synod {
                    let port = vents
                        .iter()
                        .find(|(v, _)| v.0 == squad && v.1 == soldier as usize)
                        .map_or(start, |(_, t)| t.translation());
                    pool.puff(&art, port, size * 0.74, Vec3::new(-0.32, 1.6, 0.));
                }
            }
            EventKind::OrbitalWarning {
                side,
                pos,
                lands,
                radius,
            } => {
                pool.warning(&art, world(pos, 0.18), radius, side, event.tick, lands);
            }
            EventKind::OrbitalImpact { side, pos, radius } => {
                pool.strike(&art, world(pos, 0.22), radius, side);
            }
            EventKind::CoverDestroyed { index, pos } if battle.is_structure(index as usize) => {
                let radius = session.original_terrain().obstacles[index as usize].radius;
                pool.collapse(&art, world(pos, 0.12), radius);
            }
            EventKind::CoverDestroyed { pos, .. } => {
                let p = world(pos, 0.4);
                pool.puff(&art, p, 2.3, Vec3::new(0.35, 1.15, 0.2));
                for angle in [0_f32, 2.1, 4.2] {
                    let velocity = Vec3::new(angle.sin(), 2.6, angle.cos()) * 1.6;
                    pool.add(
                        &art,
                        p,
                        1.9,
                        0.81,
                        Motion::Fragment {
                            velocity,
                            debris: true,
                        },
                        &art.dark,
                    );
                }
            }
            EventKind::ShellLanded { squad, pos, radius } => {
                if let Some(s) = battle.squad(squad) {
                    pool.burst(
                        &art,
                        world(pos, 0.35),
                        (radius * 0.5).clamp(2., 5.),
                        s.setup.side,
                    );
                }
            }
            EventKind::Casualty { squad, pos, .. } => {
                if let Some(s) = battle.squad(squad) {
                    let large = s.setup.kind.is_vehicle();
                    if large {
                        pool.wreck(&art, world(pos, 1.65), s.setup.side);
                    }
                    pool.burst(
                        &art,
                        world(pos, if large { 2. } else { 0.8 }),
                        if large { 3.5 } else { 1. },
                        s.setup.side,
                    );
                }
            }
            EventKind::Healed { squad, pos, .. } => {
                if let Some(s) = battle.squad(squad) {
                    pool.add(
                        &art,
                        world(pos, 0.15),
                        0.83,
                        0.73,
                        Motion::Heal,
                        art.glow(s.setup.side),
                    );
                }
            }
            EventKind::Loaded { carrier, .. } => {
                if let Some(c) = battle.squad(carrier) {
                    pool.transfer(&art, c, None);
                }
            }
            EventKind::Unloaded { carrier, pos, .. } => {
                // A wreck already produces a burst; don't signal a normal dismount.
                if let Some(c) = battle.squad(carrier).filter(|c| c.alive() > 0) {
                    pool.transfer(&art, c, Some(pos));
                }
                pool.puff(&art, world(pos, 0.24), 1.7, Vec3::new(-0.5, 0.47, 0.42));
            }
            EventKind::Surrendered { squad, .. } => {
                if let Some(s) = battle.squad(squad) {
                    for m in s.soldiers.iter().filter(|m| m.health > 0.).take(5) {
                        pool.add(
                            &art,
                            world(m.pos, 4.6),
                            0.9,
                            0.85,
                            Motion::Signal(world(m.pos, 2.1)),
                            &art.neutral,
                        );
                    }
                }
            }
            EventKind::Concluded(d)
                if d.situation == sim::Situation::FallenMachine
                    && d.outcome == Some(sim::Outcome::Saved) =>
            {
                if let Some(s) = battle.squad(d.squad) {
                    let p = world(s.centre(), 1.);
                    for offset in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                        pool.add(
                            &art,
                            p + 1.6 * offset,
                            1.4,
                            0.94,
                            Motion::Signal(p + 6. * Vec3::Y + offset),
                            art.glow(s.setup.side),
                        );
                    }
                }
            }
            EventKind::Routed { squad } | EventKind::Rallied { squad } => {
                if let Some(s) = battle.squad(squad) {
                    let mat = if s.routed {
                        &art.violet
                    } else {
                        art.glow(s.setup.side)
                    };
                    pool.add(&art, world(s.centre(), 0.13), 9., 0.82, Motion::Wave, mat);
                }
            }
            _ => {}
        }
    }
}

impl Effect {
    fn fraction(&self, session: &BattleSession) -> f32 {
        if let Motion::Shell { launch, lands, .. } | Motion::Warning { launch, lands, .. } =
            self.motion
        {
            if session.battle.outcome().is_some() {
                return 1.;
            }
            let span = lands.saturating_sub(launch).max(1);
            let ticks = session.battle.tick().saturating_sub(launch);
            if ticks >= span {
                return 1.;
            }
            // A paused decision can set alpha to 1. Keep the warning visible
            // through that pause if the landing tick has not actually happened.
            return ((ticks as f32 + session.alpha) / span as f32).min(0.99999);
        }
        (self.age / self.duration).min(1.)
    }
    fn pose(&self, u: f32, view: Quat) -> Transform {
        let size = self.size;
        let mut t = Transform::from_translation(self.start);
        match self.motion {
            Motion::Shot {
                end, side, kind, ..
            } => {
                let arc = if side == Side::League { 0.94 } else { 0. };
                let v = end - self.start;
                t.translation = self.start.lerp(end, u) + Vec3::Y * (arc * 4. * u * (1. - u));
                let tangent = v + Vec3::Y * (arc * 4. * (1. - 2. * u));
                t.rotation = Quat::from_rotation_arc(Vec3::Z, tangent.normalize_or(Vec3::Z));
                let length = profile(kind).1.min(v.length());
                let width = if kind == UnitKind::Breacher {
                    0.52
                } else {
                    0.27
                };
                let shape = if side == Side::League { 0.59 } else { 1. };
                t.scale = Vec3::new(width * size, 0.27 * size, length) * shape;
            }
            Motion::Shell { end, rise, .. } => {
                t.translation = self.start.lerp(end, u) + Vec3::Y * (rise * 4. * u * (1. - u));
                t.rotation = Quat::from_rotation_arc(
                    Vec3::Z,
                    (end - self.start + Vec3::Y * (rise * 4. * (1. - 2. * u)))
                        .normalize_or(Vec3::Z),
                );
                t.scale = Vec3::new(0.52, 0.52, 1.2);
            }
            Motion::Warning { part, .. } => {
                match part {
                    Warning::Tick(angle) => {
                        // Each radial notch sweeps inwards; the outer edge stays fixed.
                        let pulse = (u * 6.).fract();
                        let ray = Vec3::new(angle.sin(), 0., angle.cos());
                        t.translation += ray * size * (0.94 - pulse * 0.13);
                        t.rotation = Quat::from_rotation_y(angle);
                        t.scale = Vec3::new(0.32, 0.22, size * 0.11);
                    }
                    Warning::Perimeter | Warning::Countdown => {
                        t.rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                        let radius = if matches!(part, Warning::Countdown) {
                            t.translation.y += 0.03;
                            size * (1. - u) * 0.94
                        } else {
                            size
                        };
                        t.scale = Vec3::splat(radius.max(0.01));
                    }
                }
            }
            Motion::Lance => {
                t.translation.y += 60.;
                let width = size * (1. - u * u);
                t.scale = Vec3::new(width, 120., width);
            }
            Motion::Signal(end) => {
                let fade = (std::f32::consts::PI * u).sin().max(0.01);
                t.translation = self.start.lerp(end, u * u * (3. - 2. * u));
                t.scale = Vec3::new(0.21, 0.62, 0.21) * (size * fade);
            }
            Motion::MuzzleFlash(_) => {
                t.rotation = view * Quat::from_rotation_z(self.start.x + self.start.z);
                t.scale = Vec3::splat(size * 1.1 * (1. - u));
            }
            Motion::Flash(_) => t.scale = Vec3::splat(size * 0.71 * (1. - u)),
            Motion::Wave | Motion::Heal => {
                t.rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                if matches!(self.motion, Motion::Heal) {
                    t.translation.y += u * 2.;
                    t.scale = Vec3::splat(size * (1. - u * u));
                } else {
                    t.scale = Vec3::splat(size * u.max(0.01));
                }
            }
            Motion::Fragment {
                velocity,
                debris: false,
            } => {
                t.translation += (velocity - Vec3::Y * (u * 4.)) * u * size;
                let tangent = velocity - Vec3::Y * (8. * u);
                t.rotation = Quat::from_rotation_arc(Vec3::Z, tangent.normalize_or(Vec3::Z));
                t.scale = Vec3::new(0.12, 0.12, 0.58) * (1. - u) * size;
            }
            Motion::Fragment {
                velocity,
                debris: true,
            } => {
                // Tumbling armour plates hit the deck, skip once and skid flat.
                let air = (u / 0.46).min(1.);
                let skip = ((u - 0.46) / 0.22).clamp(0., 1.);
                let skid = ((u - 0.68) / 0.23).clamp(0., 1.);
                let turn = velocity.x.atan2(velocity.z);
                t.translation +=
                    velocity.with_y(0.) * size * (0.73 * air + 0.21 * skip + 0.06 * skid);
                t.translation.y = self.start.y * (1. - air)
                    + 0.04 * size * air
                    + size * velocity.y * (air * (1. - air) + 0.17 * skip * (1. - skip));
                t.rotation = Quat::from_rotation_y(turn + 3. * air + skip)
                    * Quat::from_rotation_x(std::f32::consts::TAU * (air + skip));
                t.scale = Vec3::new(0.22, 0.07, 0.36) * size * ((1. - u) * 6.).min(1.);
            }
            Motion::Smoulder(phase) => {
                let age = (u * 6. + phase).fract();
                let drift = vec3(-0.45 - phase, 2.8, (phase * 7.).sin() * 0.58);
                t.translation += drift * size * age;
                t.rotation = Quat::from_rotation_y(self.start.z + phase * 7. + age);
                let fade = (u * 12.).min(1.) * (1. - u * u);
                t.scale = Vec3::splat(size * fade * (std::f32::consts::PI * age).sin());
            }
            Motion::Girder(ray) => {
                let fall = u * u;
                let axis = Vec3::Y.lerp(ray, fall).normalize();
                let length = size * 0.83;
                t.translation += ray * (size * 0.28 * u) + axis * (length * 0.5);
                t.rotation = Quat::from_rotation_arc(Vec3::Y, axis);
                t.scale = Vec3::new(0.25, length, 0.34) * ((1. - u) * 4.).min(1.);
            }
            Motion::Puff(drift) => {
                t.translation += drift * u * size;
                t.scale = Vec3::splat(size * 0.69 * (std::f32::consts::PI * u).sin().max(0.01));
            }
        }
        t
    }
}

type LightPool<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut PointLight,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<Radiance>, Without<Effect>),
>;

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Lighting<'w, 's> {
    camera: Single<'w, 's, &'static GlobalTransform, With<Camera3d>>,
    lights: LightPool<'w, 's>,
}

pub(super) fn animate(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<BattleSession>,
    art: Res<Palette>,
    mut pool: ResMut<Pool>,
    mut effects: Query<(Entity, &mut Effect, &mut Transform)>,
    Lighting { camera, mut lights }: Lighting,
) {
    let dt = super::effect_delta(&session, &time);
    let view = camera.rotation();
    pool.lights.clear();
    for (entity, mut fx, mut t) in &mut effects {
        fx.age += dt;
        let u = fx.fraction(&session);
        if u >= 1. {
            if let Motion::Shot { end, side, hit, .. } = fx.motion {
                pool.burst(&art, end, fx.size * if hit { 0.95 } else { 0.54 }, side);
            }
            commands
                .entity(entity)
                .remove::<Effect>()
                .insert(Visibility::Hidden);
            pool.free.push(entity);
            continue;
        }
        t.set_if_neq(fx.pose(u, view));
        let (side, power) = match fx.motion {
            Motion::Flash(side) | Motion::MuzzleFlash(side) => (side, 1.5 * (1. - u)),
            Motion::Shot { side, .. } | Motion::Shell { side, .. } => (side, 1.),
            _ => continue,
        };
        let distance = camera.translation().distance_squared(t.translation);
        pool.lights
            .push((distance / fx.size, t.translation, side, fx.size * power));
    }
    pool.lights.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (mut light, mut t, mut visible)) in lights.iter_mut().enumerate() {
        if let Some(&(_, pos, side, size)) = pool.lights.get(i) {
            visible.set_if_neq(Visibility::Inherited);
            t.translation = pos;
            light.color = match side {
                Side::League => Color::srgb(0.08, 1., 0.78),
                Side::Synod => Color::srgb(1., 0.31, 0.07),
            };
            light.intensity = 92_000. * size;
            light.range = 5.8 * size.max(0.6);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    let Pool { pending, free, .. } = &mut *pool;
    for Spawn { fx, mesh, mat } in pending.drain(..) {
        let mut entity = match free.pop() {
            Some(id) => commands.entity(id),
            None => commands.spawn((NotShadowCaster, DespawnOnExit(Screen::Battle))),
        };
        entity.insert((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            fx.pose(fx.fraction(&session), view),
            Visibility::Inherited,
            fx,
        ));
    }
}
