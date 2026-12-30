//! The playable surface has only 2 cm of relief. Cut triangles on the waterline
//! and on both edges of the salt shelf rather than tinting a whole triangle.
use super::*;

impl Surface {
    fn wet(self) -> bool {
        matches!(
            self,
            Self::Flats | Self::Pans | Self::Lagoon | Self::Crust | Self::Marsh | Self::Scrap
        )
    }

    fn tide(self) -> f32 {
        match self {
            Self::Flats | Self::Marsh => -0.12,
            Self::Lagoon | Self::Crust => -0.3,
            Self::Pans => -0.61,
            Self::Paving | Self::Deck => -1.26,
            Self::Ribs | Self::Caldera | Self::Pit => -0.48,
            _ => -0.86,
        }
    }

    // Only the colour field uses these contours; final playable relief stays
    // below y=0. The caldera and pit have different radial spacing and pitch.
    pub(super) fn height(self, x: f32, z: f32) -> f32 {
        let grain = silt(x, z);
        match self {
            Self::Pans => grain,
            Self::Flats => silt(x * 0.53, z * 1.38),
            Self::Scrap => silt(x * 1.52, z * 1.45),
            Self::Ribs => (z * 0.46 + x * 0.08 + grain * 0.4).sin() + grain * 0.27,
            Self::Caldera => (x.hypot(z) * 0.27 + grain * 0.64).cos() + grain * 0.26,
            Self::Pit => (x.hypot(z) * 0.19 + z.atan2(x)).cos() + grain * 0.2,
            Self::Crust => (grain * 1.8 + z * 0.13).sin() + grain * 0.33,
            Self::Lagoon => ((x.rem_euclid(68.) - 34.).hypot(z.rem_euclid(68.) - 34.) * 0.12
                + grain * 0.3)
                .sin(),
            Self::Marsh => silt(x * 1.7, z * 0.62),
            Self::Heath => silt(x * 0.7, z * 0.8),
            Self::Paving | Self::Deck => grain * 0.22,
        }
    }
}

fn silt(x: f32, z: f32) -> f32 {
    (x * 0.095 + (z * 0.056).sin() * 1.8 + z * 0.04).sin()
        + 0.46 * (z * 0.15 + x * 0.054).cos()
        + 0.18 * (x * 0.31 - z * 0.25).sin()
        + 0.11 * (z * 0.47 + x * 0.22).cos()
}

// Clip to a horizontal stratum, retaining cyclic winding.
fn clip(points: &[Vec3], level: f32, below: bool) -> Vec<Vec3> {
    let mut out = Vec::with_capacity(5);
    let mut a = *points.last().unwrap();
    for &b in points {
        if (a.y < level) != (b.y < level) {
            out.push(a.lerp(b, (level - a.y) / (b.y - a.y)));
        }
        if (b.y < level) == below {
            out.push(b);
        }
        a = b;
    }
    out
}

fn surface(scene: &mut Scene, tide: f32, rng: &mut Noise) {
    let [base, pan, edge, rock, _] = scene.setting.earth.map(linear);
    let surface = scene.setting.surface;
    let wet = surface.wet();
    let mut dry = Batch::default();
    let mut water = Batch::default();
    let half = scene.half;
    let mut prev = Vec::new();
    // Much coarser folds in the distance, where the geology is only silhouette.
    let step = if scene.low { 6. } else { 3.8 };
    let axis = |v: f32, h: f32| {
        let d = v * step;
        d + d.signum() * (d.abs() - h - 15.).max(0.) * 2.7
    };
    let n = ((half.x.max(half.y) + 91.) / step).ceil() as i32;
    for row in -n..=n {
        let mut line = Vec::new();
        for col in -n..=n {
            let x = axis(col as f32 + rng.next() * 0.72, half.x);
            let z = axis(row as f32 + rng.next() * 0.72, half.y);
            let margin = (x.abs() - half.x).max(z.abs() - half.y);
            // The deepest landmark projects 24 m from its origin. Hold
            // the north shelf level under the complete model, including
            // coarser triangles at low detail.
            let shelf = if z > half.y && (x - half.x * 0.24).abs() < 60. {
                80.
            } else {
                24.
            };
            let fold = (margin - shelf).clamp(0., 85.)
                * (0.045 + rng.next() * 0.058 + 0.033 * (x * 0.06 + z * 0.08).sin());
            line.push(Vec3::new(x, surface.height(x, z) + fold * 100., z));
        }
        for (a, b) in line.windows(2).zip(prev.windows(2)) {
            for tri in [[b[0], a[0], b[1]], [b[1], a[0], a[1]]] {
                let min = tri.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                let max = tri.iter().map(|p| p.y).fold(f32::MIN, f32::max);
                let relief = |mut p: Vec3| {
                    p.y = (p.y.max(tide) - 2.) * 0.01;
                    p
                };
                let shade = if matches!(surface, Surface::Paving | Surface::Deck) {
                    0.91 + rng.next() * 0.07
                } else {
                    0.70 + rng.next() * 0.32
                };
                if max > 3. {
                    let points = tri.map(relief);
                    let slope = (points[1] - points[0])
                        .cross(points[2] - points[0])
                        .normalize()
                        .y;
                    dry.tri(points, rock.lerp(base, slope.powi(5) * 0.83) * shade);
                    continue;
                }
                let rim = tide + 0.062;
                let crust = if scene.setting.weather == Weather::Salt {
                    // Cool silt in hollows, steel-grey deposits and violet shale on
                    // the high ground. Long coherent seams run across many facets.
                    let p = (tri[0] + tri[1] + tri[2]) / 3.;
                    let grain = (p.x * 0.26 + p.z * 0.39 + 2.4 * (p.z * 0.14).sin()).cos();
                    let hue = base.lerp(
                        if grain < 0. {
                            linear(0x584e75)
                        } else {
                            linear(0x505e71)
                        },
                        grain.abs() * 0.53,
                    );
                    let exposed = ((p.y - tide) * 0.82).clamp(0., 1.);
                    pan.lerp(hue, 0.18 + 0.82 * exposed) * 0.83
                } else {
                    base * (0.64 + (min + max) * 0.118)
                };
                if min > rim {
                    dry.tri(tri.map(relief), crust * shade);
                    continue;
                }
                let stratum = |points: &[Vec3], c: Vec3, batch: &mut Batch| {
                    for i in 2..points.len() {
                        batch.tri([points[0], points[i - 1], points[i]].map(relief), c * shade);
                    }
                };
                if min < tide {
                    stratum(
                        &clip(&tri, tide, true),
                        pan * (1. + 0.18 * min),
                        if wet { &mut water } else { &mut dry },
                    );
                }
                if max >= tide && min < rim {
                    stratum(
                        &clip(&clip(&tri, tide, false), rim, true),
                        edge * 0.51,
                        &mut dry,
                    );
                }
                if max >= rim {
                    stratum(&clip(&tri, rim, false), crust, &mut dry);
                }
            }
        }
        prev = line;
    }
    for (batch, roughness) in [(dry, 0.94), (water, 0.34)] {
        if batch.vertices.is_empty() {
            continue;
        }
        let mesh = scene.meshes.add(batch.mesh());
        let material = scene.mats.add(StandardMaterial {
            perceptual_roughness: roughness,
            ..default()
        });
        scene.instance(&mesh, &material, Transform::default());
    }
}

fn stroke(batch: &mut Batch, a: Vec3, b: Vec3, width: f32, c: Vec3) {
    let w = Vec3::Y.cross(b - a).normalize_or_zero() * width * 0.5;
    batch.tri([a - w, b - w, a + w], c);
    batch.tri([b - w, b + w, a + w], c);
}

// Paired dark seams and chalk lips branch across the old evaporation pans.
// This layer is baked into the same decal mesh as depot traffic.
fn salt_scales(batch: &mut Batch, half: sim::Pos, tide: f32, low: bool) {
    let mut rng = Noise(419);
    let chalk = linear(0x9caeb2);
    let ink = linear(0x071721);
    for _ in 0..if low { 450 } else { 1300 } {
        let mut p = Vec3::new(
            (rng.next() * 2. - 1.) * half.x,
            0.001,
            (rng.next() * 2. - 1.) * half.y,
        );
        let mut angle = rng.next() * TAU;
        let seam = silt(p.x, p.z);
        if seam < tide + 0.12 {
            continue;
        }
        let count = if seam < 0.2 { 5 } else { 2 };
        for _ in 0..count {
            angle += rng.next() * 1.8 - 0.9;
            let along = Vec3::new(angle.cos(), 0., angle.sin());
            let across = Vec3::Y.cross(along);
            let q = p + along * (0.32 + rng.next() * 0.9);
            if silt(q.x, q.z) < tide + 0.09 {
                break;
            }
            let width = 0.035 + rng.next() * 0.065;
            stroke(batch, p, q, width, ink);
            let lip = p + across * width;
            batch.tri(
                [lip, q + across * width, lip + across * width * 1.6],
                chalk * 0.63,
            );
            let tip = p - across * (0.17 + rng.next() * 0.34);
            batch.tri([p, tip, p + along * 0.09], ink);
            // Angular flakes fan out to one side of the frost heave.
            for i in 0..3 {
                let a = lip + along * rng.next() + across * rng.next() * 0.68;
                let r = 0.04 + rng.next() * 0.11;
                batch.tri(
                    [a, a + along * r * 1.7, a + across * r],
                    chalk * (0.32 + 0.18 * i as f32),
                );
            }
            p = q;
        }
    }
}

fn marks(scene: &mut Scene, tide: f32, rng: &mut Noise) {
    let mut batch = Batch::default();
    let mut hot = Batch::default();
    let half = scene.half;
    let surface = scene.setting.surface;
    let dark = Vec3::splat(0.009);
    let paved = matches!(surface, Surface::Paving | Surface::Deck);
    for _ in 0..if paved { 0 } else { 190 } {
        let mut a = Vec3::new(
            (rng.next() * 2. - 1.) * half.x,
            -0.0005,
            (rng.next() * 2. - 1.) * half.y,
        );
        let mut angle = rng.next() * TAU;
        let lit = scene.setting.weather == Weather::Cinders
            && rng.next() < 0.22
            && scene
                .objectives
                .iter()
                .all(|obj| obj.pos.distance(sim::Pos::new(a.x, a.z)) > obj.radius + 8.);
        for _ in 0..5 {
            angle += rng.next() * 1.55 - 0.77;
            let b = a + Vec3::new(angle.cos(), 0., angle.sin()) * (0.25 + rng.next() * 1.25);
            if lit {
                stroke(&mut hot, a, b, 0.085, linear(0xff6a1a) * 1.25);
            } else if surface.height(b.x, b.z) > tide + 0.2 {
                stroke(&mut batch, a, b, 0.028 + rng.next() * 0.062, dark);
            }
            a = b;
        }
    }
    if scene.setting.weather == Weather::Salt {
        salt_scales(&mut batch, half, tide, scene.low);
    }
    if !hot.vertices.is_empty() {
        let mesh = scene.meshes.add(hot.mesh());
        let mat = scene.mats.add(StandardMaterial {
            unlit: true,
            ..default()
        });
        scene.instance(&mesh, &mat, Transform::default());
    }
    if paved {
        // Precast pavers and faded loading-bay stripes.
        let spacing = if surface == Surface::Deck { 12. } else { 6. };
        let span = (half.x.max(half.y) / spacing).ceil() as i32;
        for i in -span..=span {
            let x = i as f32 * spacing;
            stroke(
                &mut batch,
                Vec3::new(x, 0., -half.y),
                Vec3::new(x, 0., half.y),
                0.075,
                dark,
            );
            stroke(
                &mut batch,
                Vec3::new(-half.x, 0., x),
                Vec3::new(half.x, 0., x),
                0.075,
                dark,
            );
            for curb in [-44., -12., 12., 44.] {
                let a = Vec3::new(curb, 0., x);
                stroke(
                    &mut batch,
                    a,
                    a + Vec3::Z * (spacing * 0.6),
                    0.21,
                    linear(scene.setting.earth[2]),
                );
            }
        }
    }
    // Old depot traffic, not routes. Double ruts with intermittent tread bars.
    if !paved {
        for (x, yaw) in [(-37., 0.19), (26., -0.35), (7., 1.4)] {
            let forward = Quat::from_rotation_y(yaw) * Vec3::Z;
            let across = forward.cross(Vec3::Y);
            for sign in [-1., 1.] {
                for i in -165..165 {
                    let d = i as f32 * 0.65;
                    let a = Vec3::new(x, 0., 0.)
                        + forward * d
                        + across * (sign * 1.14 + 3. * (d * 0.052).sin());
                    if surface.height(a.x, a.z) < tide + 0.11 || rng.next() < 0.09 {
                        continue;
                    }
                    stroke(&mut batch, a, a + forward * 0.67, 0.34, dark);
                    stroke(&mut batch, a - across * 0.24, a + across * 0.24, 0.17, dark);
                }
            }
        }
    }
    let mesh = scene.meshes.add(batch.mesh());
    let mat = scene.mats.add(StandardMaterial {
        alpha_mode: AlphaMode::Blend,
        base_color: Color::WHITE.with_alpha(0.36),
        ..default()
    });
    scene.instance(&mesh, &mat, Transform::default());
}

// Reuse a cluster rather than one entity per pebble or blade. The shared mesh
// and material handles let Bevy instance all the patches of either kind.
fn scatter(scene: &mut Scene, tide: f32, rng: &mut Noise) {
    let [base, _, _, rock, leaf] = scene.setting.earth.map(linear);
    let material = scene.mats.add(StandardMaterial {
        cull_mode: None,
        perceptual_roughness: 1.,
        ..default()
    });
    for grass in [true, false] {
        if grass && !matches!(scene.setting.surface, Surface::Marsh | Surface::Heath) {
            continue;
        }
        let mut clump = Batch::default();
        for i in 0..12 {
            let angle = i as f32 * 2.4;
            let dir = Vec3::new(angle.cos(), 0., angle.sin());
            let p = dir * rng.next() * if grass { 0.32 } else { 2.1 };
            let r = 0.08 + rng.next() * 0.18;
            let apex = p + Vec3::Y * r;
            if grass {
                let w = dir.cross(Vec3::Y) * 0.053;
                clump.tri(
                    [p - w, p + w, apex + dir * 0.17 + Vec3::Y * r],
                    leaf * (0.35 + rng.next()),
                );
            } else {
                let c = rock.lerp(base, rng.next());
                let sides = [dir, dir.cross(Vec3::Y), -dir, Vec3::Y.cross(dir)];
                for j in 0..4 {
                    clump.tri(
                        [
                            p + sides[j] * r,
                            p + sides[(j + 1) % 4] * r,
                            apex + dir * r * 0.4,
                        ],
                        c,
                    );
                }
            }
        }
        let mesh = scene.meshes.add(clump.mesh());
        for _ in 0..if scene.low { 65 } else { 165 } {
            let x = (rng.next() * 2. - 1.) * scene.half.x;
            let z = (rng.next() * 2. - 1.) * scene.half.y;
            let h = scene.setting.surface.height(x, z);
            if h < tide || (grass && h > tide + 0.48) {
                continue;
            }
            scene.instance(
                &mesh,
                &material,
                Transform::from_xyz(x, -0.025, z)
                    .with_scale(Vec3::splat(0.5 + rng.next() * 0.63))
                    .with_rotation(Quat::from_rotation_y(rng.next() * TAU)),
            );
        }
    }
}

pub(super) fn spawn(scene: &mut Scene) {
    let mut rng = Noise(125);
    let tide = scene.setting.surface.tide();
    surface(scene, tide, &mut rng);
    if !matches!(
        scene.setting.surface,
        Surface::Paving | Surface::Deck | Surface::Ribs
    ) {
        scatter(scene, tide, &mut rng);
    }
    marks(scene, tide, &mut rng);
    scars(scene);
    if !scene.low && scene.setting.surface.wet() && scene.setting.weather != Weather::Still {
        glints(scene, tide, &mut rng);
    }
}

fn glints(scene: &mut Scene, tide: f32, rng: &mut Noise) {
    // Broken strips pick up the sky colour. Many highlights per draw, moving
    // in counterphase so the far pan doesn't look like one sliding plate.
    let sheen = scene.mats.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        base_color: Color::WHITE.with_alpha(0.43),
        ..default()
    });
    for layer in 0..4 {
        let mut batch = Batch::default();
        for _ in 0..1900 {
            let x = (rng.next() * 2. - 1.) * scene.half.x;
            let z = (rng.next() * 2. - 1.) * scene.half.y;
            if scene.setting.surface.height(x, z) > tide - 0.18 {
                continue;
            }
            let a = Vec3::new(x, -0.019, z);
            let b = a + Vec3::new(0.3 + rng.next() * 2.2, 0., 0.07);
            let c = linear(scene.setting.sky[0]) * (0.85 + rng.next() * 2.8);
            stroke(&mut batch, a, b, 0.043 + rng.next() * 0.096, c);
            stroke(
                &mut batch,
                a + Vec3::Z * 0.14,
                a.lerp(b, 0.5) + Vec3::Z * 0.14,
                0.024,
                c,
            );
        }
        if batch.vertices.is_empty() {
            continue;
        }
        let mesh = scene.meshes.add(batch.mesh());
        scene
            .instance(&mesh, &sheen, Transform::default())
            .insert(Motion::Wave(layer as f32 * 1.6));
    }
}

pub(super) fn scars(scene: &mut Scene) {
    let mut batch = Batch::default();
    let mut rng = Noise(45);
    let point = |i: usize| {
        let a = i as f32 * TAU / 20.;
        Vec3::new(a.sin(), 0., a.cos())
    };
    for i in 0..20 {
        let a = point(i);
        let b = point(i + 1);
        batch.tri([Vec3::ZERO, a, b], linear(0x100f16));
        batch.tri(
            [b, a, (a + b) * (0.52 + rng.next() * 0.27)],
            linear(0x252229),
        );
    }
    let mesh = scene.meshes.add(batch.mesh());
    let mat = scene.mats.add(StandardMaterial {
        alpha_mode: AlphaMode::Blend,
        base_color: Color::WHITE.with_alpha(0.68),
        ..default()
    });
    scene.commands.spawn((
        FieldKit {
            mesh,
            mat,
            sky: scene.setting.sky,
            fog_range: scene.setting.fog_range(),
            front: Vec3::Z,
            storm: 0.,
            looming: 0.,
        },
        DespawnOnExit(Screen::Battle),
    ));
}
