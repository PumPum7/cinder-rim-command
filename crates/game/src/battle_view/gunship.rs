//! Strafing runs and their ground telegraph share the simulation's impact schedule.
use super::{BattleSession, Palette, effects::Pool, world};
use crate::{Screen, session::SimEvent};
use bevy::{light::NotShadowCaster, prelude::*};
use sim::{EventKind, GUNSHIP_DURATION, GUNSHIP_IMPACTS, GUNSHIP_RADIUS, Pos, Side};

pub(super) const FLIGHT_TICKS: u32 = sim::TICKS_PER_SECOND / 2;

#[derive(Component)]
pub(super) struct Run {
    start: u32,
    previous: u32,
    from: Pos,
    to: Pos,
    side: Side,
}

/// Shared with the close-up camera. Stay level through the attack, rolling
/// through the descending approach and climbing out on the opposite wing.
pub(super) fn pose(from: Pos, to: Pos, u: f32) -> Transform {
    let delta = to - from;
    let bank = 2. * u - 1.;
    let height = 13. + 19. * bank * bank;
    let yaw = delta.x.atan2(delta.y);
    Transform::from_translation(world(from + delta * u, height)).with_rotation(
        Quat::from_rotation_y(yaw)
            * Quat::from_rotation_x(-0.49 * bank)
            * Quat::from_rotation_z(0.75 * bank.powi(3)),
    )
}

pub(super) fn animate(
    mut commands: Commands,
    session: Res<BattleSession>,
    mut events: MessageReader<SimEvent>,
    art: Res<Palette>,
    mut pool: ResMut<Pool>,
    mut gizmos: Gizmos,
    mut runs: Query<(Entity, &mut Run, &mut Transform)>,
) {
    for SimEvent(event) in events.read() {
        let EventKind::GunshipRun { side, from, to } = event.kind else {
            continue;
        };
        let age = session.battle.tick().saturating_sub(event.tick) as f32 + session.alpha;
        let mut hull = commands.spawn((
            Run {
                start: event.tick,
                previous: 0,
                from,
                to,
                side,
            },
            pose(from, to, age / GUNSHIP_DURATION as f32),
            Visibility::Inherited,
            DespawnOnExit(Screen::Battle),
        ));
        if let Some(asset) = art.gunship(side) {
            hull.insert(asset);
        } else {
            warn!("Missing {side:?} gunship");
        }
        for x in [-3., 3.] {
            for (length, width, material) in [(3.1, 0.48, art.flash(side)), (1.3, 0.24, &art.hot)] {
                hull.with_child((
                    Mesh3d(art.crystal.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_xyz(x, 0., -3.6 - 0.76 * length)
                        .with_scale(vec3(width, width, length)),
                    NotShadowCaster,
                ));
            }
        }
    }

    for (id, mut run, mut hull) in &mut runs {
        let elapsed = session.battle.tick().saturating_sub(run.start);
        if elapsed >= GUNSHIP_DURATION || session.battle.outcome().is_some() {
            commands.entity(id).despawn();
            continue;
        }
        let clock = elapsed as f32 + session.alpha;
        hull.set_if_neq(pose(run.from, run.to, clock / GUNSHIP_DURATION as f32));
        let track = run.to - run.from;
        let forward = world(track, 0.).normalize_or(Vec3::Z);
        let across = forward.cross(Vec3::Y);
        let ink = match run.side {
            Side::League => Color::linear_rgb(0.1, 3.2, 1.8),
            Side::Synod => Color::linear_rgb(4.5, 0.66, 0.05),
        };
        for (lands, along) in GUNSHIP_IMPACTS {
            let end = world(run.from + track * along, 0.22);
            let fire = lands - FLIGHT_TICKS;
            if elapsed >= lands {
                if run.previous < lands {
                    pool.burst(&art, end, GUNSHIP_RADIUS * 0.34, run.side);
                }
                continue;
            }
            // A directional ladder, rather than five overlapping targeting circles.
            let closing = ((clock - fire as f32) / FLIGHT_TICKS as f32).clamp(0., 1.);
            let width = 2.4 + (GUNSHIP_RADIUS - 2.4) * closing;
            for sign in [-1., 1.] {
                let wing = end + across * sign * width;
                let edge = end + across * sign * GUNSHIP_RADIUS;
                gizmos.line(wing, end + forward * 2.7, ink);
                gizmos.line(edge - forward * 2., edge + forward * 2., ink);
            }
            // Check tick crossings, not equality: a fast frame can advance several ticks.
            if run.previous < fire && elapsed >= fire {
                let attack = pose(run.from, run.to, fire as f32 / GUNSHIP_DURATION as f32);
                for x in [-1., 1.] {
                    let muzzle = attack.transform_point(vec3(x, -0.65, 3.));
                    pool.strafe(&art, muzzle, end, run.side, run.start + lands);
                }
            }
        }
        run.previous = elapsed;
    }
}
