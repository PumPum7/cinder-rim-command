//! Relief flights follow the simulation clock, including pauses and fast forward.
use super::{BattleSession, Palette, model, world};
use crate::Screen;
use bevy::{light::NotShadowCaster, prelude::*};
use sim::Side;
use std::f32::consts::{PI, TAU};

pub(super) const APPROACH_SECONDS: u32 = 6;

/// Local offset from the landing zone, shared with the camera's framing.
pub(super) fn inbound(approach: f32) -> Vec3 {
    let sweep = approach * approach;
    vec3(
        -15. * sweep,
        1. + 64. * approach.powf(1.7),
        -9. - 61. * sweep,
    )
}

#[derive(Component, Clone, Copy)]
pub(super) struct Flight {
    zone: Vec3,
    arrival: u32,
    heading: Quat,
    part: Part,
}

#[derive(Clone, Copy)]
enum Part {
    Hull,
    Jet { port: Vec3, aft: bool },
    Dust(f32),
    Light(f32),
}

pub(super) fn spawn(
    mut commands: Commands,
    session: Res<BattleSession>,
    assets: Res<AssetServer>,
    art: Res<Palette>,
) {
    for squad in session.battle.squads() {
        let Some(arrival) = session.battle.arrival_tick(squad.setup.id) else {
            continue;
        };
        let side = squad.setup.side;
        let (file, heading, ports): (_, _, &[(f32, f32)]) = match side {
            Side::League => (
                "league_dropship",
                Quat::IDENTITY,
                &[(-7., -4.5), (7., -4.5), (-7., 4.5), (7., 4.5)],
            ),
            Side::Synod => (
                "synod_dropship",
                Quat::from_rotation_y(PI),
                &[(-6.5, -4.), (6.5, -4.), (0., 5.)],
            ),
        };
        let Some(asset) = model(&assets, file) else {
            warn!("Missing dropship: {file}");
            continue;
        };
        let flight = Flight {
            zone: world(squad.setup.pos, 0.),
            arrival,
            heading,
            part: Part::Hull,
        };
        let root = || {
            (
                Transform::default(),
                Visibility::Hidden,
                DespawnOnExit(Screen::Battle),
            )
        };
        commands.spawn((flight, root(), asset));
        let mut detail = |part, material: &Handle<StandardMaterial>| {
            commands.spawn((
                Flight { part, ..flight },
                root(),
                Mesh3d(art.crystal.clone()),
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
            ));
        };
        for &(x, z) in ports {
            detail(
                Part::Jet {
                    port: vec3(x, 1.5, z),
                    aft: false,
                },
                art.flash(side),
            );
        }
        for sign in [-1., 1.] {
            detail(
                Part::Jet {
                    port: vec3(sign * 1.65, 3.2, -8.),
                    aft: true,
                },
                art.flash(side),
            );
            detail(Part::Light(sign), art.glow(side));
        }
        for i in 0..22 {
            detail(Part::Dust(i as f32), &art.smoke);
        }
    }
}

impl Flight {
    fn pose(self, t: f32) -> Option<Transform> {
        let lead = APPROACH_SECONDS as f32;
        if !(-lead..6.0).contains(&t) {
            return None;
        }
        let approach = (-t / lead).max(0.);
        let lift = ((t - 1.) / 5.).max(0.);
        let local = inbound(approach) + vec3(28., 72., 76. * lift) * lift * lift;
        let bank = 0.27 * approach - 0.36 * lift;
        let tilt = -0.21 * approach - 0.44 * lift;
        let hull = Transform::from_translation(self.zone + self.heading * local).with_rotation(
            self.heading * Quat::from_rotation_z(bank) * Quat::from_rotation_x(tilt),
        );
        let at = |offset, scale| {
            Transform::from_translation(hull.transform_point(offset))
                .with_rotation(hull.rotation)
                .with_scale(scale)
        };
        Some(match self.part {
            Part::Hull => hull,
            Part::Light(sign) => {
                let size = 0.21 + 0.22 * (t * 6. + sign).cos().max(0.).powi(5);
                at(vec3(2. * sign, 3., 7.5), Vec3::splat(size))
            }
            Part::Jet { port, aft } => {
                let pulse = 0.91 + 0.09 * (35. * t + port.x).sin();
                if aft {
                    let burn = (0.55 + 3. * approach + 6. * lift) * pulse;
                    at(port - Vec3::Z * burn * 0.8, vec3(0.64, 0.64, burn))
                } else {
                    let burn = (local.y * 0.48 + 0.83).min(3.2) * pulse;
                    at(port - Vec3::Y * burn * 0.8, vec3(0.86, burn, 0.86))
                }
            }
            Part::Dust(i) => {
                if !(-2.0..3.5).contains(&t) {
                    return None;
                }
                let age = (t * 0.76 + i * 0.382).rem_euclid(1.);
                let angle = TAU * i / 22. + age * 0.23;
                let size = (PI * age).sin() * (t + 2.).min(1.) * (3.5 - t).min(1.);
                let pos = vec3(0., 0.38 + age * 0.7, -9.)
                    + vec3(angle.sin(), 0., angle.cos()) * (4. + age * 12.);
                Transform::from_translation(self.zone + self.heading * pos)
                    .with_rotation(Quat::from_rotation_y(angle))
                    .with_scale(vec3(2.8, 0.82, 1.3) * size)
            }
        })
    }
}

pub(super) fn fly(
    session: Res<BattleSession>,
    mut parts: Query<(&Flight, &mut Transform, &mut Visibility)>,
) {
    let tick = session.battle.tick() as f32 - 1. + session.alpha;
    for (flight, mut transform, mut visible) in &mut parts {
        let t = (tick - flight.arrival as f32) / sim::TICKS_PER_SECOND as f32;
        if let Some(pose) = flight.pose(t) {
            transform.set_if_neq(pose);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}
