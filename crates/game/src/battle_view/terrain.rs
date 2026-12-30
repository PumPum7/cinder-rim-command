//! The terrain is cosmetic; all cover comes from simulated obstacles.
#[path = "environment/mod.rs"]
mod environment;
use super::{BattleSession, Palette, model, world};
use crate::{Screen, session::SimEvent};
use bevy::{gltf::GltfMaterialName, world_serialization::WorldInstanceReady};
use bevy::{light::CascadeShadowConfigBuilder, prelude::*};
pub(crate) use environment::FieldKit;
pub(super) use environment::animate;

#[derive(Component)]
pub(super) struct Objective(usize);

// Every tile of a disc shares the original obstacle index.
#[derive(Component, Clone, Copy)]
pub(super) struct CoverTile(usize);

/// A yard has one removable root. Keep machinery inside the blocking disc
/// and cap the tower height so the largest plots don't hide entire formations.
fn yard(
    commands: &mut Commands,
    assets: &AssetServer,
    art: &Palette,
    tile: CoverTile,
    pose: Transform,
    r: f32,
    builder: Option<sim::Side>,
) {
    commands
        .spawn((
            tile,
            pose,
            Visibility::default(),
            DespawnOnExit(Screen::Battle),
        ))
        .with_children(|parts| {
            parts.spawn((
                Mesh3d(art.drum.clone()),
                MeshMaterial3d(art.dark.clone()),
                Transform::from_scale(Vec3::new(r * 1.97, 0.24, r * 1.97)),
            ));
            if let Some(side) = builder {
                let name = match side {
                    sim::Side::League => "league_outpost",
                    sim::Side::Synod => "synod_outpost",
                };
                if let Some(scene) = model(assets, name) {
                    parts.spawn((
                        scene,
                        Transform::from_xyz(0., 0.1, 0.)
                            .with_scale(Vec3::splat((r * 0.94).min(4.6))),
                    ));
                    return;
                }
            }
            // Offsets and horizontal scales are fractions of the plot radius.
            let mut add = |name, offset: Vec3, width: f32, height: f32| {
                if let Some(scene) = model(assets, name) {
                    parts.spawn((
                        scene,
                        Transform::from_translation(offset * r + Vec3::Y * 0.1)
                            .with_scale(Vec3::new(width * r, height, width * r)),
                    ));
                }
            };
            match tile.0 % 3 {
                0 => {
                    let scale = (0.36 * r).min(1.62);
                    add("prop_gantry", Vec3::ZERO, 0.36, scale);
                    add("prop_fuel_tank", Vec3::ZERO, 0.29, scale * 0.87);
                }
                1 => {
                    for i in 0..3 {
                        let angle = std::f32::consts::TAU * i as f32 / 3.;
                        let offset = Vec3::new(angle.sin(), 0., angle.cos()) * 0.53;
                        let height = (r * (0.58 - 0.09 * i as f32)).clamp(1., 2.5);
                        add("prop_fuel_tank", offset, 0.41, height);
                    }
                }
                _ => {
                    add(
                        "prop_shed",
                        Vec3::Z * 0.15,
                        0.31,
                        (r * 0.46).clamp(1., 2.15),
                    );
                    add(
                        "prop_pylon",
                        Vec3::NEG_Z * 0.66,
                        0.27,
                        (r * 0.35).clamp(1., 1.9),
                    );
                }
            }
        });
}

pub(super) fn spawn(
    mut commands: Commands,
    session: Res<BattleSession>,
    campaign: Option<Res<crate::galaxy::InCampaign>>,
    assets: Res<AssetServer>,
    art: Res<Palette>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let terrain = session.battle.terrain();
    let kind = campaign.as_ref().map(|site| site.ground());
    let name = campaign.as_ref().map(|site| site.world_name());
    // The standalone engagement has its own shore; campaign fields keep theirs.
    let name = name.or(session.battle.highwater().then_some("highwater"));
    #[cfg(feature = "dev")]
    let preview = std::env::var("CINDER_WORLD").ok();
    #[cfg(feature = "dev")]
    let name = preview.as_deref().filter(|_| campaign.is_none()).or(name);
    #[cfg(feature = "dev")]
    let kind = kind.or_else(environment::preview);
    let setting = environment::Setting::for_world(kind, name.unwrap_or_default());
    let low = std::env::var("CINDER_LOW").is_ok_and(|v| v == "1");
    commands.spawn((
        DirectionalLight {
            color: environment::color(setting.sky[4]),
            illuminance: 9500.,
            shadow_maps_enabled: !low && setting.casts_shadows(),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 48.,
            maximum_distance: 290.,
            ..default()
        }
        .build(),
        Transform::from_xyz(90., setting.elevation, -31.).looking_at(Vec3::ZERO, Vec3::Y),
        environment::Motion::Sun,
        DespawnOnExit(Screen::Battle),
    ));
    environment::Scene {
        assets: &assets,
        commands: &mut commands,
        meshes: &mut meshes,
        mats: &mut mats,
        half: terrain.half_size,
        objectives: session.battle.objectives(),
        low,
        length: session.time_limit_seconds as f32,
        highwater: session.battle.highwater(),
        setting: &setting,
    }
    .spawn();
    let mut stone = Sphere::new(1.).mesh().ico(0).unwrap();
    stone.duplicate_vertices();
    stone.compute_flat_normals();
    let rock = meshes.add(stone);
    let basalt = mats.add(StandardMaterial {
        base_color: Color::srgb(0.21, 0.23, 0.28),
        perceptual_roughness: 0.95,
        ..default()
    });
    // Towers outlive changes of government. Keep their architecture on return visits.
    let origin = name.and_then(|name| {
        campaign::content::worlds()
            .into_iter()
            .find(|w| w.name == name)
            .and_then(|w| w.owner)
    });
    let plots: Vec<_> = (0..terrain.obstacles.len())
        .filter(|&i| session.battle.is_structure(i))
        .collect();
    for (i, o) in terrain.obstacles.iter().enumerate() {
        let structure = session.battle.is_structure(i);
        if session.battle.cover_destroyed(i) {
            let radius = session.original_terrain().obstacles[i].radius;
            rubble(&mut commands, &assets, &art, o.pos, radius, structure);
            continue;
        }
        let r = o.radius;
        if r <= 0. {
            continue;
        }
        let tile = CoverTile(i);
        let yaw = i as f32 * 2.35;
        if structure {
            let pose = Transform::from_translation(world(o.pos, 0.))
                .with_rotation(Quat::from_rotation_y(yaw));
            let builder = if campaign.is_none() && session.battle.highwater() && i < 2 {
                Some(if o.pos.y < 0. {
                    sim::Side::League
                } else {
                    sim::Side::Synod
                })
            } else {
                origin.filter(|_| plots.first() == Some(&i))
            };
            yard(&mut commands, &assets, &art, tile, pose, r, builder);
            continue;
        }
        // Keep surviving wall tiles facing the same way after a neighbour
        // becomes rubble, including on the next visit to this battlefield.
        let adjacent = session.original_terrain().obstacles.iter().find(|other| {
            other.radius > 0.
                && other.pos != o.pos
                && other.tall == o.tall
                && other.pos.distance(o.pos) <= r + other.radius + 0.65
        });
        let (name, rotation) = if o.tall {
            if adjacent.is_some() {
                ("prop_fuel_tank", 0.)
            } else if session
                .battle
                .objectives()
                .iter()
                .any(|obj| obj.pos.distance(o.pos) < obj.radius * 2.0)
            {
                ("prop_gantry", yaw)
            } else {
                (setting.tall, yaw)
            }
        } else if let Some(neighbour) = adjacent {
            let delta = neighbour.pos - o.pos;
            let barrier = match kind {
                Some(campaign::WorldKind::Furnace) => "prop_pipe_run",
                // No faction lamps on terrain: the same cover changes hands.
                _ => "prop_wall",
            };
            (barrier, (-delta.y).atan2(delta.x))
        } else {
            (setting.low, yaw)
        };
        let pose = Transform::from_translation(world(o.pos, 0.))
            .with_rotation(Quat::from_rotation_y(rotation));
        // Match the art footprint to the simulation disc; use an existing
        // same-class mesh when an optional biome-specific asset is absent.
        let fallback = match name {
            "prop_sea_stack" => "prop_coral",
            "prop_dead_stack" => "prop_slag",
            "prop_ridge" => "prop_rock_tall",
            "prop_shed" => "prop_fuel_tank",
            "prop_wall" | "prop_pipe_run" => "prop_crates",
            _ if o.tall => "prop_rock_tall",
            _ => "prop_rock_low",
        };
        let scene = model(&assets, name)
            .map(|scene| (scene, name))
            .or_else(|| model(&assets, fallback).map(|scene| (scene, fallback)));
        if let Some((scene, shape)) = scene {
            // Keep each mesh in proportion. Tile large discs with smaller
            // instances so a wide crate pile never reads as a sight blocker.
            let (radius, max_scale) = match shape {
                "prop_shed" | "prop_gantry" => (2.5, 2.6),
                "prop_wall" | "prop_pipe_run" => (1.5, 1.45),
                _ if o.tall => (1., 2.55),
                _ => (1., 1.32),
            };
            let scale = (r / radius).min(max_scale);
            let inset = r - scale * radius;
            let count = if inset < 0.35 * scale * radius {
                1
            } else if inset < scale * radius {
                3
            } else {
                6
            };
            for j in 0..count {
                let offset = if count == 1 {
                    Vec3::ZERO
                } else {
                    let angle = rotation + std::f32::consts::TAU * j as f32 / count as f32;
                    Vec3::new(angle.sin(), 0., angle.cos()) * inset
                };
                commands.spawn((
                    tile,
                    scene.clone(),
                    Transform::from_translation(pose.translation + offset)
                        .with_rotation(pose.rotation)
                        .with_scale(Vec3::splat(scale)),
                    DespawnOnExit(Screen::Battle),
                ));
            }
        } else {
            commands
                .spawn((tile, pose, DespawnOnExit(Screen::Battle)))
                .insert(Visibility::default())
                .with_children(|parts| {
                    for (x, z, s) in [(0., 0., 1.), (-0.49, 0.37, 0.45), (0.5, -0.46, 0.55)] {
                        parts.spawn((
                            Mesh3d(rock.clone()),
                            MeshMaterial3d(basalt.clone()),
                            Transform::from_xyz(x * r, -0.06, z * r).with_scale(
                                Vec3::new(r, if o.tall { r * 1.67 } else { 1.1 }, r) * s,
                            ),
                        ));
                    }
                });
        }
    }
    let size = terrain.half_size;
    // Broken survey line around the orderable area.
    for sign in [-1., 1.] {
        for (length, offset, rotation) in [
            (size.x, Vec3::Z * size.y, Quat::IDENTITY),
            (
                size.y,
                Vec3::X * size.x,
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            ),
        ] {
            let count = (length / 5.).ceil() as i32;
            for i in -count..count {
                let p =
                    sign * offset + rotation * Vec3::X * (i as f32 + 0.5) * length / count as f32;
                commands.spawn((
                    bevy::light::NotShadowCaster,
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.neutral.clone()),
                    Transform::from_translation(p)
                        .with_scale(Vec3::new(2., 0.035, 0.13))
                        .with_rotation(rotation),
                    DespawnOnExit(Screen::Battle),
                ));
            }
        }
    }
    for (index, o) in session.battle.objectives().iter().enumerate() {
        commands.spawn((
            Objective(index),
            Mesh3d(art.ring.clone()),
            MeshMaterial3d(art.neutral.clone()),
            art.ring_at(o.pos, o.radius),
            DespawnOnExit(Screen::Battle),
        ));
        if let Some(scene) = model(&assets, "objective_marker") {
            commands
                .spawn((
                    scene,
                    Objective(index),
                    Transform::from_translation(world(o.pos, 0.)),
                    DespawnOnExit(Screen::Battle),
                ))
                .observe(bind_marker);
        } else {
            commands.spawn((
                Objective(index),
                Mesh3d(art.crystal.clone()),
                MeshMaterial3d(art.neutral.clone()),
                Transform::from_translation(world(o.pos, 2.))
                    .with_scale(Vec3::new(0.72, 1.8, 0.72)),
                DespawnOnExit(Screen::Battle),
            ));
        }
    }
}

pub(super) fn destroy_cover(
    mut commands: Commands,
    session: Res<BattleSession>,
    art: Res<Palette>,
    assets: Res<AssetServer>,
    mut events: MessageReader<SimEvent>,
    tiles: Query<(Entity, &CoverTile)>,
) {
    for SimEvent(event) in events.read() {
        let (pos, radius, structure) = match event.kind {
            sim::EventKind::CoverDestroyed { index, pos } => {
                let index = index as usize;
                if !session.battle.cover_destroyed(index) {
                    continue;
                }
                for (id, tile) in &tiles {
                    if tile.0 == index {
                        commands.entity(id).despawn();
                    }
                }
                (
                    pos,
                    session.original_terrain().obstacles[index].radius,
                    session.battle.is_structure(index),
                )
            }
            sim::EventKind::Casualty { squad, pos, .. } => {
                let Some(s) = session
                    .battle
                    .squad(squad)
                    .filter(|s| s.setup.kind.is_vehicle())
                else {
                    continue;
                };
                (pos, s.setup.stats.radius + 1., false)
            }
            _ => continue,
        };
        rubble(&mut commands, &assets, &art, pos, radius, structure);
    }
}

// Use identical debris for a live collapse and a later visit. Keep it flat:
// the sim now permits sight, movement and fire through the entire plot.
fn rubble(
    commands: &mut Commands,
    assets: &AssetServer,
    art: &Palette,
    pos: sim::Pos,
    radius: f32,
    structure: bool,
) {
    if radius <= 0. {
        return;
    }
    if structure && let Some(wreck) = model(assets, "prop_wreck") {
        let yaw = pos.x + pos.y * 0.37;
        let rotation = Quat::from_rotation_y(yaw);
        for sign in [-1., 1.] {
            commands.spawn((
                wreck.clone(),
                Transform::from_translation(
                    world(pos, -0.035) + rotation * Vec3::Z * sign * radius * 0.38,
                )
                .with_rotation(Quat::from_rotation_y(yaw + sign * 0.18))
                .with_scale(Vec3::new(radius * 0.5, 0.31, radius * 0.32)),
                DespawnOnExit(Screen::Battle),
            ));
        }
    }
    for i in 0..7 {
        let angle = pos.x + pos.y * 0.37 + i as f32 * 2.4;
        let (offset, scale) = if i == 0 {
            (Vec3::ZERO, Vec3::new(radius * 0.93, 0.035, radius * 0.78))
        } else {
            let offset =
                Vec3::new(angle.cos(), 0., angle.sin()) * radius * (0.25 + 0.08 * i as f32);
            (
                offset,
                Vec3::new(radius * 0.23, 0.09 + 0.035 * angle.sin(), radius * 0.11),
            )
        };
        commands.spawn((
            Mesh3d(if i == 0 {
                art.crystal.clone()
            } else {
                art.cube.clone()
            }),
            MeshMaterial3d(art.dark.clone()),
            Transform::from_translation(world(pos, 0.028) + offset)
                .with_rotation(Quat::from_rotation_y(angle * 1.8))
                .with_scale(scale),
            DespawnOnExit(Screen::Battle),
        ));
    }
}

#[derive(Component)]
pub(super) struct Rotor(f32);

fn bind_marker(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    objectives: Query<&Objective>,
    nodes: Query<(&Name, &Transform)>,
    materials: Query<&GltfMaterialName>,
) {
    let Ok(objective) = objectives.get(event.entity) else {
        return;
    };
    for id in children.iter_descendants(event.entity) {
        if let Ok((name, rest)) = nodes.get(id)
            && name.as_str() == "ring"
        {
            commands.entity(id).insert(Rotor(rest.translation.y));
        }
        if materials.get(id).is_ok_and(|name| name.ends_with("_glow")) {
            commands.entity(id).insert(Objective(objective.0));
        }
    }
}

pub(super) fn mark(
    session: Res<BattleSession>,
    art: Res<Palette>,
    mut markers: Query<(&Objective, &mut MeshMaterial3d<StandardMaterial>)>,
    mut rotors: Query<(&Rotor, &mut Transform)>,
) {
    let phase = (session.battle.tick() as f32 + session.alpha) / sim::TICKS_PER_SECOND as f32;
    for (rotor, mut t) in &mut rotors {
        t.translation.y = rotor.0 + 0.17 * (phase * 2.).sin();
        t.rotation = Quat::from_rotation_y(phase * 0.85);
    }
    for (o, mut mat) in &mut markers {
        let owner = session.battle.objectives()[o.0].owner;
        let colour = owner.map_or(&art.neutral, |side| art.glow(side));
        if mat.0 != *colour {
            mat.0 = colour.clone();
        }
    }
}
