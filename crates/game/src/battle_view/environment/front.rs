//! The storm itself: a cloud bank that climbs the horizon, an overcast that
//! closes overhead, driven sheets on the field and distant lightning.
use super::climate::Climate;
use super::*;

/// Materials that the climate fades. All other weather is geometry.
#[derive(Component)]
pub(crate) struct Heavens {
    pub(super) climate: Climate,
    /// Dev only: start the battle this many seconds into its weather.
    pub(super) offset: f32,
    pub(super) fog_range: (f32, f32),
    pub(super) sun_height: f32,
    pub(super) sky: Handle<StandardMaterial>,
    pub(super) clouds: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    canopy: Handle<StandardMaterial>,
    bank: Handle<StandardMaterial>,
    gale: Handle<StandardMaterial>,
    bolt: Handle<StandardMaterial>,
    /// Last values written, so unchanged materials are not uploaded again.
    applied: [Vec4; 7],
}

impl Heavens {
    pub(super) fn paint(
        &mut self,
        mats: &mut Assets<StandardMaterial>,
        tint: Vec3,
        [glow, canopy, bank, gale, bolt]: [f32; 5],
    ) {
        let targets = [
            (&self.sky, tint.extend(1.)),
            (&self.clouds, tint.extend(0.52)),
            (&self.glow, tint.extend(glow)),
            (&self.canopy, tint.extend(canopy)),
            (&self.bank, tint.extend(bank)),
            (&self.gale, tint.extend(gale)),
            (&self.bolt, Vec3::ONE.extend(bolt)),
        ];
        for ((handle, want), old) in targets.into_iter().zip(&mut self.applied) {
            if (want - *old).abs().max_element() < 0.003 {
                continue;
            }
            if let Some(mut mat) = mats.get_mut(handle) {
                mat.base_color = Color::linear_rgba(want.x, want.y, want.z, want.w);
                *old = want;
            }
        }
    }
}

/// Everything centred on the camera sorts by the same distance. The bias puts
/// it behind the weather on the field, in a fixed order.
pub(super) fn vault_material(layer: f32) -> StandardMaterial {
    StandardMaterial {
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        alpha_mode: AlphaMode::Blend,
        base_color: Color::WHITE.with_alpha(0.),
        depth_bias: -1500. + layer * 100.,
        ..default()
    }
}

fn quad(batch: &mut Batch, p: [Vec3; 4], c: [Vec4; 4]) {
    for k in [0, 1, 2, 2, 1, 3] {
        batch.vertices.push(p[k].to_array());
        batch.colors.push(c[k].to_array());
    }
}

fn direction(a: f32) -> Vec3 {
    Vec3::new(a.sin(), 0., a.cos())
}

pub(super) fn spawn(
    scene: &mut Scene,
    sky: Handle<StandardMaterial>,
    clouds: Handle<StandardMaterial>,
) {
    let site = scene.setting;
    let fog = linear(site.sky[0]);
    let luma = fog.dot(Vec3::new(0.21, 0.72, 0.07));
    // One battlefield always gets the same weather, including on a restart.
    let seed = scene
        .objectives
        .iter()
        .fold(scene.half.x * 0.013, |n, o| {
            n + o.pos.x * 0.37 + o.pos.y * 0.73
        })
        .sin()
        .abs();
    let climate = Climate {
        weather: site.weather,
        seed,
        // At Highwater the bank stands up with the breach at 40 s and breaks
        // overhead with the high tide at 85 s.
        first: if scene.highwater {
            18.
        } else {
            45. + 30. * seed
        },
        length: scene.length.max(240.),
        // Airless moons keep their hard light. Below 40 the site is authored in
        // a permanent or very long dusk already.
        fixed_sun: site.weather == Weather::Vacuum || site.elevation < 40.,
        depth: (luma / 0.12).clamp(0.45, 1.),
    };
    #[cfg(feature = "dev")]
    let offset = std::env::var("CINDER_CLIMATE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.)
        .max(0.);
    #[cfg(not(feature = "dev"))]
    let offset = 0.;
    let [glow, canopy, bank, bolt] =
        [1., 2., 3., 4.].map(|layer| scene.mats.add(vault_material(layer)));
    let gale = scene.mats.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        alpha_mode: AlphaMode::Blend,
        base_color: Color::WHITE.with_alpha(0.),
        ..default()
    });
    if !climate.fixed_sun {
        twilight(scene, &glow);
    }
    if site.weather.has_front() {
        overcast(scene, &canopy);
        shelf(scene, &bank);
        lightning(scene, &bolt);
        driven(scene, &gale);
    }
    scene.commands.spawn((
        Heavens {
            climate,
            offset,
            fog_range: site.fog_range(),
            sun_height: site.elevation,
            sky,
            clouds,
            glow,
            canopy,
            bank,
            gale,
            bolt,
            applied: [Vec4::splat(-1.); 7],
        },
        DespawnOnExit(Screen::Battle),
    ));
}

/// Low light pooled around the sun's azimuth, which faces +Z before rotation.
fn twilight(scene: &mut Scene, mat: &Handle<StandardMaterial>) {
    let dusk = linear(scene.setting.sky[1]);
    let warm = dusk.lerp(linear(0xffa45c), 0.55);
    let mut batch = Batch::default();
    let rings = [(0.004, 0.), (0.035, 1.), (0.11, 0.55), (0.3, 0.)];
    const N: i32 = 18;
    for i in 0..N {
        let edge = |i: i32| {
            let a = (i as f32 / N as f32 * 2. - 1.) * 1.25;
            (direction(a), (a / 1.25 * TAU / 4.).cos().max(0.))
        };
        let ((a, fa), (b, fb)) = (edge(i), edge(i + 1));
        for pair in rings.windows(2) {
            let [(lo, p), (hi, q)] = [pair[0], pair[1]];
            quad(
                &mut batch,
                [(a, lo), (a, hi), (b, lo), (b, hi)].map(|(d, y)| (d + Vec3::Y * y) * 780.),
                [fa * p, fa * q, fb * p, fb * q].map(|v| warm.extend(v * 0.85)),
            );
        }
    }
    let mesh = scene.meshes.add(batch.mesh());
    scene
        .instance(&mesh, mat, Transform::default())
        .insert((Motion::Twilight, Visibility::Hidden));
}

fn mass(site: &Setting) -> Vec3 {
    let [fog, _, night, _, _] = site.sky.map(linear);
    match site.weather {
        Weather::Dust | Weather::Wind | Weather::Salt => {
            linear(site.earth[2]).lerp(fog, 0.45) * 0.72
        }
        Weather::Snow | Weather::Mist => fog.lerp(Vec3::splat(0.62), 0.22),
        Weather::Cinders | Weather::Soot => night.lerp(fog, 0.18) * 0.62,
        _ => night.lerp(fog, 0.3) * 0.72,
    }
}

fn overcast(scene: &mut Scene, mat: &Handle<StandardMaterial>) {
    let c = mass(scene.setting);
    let fog = linear(scene.setting.sky[0]);
    let mut rng = Noise(611);
    let rings = [
        (0.05, 0.),
        (0.17, 0.5),
        (0.36, 0.86),
        (0.85, 0.94),
        (2.6, 0.94),
    ];
    const N: usize = 36;
    // Mottle each vertex once; both neighbouring quads then agree on it.
    let shade: Vec<f32> = (0..N * rings.len()).map(|_| rng.next()).collect();
    let mut batch = Batch::default();
    for i in 0..N {
        for (k, pair) in rings.windows(2).enumerate() {
            let point = |i: usize, ring: usize, (y, alpha): (f32, f32)| {
                let i = i % N;
                let shade = shade[i * rings.len() + ring];
                (
                    (direction(i as f32 * TAU / N as f32) + Vec3::Y * (y + shade * y * 0.2)) * 398.,
                    c.lerp(fog, shade * 0.42).extend(alpha),
                )
            };
            let v = [
                point(i, k, pair[0]),
                point(i, k + 1, pair[1]),
                point(i + 1, k, pair[0]),
                point(i + 1, k + 1, pair[1]),
            ];
            quad(&mut batch, v.map(|v| v.0), v.map(|v| v.1));
        }
    }
    let mesh = scene.meshes.add(batch.mesh());
    scene
        .instance(&mesh, mat, Transform::default())
        .insert((Motion::Canopy, Visibility::Hidden));
}

/// Three ragged tiers with a lit lip. Sand, snow and fog reach the ground as a
/// wall; rain hangs in slanted shafts below a raised base.
fn shelf(scene: &mut Scene, mat: &Handle<StandardMaterial>) {
    let site = scene.setting;
    let c = mass(site);
    let [fog, dusk, _, _, _] = site.sky.map(linear);
    let rain = site.weather.falling() && site.weather != Weather::Snow;
    let mut rng = Noise(233);
    let mut batch = Batch::default();
    const N: usize = 30;
    const SPAN: f32 = 1.35;
    for (tier, crest) in [1., 0.7, 0.42].into_iter().enumerate() {
        let radius = 408. - tier as f32 * 5.;
        let tone = c.lerp(fog, 0.1 + tier as f32 * 0.13);
        let lip = tone.lerp(dusk, 0.36);
        let columns: Vec<(Vec3, f32, f32)> = (0..=N)
            .map(|i| {
                let a = (i as f32 / N as f32 * 2. - 1.) * SPAN;
                let taper = (a / SPAN * TAU / 4.).cos().max(0.);
                let billow = 0.72 + 0.16 * (a * 9. + tier as f32 * 2.).sin() + 0.24 * rng.next();
                (
                    direction(a) * radius,
                    142. * crest * billow * taper.powf(0.45),
                    taper.sqrt(),
                )
            })
            .collect();
        let base = if rain { 0. } else { 0.85 };
        let bands = [
            (0., base, tone),
            (0.16, 0.93, lip),
            (0.27, 0.96, tone),
            (0.86, 0.96, tone.lerp(fog, 0.2)),
            (1., 0., lip),
        ];
        for pair in columns.windows(2) {
            for band in bands.windows(2) {
                let v = [
                    (pair[0], band[0]),
                    (pair[0], band[1]),
                    (pair[1], band[0]),
                    (pair[1], band[1]),
                ];
                quad(
                    &mut batch,
                    v.map(|((p, h, _), (y, _, _))| p + Vec3::Y * h * y),
                    v.map(|((_, _, fade), (_, alpha, c))| c.extend(alpha * fade)),
                );
            }
        }
    }
    if rain {
        for _ in 0..16 {
            let a = (rng.next() * 2. - 1.) * 1.;
            let at = direction(a) * 392.;
            let side = direction(a + TAU / 4.);
            let wide = side * (9. + rng.next() * 17.);
            let lean = side * (14. + rng.next() * 12.);
            let top = at + Vec3::Y * (17. + rng.next() * 9.);
            let shade = c.lerp(fog, 0.35);
            // Soft on both edges: two quads share the dense centre line.
            for wide in [wide, -wide] {
                quad(
                    &mut batch,
                    [top, top + wide, at + lean, at + lean + wide],
                    [0.55, 0., 0.22, 0.].map(|v| shade.extend(v)),
                );
            }
        }
    }
    let mesh = scene.meshes.add(batch.mesh());
    scene
        .instance(&mesh, mat, Transform::default())
        .insert((Motion::Bank, Visibility::Hidden));
}

fn lightning(scene: &mut Scene, mat: &Handle<StandardMaterial>) {
    let core = match scene.setting.weather {
        Weather::Cinders | Weather::Soot => Vec3::new(6., 2.7, 1.1),
        _ => Vec3::new(3.6, 4.4, 6.2),
    };
    for shape in 0..3 {
        let mut rng = Noise(901 + shape as u32 * 77);
        let mut batch = Batch::default();
        let mut limb = |mut at: Vec3, to: f32, steps: i32, width: f32, lean: f32| {
            let drop = (at.y - to) / steps as f32;
            let mut joints = vec![at];
            for i in 0..steps {
                let next = at + Vec3::new((rng.next() - 0.5) * 21. + lean, -drop, 0.);
                let w = width * (1. - 0.5 * i as f32 / steps as f32);
                for (w, alpha) in [(w * 7., 0.16), (w, 1.)] {
                    for side in [Vec3::X * w, Vec3::NEG_X * w] {
                        quad(
                            &mut batch,
                            [at, at + side, next, next + side],
                            [alpha, 0., alpha, 0.].map(|v| core.extend(v)),
                        );
                    }
                }
                at = next;
                joints.push(at);
            }
            joints
        };
        let trunk = limb(Vec3::new(0., 128., 385.), 1., 10, 1.7, 0.);
        limb(trunk[3], 38., 5, 0.9, 8.);
        limb(trunk[5], 16., 4, 0.8, -9.);
        let mesh = scene.meshes.add(batch.mesh());
        scene
            .instance(&mesh, mat, Transform::default())
            .insert((Motion::Bolt(shape), Visibility::Hidden));
    }
}

/// Fine streaks only: full-screen haze would hide the squads it passes over.
fn driven(scene: &mut Scene, mat: &Handle<StandardMaterial>) {
    let weather = scene.setting.weather;
    if weather == Weather::Mist {
        return;
    }
    let falls = weather.falling();
    let grit = linear(scene.setting.earth[2]);
    let hot = weather == Weather::Cinders;
    let (sheets, count) = if scene.low { (1, 320.) } else { (4, 430.) };
    // Larger fields get more streaks, within a fixed ceiling.
    let area = scene.half.x * scene.half.y;
    let count = (count * (area / 7000.).clamp(0.7, 2.)) as i32;
    let mut rng = Noise(157);
    for i in 0..sheets {
        let mut batch = Batch::default();
        for k in 0..count {
            let lift = rng.next();
            let p = Vec3::new(
                (rng.next() * 2. - 1.) * scene.half.x,
                if falls {
                    lift * 18.
                } else {
                    0.1 + lift * lift * 6.
                },
                (rng.next() * 2. - 1.) * scene.half.y,
            );
            let (tip, period) = if falls {
                let long = if weather == Weather::Snow { 0.12 } else { 0.85 };
                let back = Vec3::new(-SLANT, 1., 0.);
                (back * long, back * FALL)
            } else {
                (Vec3::new(-1.7, 0.05, 0.), Vec3::NEG_X * DRIVE)
            };
            let width = if matches!(weather, Weather::Rain | Weather::Drizzle) {
                0.017
            } else {
                0.034
            };
            // Alternate planes so some streaks face any camera angle.
            let across = if falls {
                direction(rng.next() * TAU)
            } else if k % 2 == 0 {
                Vec3::Y
            } else {
                Vec3::Z
            } * width;
            let light = match weather {
                Weather::Cinders if k % 4 == 0 => Vec3::new(3., 0.9, 0.22),
                Weather::Soot | Weather::Cinders => Vec3::splat(0.07),
                Weather::Dust | Weather::Wind => grit * 1.15,
                Weather::Snow => Vec3::splat(0.85),
                _ => Vec3::splat(0.62),
            };
            let streak = [p - across, p + across, p + tip];
            batch.tri(streak, light);
            batch.tri(streak.map(|v| v + period), light);
        }
        let mesh = scene.meshes.add(batch.mesh());
        let phase = i as f32 * if hot { 2.9 } else { 4.3 };
        scene
            .instance(&mesh, mat, Transform::default())
            .insert((Motion::Gale { phase, weather }, Visibility::Hidden));
    }
}

const FALL: f32 = 18.;
const DRIVE: f32 = 36.;
const SLANT: f32 = 0.5;

pub(super) fn gale(weather: Weather, phase: f32, wind: f32) -> Vec3 {
    let speed = match weather {
        Weather::Rain => 20.,
        Weather::Drizzle => 14.,
        Weather::Snow => 5.5,
        Weather::Soot => 4.5,
        Weather::Cinders => 10.,
        _ => 23.,
    };
    let run = wind * speed + phase;
    if weather.falling() {
        let y = run % FALL;
        Vec3::new(y * SLANT, -y, 0.)
    } else {
        Vec3::X * (run % DRIVE)
    }
}
