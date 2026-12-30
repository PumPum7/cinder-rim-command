//! Camera-centred vault, banded satellite and wind-sheared cloud banks.
use super::*;

fn direction(a: f32) -> Vec3 {
    Vec3::new(a.sin(), 0., a.cos())
}

/// Returns the shared sky and cloud materials, which the climate tints.
pub(super) fn spawn(scene: &mut Scene) -> (Handle<StandardMaterial>, Handle<StandardMaterial>) {
    let [fog, dusk, night, _, _] = scene.setting.sky.map(linear);
    let mut sky = Batch::default();
    let rings = [
        (-0.88, fog),
        (0., fog),
        (0.035, fog.lerp(dusk, 0.44)),
        (0.081, fog.lerp(dusk, 0.22)),
        (0.19, fog),
        (0.42, night),
        (1.6, night),
    ];
    for i in 0..48 {
        let a = direction(i as f32 * TAU / 48.);
        let b = direction((i + 1) as f32 * TAU / 48.);
        for pair in rings.windows(2) {
            let (lo, c) = pair[0];
            let (hi, d) = pair[1];
            let vertices = [
                a + Vec3::Y * lo,
                a + Vec3::Y * hi,
                b + Vec3::Y * lo,
                b + Vec3::Y * hi,
            ];
            for k in [0, 1, 2, 2, 1, 3] {
                sky.vertices.push((vertices[k] * 820.).to_array());
                sky.colors
                    .push(if k % 2 == 0 { c } else { d }.extend(1.).to_array());
            }
        }
    }
    // Phase is baked into the vertex light, so an airless moon never catches
    // the local battlefield sun or fades away in the distance fog.
    let centre = match scene.setting.weather {
        Weather::Salt => Vec3::new(0.17, 0.064, 1.),
        Weather::Rain => Vec3::new(0.31, 0.09, 1.),
        Weather::Drizzle => Vec3::new(0.06, 0.093, 1.),
        Weather::Cinders => Vec3::new(0.42, 0.105, 1.),
        Weather::Snow => Vec3::new(0.22, 0.2, 1.),
        _ => Vec3::new(0.36, 0.075, 1.),
    } * 522.;
    let axis = Quat::from_rotation_y(0.17) * Quat::from_rotation_z(-0.27);
    let mut moon = Sphere::new(1.).mesh().uv(56, 32);
    let colours = moon
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .iter()
        .map(|p| {
            let p = Vec3::from_array(*p);
            let sun = p.dot(Vec3::new(0.8, 0.5, -0.15)).max(0.);
            let bands = 0.8 + 0.12 * (p.y * 28.).sin() + 0.08 * (p.y * 57.).cos();
            let haze = 0.75 - 0.21 * p.y;
            (night * 0.68 + fog * haze + linear(0xffdac2) * sun * bands * 0.65)
                .extend(1.)
                .to_array()
        })
        .collect::<Vec<_>>();
    moon.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    let mat = scene.mats.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    let satellite = scene.meshes.add(moon);
    scene
        .instance(
            &satellite,
            &mat,
            Transform::from_translation(centre)
                .with_rotation(axis)
                .with_scale(Vec3::splat(
                    if scene.setting.landmark == "landmark_saltlick_moons" {
                        135.
                    } else {
                        28.
                    },
                )),
        )
        .insert(Motion::Vault(centre));
    for (r, width, power) in [
        (47., 4., 0.38),
        (53., 1., 0.77),
        (56., 8., 0.53),
        (67., 1.2, 0.64),
    ] {
        if !matches!(scene.setting.weather, Weather::Salt | Weather::Rain) {
            break;
        }
        for i in 0..72 {
            let at = |i: i32, r: f32| {
                centre + axis * Quat::from_rotation_x(0.16) * direction(i as f32 * TAU / 72.) * r
            };
            let c = fog.lerp(dusk, power) + Vec3::splat(0.04);
            let [a, b, d, e] = [
                at(i, r),
                at(i, r + width),
                at(i + 1, r),
                at(i + 1, r + width),
            ];
            sky.tri([a, b, d], c);
            sky.tri([d, b, e], c);
        }
    }
    let mesh = scene.meshes.add(sky.mesh());
    scene
        .instance(&mesh, &mat, Transform::default())
        .insert(Motion::Vault(Vec3::ZERO));
    let haze = scene.mats.add(StandardMaterial {
        base_color: Color::WHITE.with_alpha(0.52),
        ..front::vault_material(0.)
    });
    if matches!(scene.setting.weather, Weather::Vacuum | Weather::Still) {
        return (mat, haze);
    }
    let mut clouds = Batch::default();
    let mut rng = Noise(421);
    for _ in 0..95 {
        let d = direction(rng.next() * TAU);
        let at = d * 405. + Vec3::Y * (7. + rng.next() * 73.);
        let long = d.cross(Vec3::Y) * (9. + rng.next() * 63.);
        let short = Vec3::Y * (0.6 + rng.next() * 4.);
        let c = fog.lerp(night, rng.next() * 0.72);
        clouds.tri([at - long, at + short, at + long], c);
        clouds.tri(
            [at - long, at - short * 0.33, at + long],
            c.lerp(dusk, 0.35),
        );
    }
    let banks = scene.meshes.add(clouds.mesh());
    scene
        .instance(&banks, &haze, Transform::default())
        .insert(Motion::Cloud);
    (mat, haze)
}
