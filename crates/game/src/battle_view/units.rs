//! One root per soldier. Both GLB and temporary meshes use the same local joint animation.
use super::{BattleSession, Palette, model, world};
use crate::{Screen, session::SimEvent};
use bevy::{gltf::GltfMaterialName, prelude::*, world_serialization::WorldInstanceReady};
use sim::{Side, UnitKind};

#[derive(Component)]
pub(super) struct Actor {
    squad: usize,
    index: usize,
    gait: f32,
    travel: f32,
    animate_now: bool,
    disabled: bool,
    // Highwater armoured variants share their sim kind with a different rig.
    tank: bool,
    pressure: f32,
    rollout: Option<(u32, Vec3)>,
    stride: f32,
    fall: f32,
    recoil: f32,
    flash: f32,
    idle: f32,
    aim: Vec2,
    pub(super) footfall: Option<Vec3>,
}

#[derive(Component)]
pub(super) struct Muzzle(pub sim::SquadId, pub usize);
#[derive(Component)]
pub(super) struct Vent(pub sim::SquadId, pub usize);
#[derive(Component)]
pub(super) enum Finish {
    Lamp(Entity),
    Hull(Entity),
}
#[derive(Component)]
pub(super) struct Joint {
    actor: Entity,
    part: Part,
    rest: Transform,
}

enum Part {
    Hip(f32),
    Knee(f32),
    Body,
    Gun,
    Turret,
    Wheel(f32),
    Float,
    Pad(f32),
}

pub(super) fn spawn(
    mut commands: Commands,
    session: Res<BattleSession>,
    assets: Res<AssetServer>,
    art: Res<Palette>,
) {
    for (squad, s) in session.battle.squads().iter().enumerate() {
        let side = s.setup.side;
        let kind = s.setup.kind;
        let variant = session.battle.variant(s.setup.id);
        let file = match variant {
            Some(variant @ ("Pathfinder" | "Strider" | "Bastion" | "Howitzer")) => {
                format!("{side:?}_{variant}")
            }
            _ => format!("{side:?}_{kind:?}"),
        }
        .to_lowercase();
        let scene = model(&assets, &file);
        let officer = model(&assets, &format!("{file}_officer"));
        for (index, soldier) in s.soldiers.iter().enumerate() {
            let actor = Actor {
                squad,
                index,
                gait: index as f32 * 2.7,
                travel: 0.,
                animate_now: true,
                disabled: false,
                tank: matches!(variant, Some("Bastion" | "Howitzer")),
                pressure: 0.,
                rollout: None,
                stride: 0.,
                fall: 0.,
                recoil: 0.,
                flash: 0.,
                idle: (squad * 13 + index * 7) as f32 * 0.83,
                aim: Vec2::ZERO,
                footfall: None,
            };
            let mut root = commands.spawn((
                actor,
                Transform::from_translation(world(soldier.pos, 0.))
                    .with_scale(Vec3::splat(if kind.is_vehicle() { 1. } else { 1.3 })),
                if session.battle.in_reserve(s.setup.id) {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                DespawnOnExit(Screen::Battle),
            ));
            let asset = if index == 0 {
                officer.as_ref().or(scene.as_ref())
            } else {
                scene.as_ref()
            };
            if let Some(asset) = asset {
                root.insert(asset.clone()).observe(bind);
            } else {
                let id = root.id();
                stand_in(&mut commands, id, &art, side, kind);
            }
        }
    }
}

fn bind(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform)>,
    materials: Query<&GltfMaterialName>,
    actors: Query<&Actor>,
    session: Res<BattleSession>,
) {
    let actor = event.entity;
    let Ok(a) = actors.get(actor) else { return };
    let vehicle = session.battle.squads()[a.squad].setup.kind.is_vehicle();
    for id in children.iter_descendants(actor) {
        if let Ok(material) = materials.get(id) {
            if material.ends_with("_glow") {
                commands.entity(id).insert(Finish::Lamp(actor));
            } else if vehicle && material.ends_with("_hull") {
                commands.entity(id).insert(Finish::Hull(actor));
            }
        }
        let Ok((name, rest)) = nodes.get(id) else {
            continue;
        };
        let phase = if matches!(
            name.as_str(),
            "leg_l" | "leg_fl" | "leg_br" | "shin_l" | "shin_fl" | "shin_br"
        ) {
            1.
        } else {
            -1.
        };
        let part = match name.as_str() {
            "body" | "hull" => Part::Body,
            "arms" | "gun" => Part::Gun,
            "turret" => Part::Turret,
            "float" | "yoke" => Part::Float,
            n if n.starts_with("wheel_") => {
                Part::Wheel(if n.starts_with("wheel_f") { 0.62 } else { 0.95 })
            }
            n if n.starts_with("pad_") => Part::Pad(if n == "pad_fl" || n == "pad_br" {
                1.
            } else {
                -1.
            }),
            "vent" => {
                commands
                    .entity(id)
                    .insert(Vent(session.battle.squads()[a.squad].setup.id, a.index));
                continue;
            }
            "muzzle" => {
                commands
                    .entity(id)
                    .insert(Muzzle(session.battle.squads()[a.squad].setup.id, a.index));
                continue;
            }
            n if n.starts_with("leg_") => Part::Hip(phase),
            n if n.starts_with("shin_") => Part::Knee(phase),
            _ => continue,
        };
        commands.entity(id).insert(Joint {
            actor,
            part,
            rest: *rest,
        });
    }
}

fn stand_in(commands: &mut Commands, actor: Entity, art: &Palette, side: Side, kind: UnitKind) {
    let walker = kind.is_vehicle();
    let width = match kind {
        UnitKind::Walker => 3.6,
        UnitKind::Line => 0.82,
        UnitKind::Skirmisher => 0.65,
        UnitKind::Heavy => 1.15,
        UnitKind::Support => 0.7,
        UnitKind::Breacher => 1.0,
        UnitKind::Siege => 2.4,
        UnitKind::Carrier => 2.8,
    };
    let height = match kind {
        UnitKind::Walker => 5.4,
        UnitKind::Siege => 3.6,
        UnitKind::Carrier => 2.8,
        _ => 1.94,
    };
    let body = if side == Side::League {
        &art.drum
    } else {
        &art.cube
    };
    commands.entity(actor).with_children(|parts| {
        let rest = Transform::from_xyz(0., height * 0.66, 0.).with_scale(Vec3::new(
            width,
            height * 0.48,
            width * 0.92,
        ));
        parts.spawn((
            Mesh3d(body.clone()),
            MeshMaterial3d(art.plate(side).clone()),
            rest,
            Joint {
                actor,
                part: Part::Body,
                rest,
            },
        ));
        let lamp = if side == Side::League {
            Transform::from_xyz(0., height * 0.89, 0.).with_scale(Vec3::new(
                width * 1.1,
                height * 0.11,
                width * 1.1,
            ))
        } else {
            Transform::from_xyz(width * 0.25, height * 0.77, 0.).with_scale(Vec3::new(
                width * 0.25,
                height * 0.46,
                width * 1.06,
            ))
        };
        parts.spawn((
            Mesh3d(body.clone()),
            MeshMaterial3d(art.glow(side).clone()),
            lamp,
            Finish::Lamp(actor),
        ));
        parts.spawn((
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(art.dark.clone()),
            Transform::from_xyz(-width * 0.32, height * 0.64, width * 0.54).with_scale(Vec3::new(
                width * 0.3,
                height * 0.14,
                width,
            )),
        ));
        for phase in [-1., 1.] {
            for z in if walker {
                &[-0.36, 0.36][..]
            } else {
                &[0.][..]
            } {
                let rest = Transform::from_xyz(width * 0.26 * phase, height * 0.44, width * z);
                parts
                    .spawn((
                        rest,
                        Visibility::default(),
                        Joint {
                            actor,
                            part: Part::Hip(phase),
                            rest,
                        },
                    ))
                    .with_child((
                        Mesh3d(art.drum.clone()),
                        MeshMaterial3d(art.dark.clone()),
                        Transform::from_xyz(0., -height * 0.22, 0.).with_scale(Vec3::new(
                            width * 0.34,
                            height * 0.44,
                            width * 0.32,
                        )),
                    ));
            }
        }
    });
}

pub(super) fn update(
    session: Res<BattleSession>,
    time: Res<Time>,
    mut events: MessageReader<SimEvent>,
    mut actors: Query<(&mut Actor, &mut Transform, &mut Visibility)>,
    camera: Single<&GlobalTransform, With<Camera3d>>,
) {
    let dt = super::effect_delta(&session, &time);
    let squads = session.battle.squads();
    for SimEvent(e) in events.read() {
        if let sim::EventKind::Reinforced { squad, pos } = e.kind {
            // Compress the two ranks onto the ramp in their existing lateral order.
            // The ramp meets the LZ, with the ship 9 m behind it for one second.
            for (mut a, _, _) in &mut actors {
                let s = &squads[a.squad];
                if s.setup.id != squad {
                    continue;
                }
                let forward = if s.setup.side == Side::League {
                    1.
                } else {
                    -1.
                };
                let delta = s.soldiers[a.index].prev_pos - pos;
                let rear = delta.y * forward < 0.;
                let start = world(pos, if rear { 1. } else { 0.6 })
                    + Vec3::new(delta.x * 0.55, 0., forward * if rear { -3.1 } else { -1.3 });
                a.rollout = Some((e.tick, start));
                a.stride = 1.;
            }
        }
        // Only a settled, still-open machine decision immobilizes a living walker.
        // Never infer its state from low health, a pending question or a future outcome.
        if let sim::EventKind::Settled(d) | sim::EventKind::Concluded(d) = e.kind
            && d.situation == sim::Situation::FallenMachine
        {
            for (mut a, _, _) in &mut actors {
                if squads[a.squad].setup.id == d.squad {
                    a.disabled = matches!(e.kind, sim::EventKind::Settled(_));
                }
            }
        }
        if let sim::EventKind::ShellLaunched { squad, soldier, .. } = e.kind {
            for (mut a, _, _) in &mut actors {
                if squads[a.squad].setup.id == squad && a.index == soldier as usize {
                    a.recoil = 1.;
                }
            }
        }
        if let sim::EventKind::Shot {
            squad,
            soldier,
            target,
            hit,
            to,
            ..
        } = e.kind
        {
            for (mut a, _, _) in &mut actors {
                let s = &squads[a.squad];
                if s.setup.id == squad && a.index == soldier as usize {
                    a.recoil = 1.;
                }
                if hit
                    && s.setup.id == target
                    && s.soldiers[a.index].pos.distance(to) < s.setup.stats.radius + 0.45
                {
                    a.flash = 1.;
                }
            }
        }
    }
    for (mut a, mut t, mut visibility) in &mut actors {
        let s = &squads[a.squad];
        let soldier = &s.soldiers[a.index];
        let walker = s.setup.kind.is_vehicle();
        let live = soldier.health > 0.;
        a.footfall = None;
        let hidden = session.battle.in_reserve(s.setup.id)
            || (s.carrier.is_some() && live)
            || s.exit == Some(sim::Exit::Recovered);
        visibility.set_if_neq(if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        // Preserve interpolated roots at display rate, but pose tiny distant limbs at 30 Hz.
        let distant = t.translation.distance_squared(camera.translation()) > 62. * 62.;
        let clock = time.elapsed_secs() * 30. + a.index as f32 * 0.68;
        a.animate_now =
            !distant || clock.floor() != (clock - 30. * time.delta_secs()).floor() || !live;
        if hidden || a.fall >= 1. {
            continue;
        }
        let before = a.gait.sin();
        let stride = if live
            && s.exit.is_none()
            && !a.disabled
            && (a.rollout.is_some() || soldier.pos.distance(soldier.prev_pos) > 0.001)
            && session.battle.outcome().is_none()
        {
            1.
        } else {
            0.
        };
        a.stride += (stride - a.stride) * (1. - (-19. * dt).exp());
        // Snap the damping tail to rest so stationary descendants stop re-extracting.
        if a.stride < 0.002 {
            a.stride = 0.;
        }
        // Shorter, quicker steps under fire, with a damped transition into a low brace.
        let pressure = if !walker && live && s.exit.is_none() {
            s.suppression.clamp(0., 1.)
        } else {
            0.
        };
        a.pressure += (pressure - a.pressure) * (1. - (-8. * dt).exp());
        let pace = if walker {
            4.5
        } else {
            let speed = soldier.pos.distance(soldier.prev_pos) * sim::TICKS_PER_SECOND as f32;
            (6. + speed * 1.65 + 1.7 * a.pressure).min(15.)
        };
        a.gait += dt * pace;
        a.idle += dt * 2.35;

        a.flash = (a.flash - dt * 7.).max(0.);
        a.recoil = (a.recoil - dt * 5.).max(0.);
        if !live {
            a.fall = (a.fall + dt * 1.9).min(1.);
        }
        let p = if s.exit.is_some() {
            soldier.pos
        } else {
            soldier.prev_pos + (soldier.pos - soldier.prev_pos) * session.alpha
        };
        if live && s.setup.kind == UnitKind::Carrier {
            a.travel += t.translation.distance(world(p, 0.));
        }
        let mut position = world(p, 0.);
        if let Some((tick, start)) = a.rollout {
            let age = (session.battle.tick().saturating_sub(tick) as f32 + session.alpha)
                / sim::TICKS_PER_SECOND as f32;
            let u = (age / (0.72 + (a.index % 4) as f32 * 0.06)).min(1.);
            if u < 1. && live && s.exit.is_none() {
                let along = u * u * (3. - 2. * u);
                position = start.lerp(position, along);
                position.y += 0.18 * (u * std::f32::consts::PI).sin();
            } else {
                a.rollout = None;
            }
        }
        let yaw = soldier.facing.x.atan2(soldier.facing.y);
        let facing = Quat::from_rotation_y(yaw);
        if (s.setup.kind == UnitKind::Walker || a.tank)
            && a.stride > 0.5
            && before * a.gait.sin() < 0.
        {
            let offset = if a.tank {
                Vec3::new(before.signum() * 1.6, 0., -2.35)
            } else {
                Vec3::new(before.signum() * 1.25, 0., 0.74)
            };
            a.footfall = Some(world(p, 0.07) + facing * offset);
        }
        let mut aim = Vec2::ZERO;
        if a.disabled || s.exit == Some(sim::Exit::Surrendered) {
            aim.y = if a.disabled { 0.57 } else { 0.43 };
        } else if let Some(target) = s
            .decision
            .and_then(|d| d.target)
            .and_then(|id| session.battle.squad(id))
        {
            let vector = target.centre() - p;
            let delta = vector.x.atan2(vector.y) - yaw;
            aim.x = delta.sin().atan2(delta.cos()).clamp(-0.88, 0.88);
            let rise: f32 = if target.setup.kind.is_vehicle() {
                3.4
            } else {
                1.35
            };
            let barrel = if walker { 3.4 } else { 1.35 };
            aim.y = (barrel - rise).atan2(vector.length()).clamp(-0.24, 0.24);
        }
        let rate = if a.disabled { 3. } else { 12. };
        a.aim = a.aim.lerp(aim, 1. - (-rate * dt).exp());
        // Independent, deterministic directions keep a collapsed formation from falling in lockstep.
        let side = ((a.index + 3 * a.squad) as f32 * 2.4).sin() * 1.12;
        // Low chassis buckle in place; a tall walker pitches forward. Leave the
        // actual machine on the field as a scorched, unlit wreck until battle exit.
        let (angle, lift) = match s.setup.kind {
            _ if a.tank => (0.18, -0.46),
            UnitKind::Walker => (1.28, 0.48),
            UnitKind::Carrier | UnitKind::Siege => (0.32, -0.32),
            _ => (-1.54, 0.33),
        };
        let fall = Quat::from_rotation_y(side)
            * Quat::from_rotation_x(angle * a.fall * a.fall)
            * Quat::from_rotation_y(-side);
        let pose = Transform {
            translation: position + Vec3::Y * (a.fall * lift),
            rotation: facing * fall,
            scale: t.scale,
        };
        t.set_if_neq(pose);
    }
}

pub(super) fn animate(
    session: Res<BattleSession>,
    art: Res<Palette>,
    actors: Query<&Actor>,
    mut joints: Query<(&Joint, &mut Transform)>,
    mut finishes: Query<(&Finish, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let squads = session.battle.squads();
    for (joint, mut t) in &mut joints {
        let Ok(a) = actors.get(joint.actor) else {
            continue;
        };
        if !a.animate_now {
            continue;
        }
        let swing = a.stride * a.gait.sin();
        let kind = squads[a.squad].setup.kind;
        let walker = kind.is_vehicle();
        let breath = if a.stride < 0.08 && a.fall == 0. && !a.disabled {
            a.idle.sin()
        } else {
            0.
        };
        let mut pose = joint.rest;
        let pitch = match joint.part {
            Part::Wheel(radius) => a.travel / radius,
            Part::Pad(phase) => {
                pose.translation.y += phase * 0.05 * a.idle.sin();
                phase * swing * 0.05
            }
            Part::Float => {
                pose.rotate_local_z(0.06 * breath + 0.09 * swing);
                0.14 * a.stride * a.gait.cos()
            }
            Part::Hip(sign) if !walker => {
                let step = swing * sign;
                pose.translation.y += 0.085 * (a.stride * a.gait.cos() * sign).max(0.);
                step * (0.52 - 0.13 * a.pressure) - 0.14 * a.pressure
            }
            Part::Hip(sign) => swing * sign * 0.22,
            Part::Knee(sign) => (sign * swing).max(0.) * 0.36,
            Part::Body if a.tank => {
                // Heavy hulls settle on their suspension rather than taking steps.
                let kick = (a.recoil * std::f32::consts::PI).sin();
                pose.translation.y += 0.04 * swing - 0.15 * kick;
                pose.translation.z -= 0.16 * kick;
                pose.rotate_local_z(0.018 * swing + 0.06 * a.flash);
                0.022 * a.stride * a.gait.cos() - 0.048 * kick
            }
            Part::Body => {
                if kind == UnitKind::Carrier {
                    pose.rotate_local_z(0.017 * a.idle.sin());
                }
                pose.translation.y += swing.abs() * if walker { 0.12 } else { 0.046 };
                pose.translation.y += breath * 0.018;
                pose.rotate_local_z(0.13 * a.flash * (a.index as f32 * 1.4 + 1.).sin());
                if !walker {
                    pose.translation.y -= 0.12 * a.pressure;
                    pose.translation.z -= 0.046 * a.recoil;
                    pose.rotate_local_y(0.082 * swing);
                    pose.rotate_local_z(0.045 * a.stride * a.gait.cos());
                }
                a.stride * 0.06 - a.flash * 0.17 + 0.14 * a.pressure
            }
            Part::Turret => {
                pose.rotate_local_y(a.aim.x);
                0.
            }
            Part::Gun => {
                if !walker {
                    // Counter the stride so the muzzle stays trained on the target.
                    pose.rotate_local_y(a.aim.x * 0.6 - 0.068 * swing);
                    pose.rotate_local_x(-0.14 * a.pressure - 0.05 * a.stride);
                }
                // Siege crews stand right behind the breech. Slide along the authored
                // bore rather than driving a walker-sized stroke through the deck.
                let kick = if kind == UnitKind::Siege {
                    let angle: f32 = match squads[a.squad].setup.side {
                        _ if a.tank => std::f32::consts::FRAC_PI_4,
                        Side::League => 0.96,
                        Side::Synod => 0.87,
                    };
                    let stroke = if a.tank { 0.56 } else { 0.12 };
                    pose.translation -=
                        Vec3::new(0., angle.sin(), angle.cos()) * (stroke * a.recoil);
                    a.recoil * 0.045
                } else {
                    pose.translation.z -= a.recoil * if walker { 0.52 } else { 0.1 };
                    a.recoil * 0.15
                };
                let elevation = match (kind, squads[a.squad].setup.side) {
                    // Siege barrels are already elevated in the model.
                    (UnitKind::Siege, _) => -kick,
                    (UnitKind::Breacher, Side::League) => (a.aim.y - kick).clamp(-0.15, 0.15),
                    (UnitKind::Breacher, Side::Synod) => {
                        a.aim.y + (a.recoil * std::f32::consts::PI).sin() * 0.9
                    }
                    _ => a.aim.y - kick,
                };
                elevation + breath * 0.025
            }
        };
        pose.rotate_local_x(pitch);
        t.set_if_neq(pose);
    }
    for (finish, mut material) in &mut finishes {
        let actor = match *finish {
            Finish::Lamp(id) | Finish::Hull(id) => id,
        };
        let Ok(a) = actors.get(actor) else { continue };
        if matches!(finish, Finish::Hull(_)) && a.fall < 0.5 {
            continue;
        }
        let s = &squads[a.squad];
        let target = if matches!(finish, Finish::Hull(_)) {
            &art.charred
        } else if a.fall > 0. || a.disabled || s.routed || s.exit.is_some() {
            &art.dark
        } else if a.flash > 0. {
            &art.hot
        } else {
            art.glow(s.setup.side)
        };
        if material.0 != *target {
            material.0 = target.clone();
        }
    }
}
