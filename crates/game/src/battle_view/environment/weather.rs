//! A handful of animated particle sheets instead of an entity per drop.
use super::*;

pub(super) fn spawn(scene: &mut Scene) {
    let weather = scene.setting.weather;
    if matches!(weather, Weather::Still | Weather::Clear | Weather::Vacuum) {
        return;
    }
    let hot = weather == Weather::Cinders;
    let rain = matches!(weather, Weather::Rain | Weather::Drizzle);
    let tint = linear(scene.setting.sky[0]);
    let mut random = Noise(277);
    let mat = scene.mats.add(StandardMaterial {
        base_color: Color::WHITE.with_alpha(if rain { 0.25 } else { 0.47 }),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    for i in 0..if weather == Weather::Mist { 0 } else { 6 } {
        let mut batch = Batch::default();
        let phase = i as f32 * TAU / 6.;
        for k in 0..if weather == Weather::Rain { 840 } else { 320 } {
            let y = if weather.falling() {
                random.next() * 18.
            } else if weather == Weather::Wind {
                random.next() * 0.62
            } else {
                random.next().powi(3) * 5.
            };
            let x = (random.next() * 2. - 1.) * scene.half.x;
            let z = (random.next() * 2. - 1.) * scene.half.y;
            if weather == Weather::Salt && scene.setting.surface.height(x, z) > -0.58 {
                continue;
            }
            let p = Vec3::new(x, y, z);
            let w = if rain { 0.015 } else { 0.032 };
            let dir = Vec3::new(phase.sin(), 0., phase.cos()) * w;
            let tip = match weather {
                Weather::Rain => Vec3::new(-0.15, 0.64, 0.),
                Weather::Drizzle => Vec3::new(-0.05, 0.22, 0.),
                Weather::Wind => Vec3::new(1.35, 0.028, 0.),
                _ => Vec3::new(0.06, 0.052, 0.),
            };
            let light = if hot && k % 4 == 0 {
                Vec3::new(3.1, 0.94, 0.23)
            } else if hot || weather == Weather::Soot {
                Vec3::splat(0.08)
            } else {
                Vec3::splat(0.58)
            };
            let drop = [p - dir, p + dir, p + tip];
            batch.tri(drop, light);
            if weather.falling() {
                // Tile by one period so a reset never pops in front of the camera.
                let period = Vec3::new(-0.24, 1., 0.) * 18.;
                batch.tri(drop.map(|v| v + period), light);
            }
        }
        if !batch.vertices.is_empty() {
            let mesh = scene.meshes.add(batch.mesh());
            scene
                .instance(&mesh, &mat, Transform::default())
                .insert(Motion::Drift { phase, weather });
        }
    }
    if matches!(weather, Weather::Wind | Weather::Soot | Weather::Snow) {
        return;
    }
    // Feather the vertices of each bank into the distance fog. The hot variant
    // uses narrow, vertical fans of lit vapour that pulse above hot fissures.
    let mist = scene.mats.add(StandardMaterial {
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let mut fan = Batch::default();
    let c = if hot {
        linear(0xe6a078)
    } else {
        tint + Vec3::splat(0.19)
    };
    for i in 0..12 {
        let p = |j| {
            let a = j as f32 * TAU / 12.;
            Vec3::new(a.sin(), a.cos(), 0.)
        };
        fan.tri([Vec3::ZERO, p(i), p(i + 1)], c);
        let n = fan.colors.len();
        fan.colors[n - 3][3] = if rain { 0.19 } else { 0.115 };
        fan.colors[n - 2][3] = 0.;
        fan.colors[n - 1][3] = 0.;
    }
    let mesh = scene.meshes.add(fan.mesh());
    for i in 0..30 {
        let p = Vec3::new(
            (random.next() * 2. - 1.) * scene.half.x,
            random.next()
                * if weather == Weather::Drizzle {
                    0.45
                } else {
                    2.2
                },
            (random.next() * 2. - 1.) * scene.half.y,
        );
        let scale = if hot {
            Vec3::new(3., 5., 1.)
        } else {
            Vec3::new(
                19. + random.next() * 25.,
                if weather == Weather::Drizzle {
                    0.7
                } else {
                    2. + random.next() * 2.
                },
                1.,
            )
        };
        scene
            .instance(
                &mesh,
                &mist,
                Transform::from_translation(p)
                    .with_scale(scale)
                    .with_rotation(Quat::from_rotation_y(i as f32 * 2.4)),
            )
            .insert(Motion::Mist { origin: p, hot });
    }
}
