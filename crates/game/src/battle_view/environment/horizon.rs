//! Silhouettes outside both the playfield and its surrounding escarpment.
use super::super::Palette;
use super::*;
use bevy::{gltf::GltfMaterialName, world_serialization::WorldInstanceReady};

// The source models use their builders' lamp colours. Reserve those for
// live sides in battle, without changing shared GLB material assets.
fn neutral_lamps(
    event: On<WorldInstanceReady>,
    children: Query<&Children>,
    mut materials: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>)>,
    art: Res<Palette>,
) {
    for id in children.iter_descendants(event.entity) {
        if let Ok((name, mut material)) = materials.get_mut(id)
            && (name.ends_with("league_glow") || name.ends_with("synod_glow"))
        {
            material.0 = art.neutral.clone();
        }
    }
}

pub(super) fn spawn(scene: &mut Scene) {
    // Opening camera looks toward +Z. One grounding shelf on that side stays
    // level before the distant folds begin. No duplicate monuments on lanes.
    let site = scene.setting;
    if !site.landmark.is_empty()
        && let Some(model) = super::super::model(scene.assets, site.landmark)
    {
        scene
            .commands
            .spawn((
                model,
                Transform::from_xyz(scene.half.x * 0.24, -0.035, scene.half.y + 30.)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                DespawnOnExit(Screen::Battle),
            ))
            .observe(neutral_lamps);
    }
    if site.weather == Weather::Vacuum {
        return;
    }
    let mut random = Noise(77);
    let steel = scene.mats.add(StandardMaterial {
        base_color: color(scene.setting.earth[3]),
        perceptual_roughness: 0.87,
        ..default()
    });
    let lamp = scene.mats.add(StandardMaterial {
        unlit: true,
        base_color: if site.surface == Surface::Scrap {
            Color::linear_rgb(2.5, 2.5, 2.5)
        } else {
            Color::linear_rgb(2.4, 1.9, 1.3)
        },
        ..default()
    });
    let cube = scene.meshes.add(Cuboid::default());
    let drum = scene
        .meshes
        .add(Cylinder::new(0.5, 1.).mesh().resolution(10));
    let furnace = matches!(site.surface, Surface::Caldera | Surface::Ribs);
    let seawall = matches!(
        site.surface,
        Surface::Flats | Surface::Marsh | Surface::Lagoon | Surface::Crust
    );
    for i in 1..8 {
        let angle = i as f32 * TAU / 8. - 0.16;
        let yaw = Quat::from_rotation_y(angle);
        let centre = yaw * Vec3::Z * (scene.half.x.max(scene.half.y) + 101. + random.next() * 36.);
        let at = |x, y, z| {
            Transform::from_translation(centre + yaw * Vec3::new(x, y, z)).with_rotation(yaw)
        };
        if seawall {
            for y in [10., 13.] {
                scene.instance(
                    &cube,
                    &steel,
                    at(0., y, 0.).with_scale(Vec3::new(86., 1.4, 4.)),
                );
            }
        }
        for j in -2..=2 {
            let x = j as f32 * 20.;
            let h = if site.surface == Surface::Scrap {
                4. + random.next() * 8.
            } else if furnace {
                20. + random.next() * 21.
            } else if seawall {
                15. + random.next() * 5.
            } else {
                10. + random.next() * 17.
            };
            let width = if furnace {
                7.
            } else if seawall {
                5.
            } else {
                15.
            };
            let core = if seawall { &drum } else { &cube };
            scene.instance(
                core,
                &steel,
                at(x, h * 0.5, 0.).with_scale(Vec3::new(width, h, width)),
            );
            let cap = at(x, h, 0.).with_scale(Vec3::new(width + 2., 2., width + 2.));
            scene.instance(core, &steel, cap);
            if furnace {
                scene.instance(
                    &drum,
                    &steel,
                    at(x + 2., h + 3., 0.).with_scale(Vec3::new(4., 8., 4.)),
                );
                scene.instance(
                    &drum,
                    &lamp,
                    at(x + 2., h + 6., 0.).with_scale(Vec3::new(4.2, 0.65, 4.2)),
                );
            }
            if !furnace && !seawall && site.surface != Surface::Scrap {
                for level in [0.6, 0.8] {
                    scene.instance(
                        &cube,
                        &steel,
                        at(x, h * level, 0.).with_scale(Vec3::new(width + 1., 1., width + 1.)),
                    );
                    scene.instance(
                        &cube,
                        &lamp,
                        at(x + 2., h * level - 1., -width * 0.5)
                            .with_scale(Vec3::new(4., 0.55, 0.4)),
                    );
                }
            }
            if site.surface == Surface::Scrap {
                // A few white cutting arcs on the distant heaps, not tower lights.
                if site.weather == Weather::Rain && j % 2 == 0 {
                    scene
                        .instance(&drum, &lamp, at(x, h + 1., 0.))
                        .insert(Motion::Blink(angle + x));
                }
                continue;
            }
            if j == 0 && site.weather != Weather::Still {
                scene.instance(
                    &cube,
                    &steel,
                    at(x, h + 3., 0.).with_scale(Vec3::new(1.3, 9., 1.3)),
                );
                scene
                    .instance(&drum, &lamp, at(x, h + 8., 0.))
                    .insert(Motion::Blink(angle));
                // Slow turning slotted tidal regulator / foundry wind vane.
                for offset in [0., TAU * 0.25] {
                    scene
                        .instance(
                            &cube,
                            &steel,
                            at(x, h + 4., 0.).with_scale(Vec3::new(15., 0.6, 1.5)),
                        )
                        .insert(Motion::Turn(angle + offset));
                }
            }
        }
    }
}

/// The only free-standing accents inside the playable field are ankle-high kelp.
pub(super) fn accents(scene: &mut Scene) {
    let (name, count) = match scene.setting.surface {
        Surface::Marsh => ("prop_kelp", 32),
        Surface::Pit | Surface::Pans => ("prop_arch", 8),
        Surface::Paving | Surface::Deck => ("prop_pylon", 16),
        Surface::Scrap => ("prop_wreck", 24),
        _ => return,
    };
    let Some(asset) = super::super::model(scene.assets, name) else {
        return;
    };
    let mut random = Noise(534);
    for i in 0..count {
        let yaw = Quat::from_rotation_y(i as f32 * TAU / count as f32);
        let (p, scale) = if name == "prop_kelp" {
            let x = (random.next() * 2. - 1.) * scene.half.x;
            let z = (random.next() * 2. - 1.) * scene.half.y;
            if scene.setting.surface.height(x, z) > -0.18 {
                continue;
            }
            (Vec3::new(x, -0.025, z), 0.7)
        } else {
            let arm = yaw * Vec3::Z;
            if arm.z > 0.8 {
                continue;
            }
            let boundary = (scene.half.x / arm.x.abs()).min(scene.half.y / arm.z.abs());
            (
                arm * (boundary + 18.),
                if name == "prop_arch" { 2.1 } else { 1. },
            )
        };
        scene.commands.spawn((
            asset.clone(),
            Transform::from_translation(p)
                .with_scale(Vec3::splat(scale))
                .with_rotation(yaw),
            DespawnOnExit(Screen::Battle),
        ));
    }
}
