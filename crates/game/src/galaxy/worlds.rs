//! Orbital survey. The palette and dominant terrain for each WorldId follow
//! the local ground, weather and light.
use super::ink::{Ink, noise};
use bevy::prelude::*;
use campaign::WorldId;
use std::f32::consts::TAU;

enum Terrain {
    Tide,
    Reef,
    Strata,
    Squall,
    Grid,
    Flats,
    Crater,
    Rift,
    Beacon,
}
enum Orbit {
    Bare,
    Lights,
    Rings,
    Moons,
}
use Orbit::*;
use Terrain::*;

// Bedrock/sea, highlight or emission, surface, orbit. Order: campaign::content::worlds.
#[rustfmt::skip]
const SURVEYS: [(u32,u32,Terrain,Orbit);campaign::content::WORLD_COUNT as usize] = [
    (0x1675b7,0xc0e5ff,Tide, Lights),    // Ombrel Sound: tide and silver overcast
    (0x30cec7,0xffefcf,Reef, Bare),      // Low Vessary: shell rings
    (0x126b56,0xc4e369,Strata, Bare),    // Kelpmarch: hanging kelp
    (0x39738f,0xadc2c8,Squall, Lights),  // Drumlin Shoals: pewter rain
    (0x03444d,0x22dbb1,Squall, Moons),   // Ullow Deep: green squalls
    (0x747ea1,0xe9f8ff,Strata, Moons),   // Saltlick Moons: banded dusk
    (0xab5840,0xffe6c6,Reef, Rings),     // Graving Reef: rust pools and bone reef
    (0x5d967c,0xbde2da,Tide, Rings),     // Tessel Reach: grey-green anchorage
    (0x29b792,0xffdc83,Grid, Bare),      // Ostrel: warm garden terraces
    (0x9197a1,0xfffcd4,Beacon, Bare),    // Farrow Light: airless dust
    (0x475637,0xe4be67,Tide, Bare),      // Fen Carrow: golden reed beds
    (0xa8becd,0xffecdf,Flats, Bare),     // Saltern Nine: salt plates
    (0x433665,0xa8afff,Beacon, Moons),   // Wick: volcanic glass at night
    (0x351e5d,0xeb87fb,Grid, Rings),     // Parley Crossing: dusk and landing lanes
    (0x98bfd6,0xfff2d9,Grid, Lights),    // Ledger: pale archives
    (0x793c27,0xd39872,Flats, Rings),    // Midden: hull heaps
    (0x167197,0xe36e51,Tide, Lights),    // Orewater Shelf: red sandbars
    (0x986551,0xffd798,Strata, Bare),    // Quietus Bar: evening gravel
    (0x414584,0xaccaff,Flats, Moons),    // Emberlow: frost at dusk
    (0xad743b,0xfde5a8,Grid, Rings),     // Brazenhythe: brass roofs
    (0x625465,0xd1bbfe,Squall, Bare),    // Slagmoor: glass and lightning
    (0x751d25,0xff7428,Rift, Lights),    // Cauterhal: rift galleries
    (0x80584b,0xffe7be,Crater, Rings),   // Korrowin: spiral pits
    (0xb7af2c,0xffffca,Reef, Moons),     // Quenchwater: sulphur crust
    (0x986760,0xf7b37f,Crater, Bare),    // Long Anneal: cooling pits
    (0x471e29,0xff4229,Rift, Moons),     // Sootfall: red ash
    (0x65535a,0xffcb8b,Strata, Lights),  // The Bellows: wind-polished ribs
    (0x6a2021,0xff852a,Crater, Lights),  // Hearthseat: the caldera
];

fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Terrain {
    /// A pair of skewed noise planes covers both hemispheres without a seam
    /// at the date line. Sample in body space, not in projected coordinates.
    fn sample(&self, v: Vec3, seed: f32) -> (f32, f32) {
        let uv = vec2(v.x + v.z * 0.49, v.y - v.z * 0.38);
        let broad = noise(uv * 3.1 + Vec2::splat(seed + 3.1));
        let grain = noise(vec2(v.y + v.x, v.z - v.x) * 13.7 + Vec2::splat(seed));
        let coast = broad * 0.76 + grain * 0.24;
        let distance = v.distance(vec3(-0.15, 0.24, 0.96));
        let latitude = v.y * 19. + coast * 5.;
        let value = match self {
            Tide => (coast - 0.58) * 4.3 + 0.12 * latitude.sin() + v.y.abs().powi(10),
            Reef => 1. - (coast - 0.49).abs() * 6.2,
            Strata => 0.45 + 0.5 * latitude.sin() + grain * 0.12,
            Squall => 0.24 + 0.43 * (latitude + distance * 8.).cos() + coast * 0.54,
            Grid => {
                let tile = (v * 7.).floor().element_sum().rem_euclid(2.);
                0.06 + 0.36 * tile + 0.54 * coast
            }
            Flats => (coast - 0.30) * 2.5,
            Crater => 0.3 + 0.6 * (distance * 22. + coast * 2.).cos() + grain * 0.13,
            Rift => 1.14 - (v.x * 1.65 + coast - 0.5).abs() * 2.2,
            Beacon => 0.4 * coast + 0.13 * (distance * 17.).cos() + 0.22 * grain,
        };
        (value.clamp(0., 1.), grain)
    }
}

/// The chart uses a small, static hemisphere. The survey rotates the actual
/// vertices instead, so a coast or light stays attached to its own facet.
impl Ink {
    pub fn orbit(&mut self, p: Vec2, r: f32, id: WorldId, seconds: f32) {
        let (base, accent, terrain, orbit) = &SURVEYS[id.0 as usize];
        let glow = rgb(*accent);
        let seed = id.0 as f32;
        let tilt = (seed * 2.7 + 0.6).sin() * 0.49;
        let axis = Mat2::from_angle(tilt);
        let spin = seconds * (0.084 + 0.009 * (seed % 5.)) + seed;
        let view =
            Mat3::from_rotation_z(tilt) * Mat3::from_rotation_x(0.23) * Mat3::from_rotation_y(spin);
        let night = rgb(0x080e21).to_linear();
        let rock = rgb(*base).to_linear();
        let light = glow.to_linear();
        let sun = vec3(-0.74, 0.53, 0.41).normalize();
        let clear = glow.with_alpha(0.);
        let polar = Vec2::new(1.42, 0.32);
        let path = |angle| p + axis * (Vec2::from_angle(angle) * polar * r);

        self.disk(p, r * 1.56, glow.with_alpha(0.14), clear);
        self.disk(p, r * 1.14, glow.with_alpha(0.52), clear);
        let moons = |ink: &mut Self, front: bool| {
            for (offset, speed, size) in [(0., 0.17, 0.12), (2.71, 0.24, 0.065)] {
                let a = seed + offset + seconds * speed;
                if (a.sin() < 0.) == front {
                    let q = path(a);
                    let s = r * size;
                    ink.disk(q, s, rock.into(), night.into());
                    ink.arc(q, s, 1.33, 3.64, 1.6, glow);
                }
            }
        };
        if matches!(orbit, Moons) {
            moons(self, false);
        }
        self.disk(p, r, night.into(), night.into());
        if matches!(orbit, Rings) {
            self.ring_plane(path, r, glow, false);
        }
        const ROWS: usize = 32;
        const COLUMNS: usize = ROWS * 2;
        let row = |j: usize| {
            let (y, radius) = ((j as f32 / ROWS as f32 - 0.5) * TAU * 0.5).sin_cos();
            std::array::from_fn::<_, COLUMNS, _>(|i| {
                let a = (i as f32 + 0.5 * (j % 2) as f32) * TAU / COLUMNS as f32;
                let (x, z) = a.sin_cos();
                vec3(x * radius, y, z * radius)
            })
        };
        let mut facet = |a: Vec3, b: Vec3, c: Vec3| {
            let points = [a, b, c].map(|v| (view * v).truncate());
            if (points[1] - points[0]).perp_dot(points[2] - points[0]) <= 0. {
                return;
            }
            let location = (a + b + c).normalize();
            let n = view * location;
            let (pattern, grain) = terrain.sample(location, seed);
            let day = (n.dot(sun) * 1.12 + 0.12).clamp(0., 1.);
            let albedo = rock.mix(&light, pattern);
            let mut color = night.mix(&albedo, (0.035 + day * 0.93) * (0.65 + 0.35 * grain));
            if matches!(terrain, Rift) || id == campaign::content::SYNOD_CAPITAL {
                color = color.mix(&light, pattern.powi(5) * 0.82);
            }
            let edge = (1. - n.z.clamp(0., 1.)).powi(4);
            color = color.mix(&light, edge * (0.1 + day * 0.52));
            self.tri(points.map(|v| p + v * r), color.into());
        };
        let mut lower = row(0);
        for j in 0..ROWS {
            let upper = row(j + 1);
            for i in 0..COLUMNS {
                let next = (i + 1) % COLUMNS;
                let (a, b, c, d) = (lower[i], lower[next], upper[i], upper[next]);
                if j % 2 == 0 {
                    facet(a, b, c);
                    facet(b, d, c);
                } else {
                    facet(a, b, d);
                    facet(a, d, c);
                }
            }
            lower = upper;
        }
        self.arc(p, r - 0.8, 1.35, 3.64, 2.1, glow.with_alpha(0.87));
        self.arc(p, r + 2., 1.61, 3.36, 1., glow.with_alpha(0.45));
        match orbit {
            Rings => self.ring_plane(path, r, glow, true),
            Moons => moons(self, true),
            Lights => {
                for i in 0..56 {
                    let t = seed + i as f32 * 2.39;
                    let v = view * vec3(t.sin(), (t * 3.1).cos() * 0.72, t.cos()).normalize();
                    let alpha = (v.z * 6.).clamp(0., 1.) * (0.56 - v.dot(sun)).clamp(0., 1.);
                    if alpha > 0. {
                        let q = p + v.truncate() * r;
                        self.disk(q, 4., glow.with_alpha(alpha), clear);
                        self.disk(
                            q,
                            1.4,
                            Color::WHITE.with_alpha(alpha),
                            glow.with_alpha(alpha),
                        );
                    }
                }
            }
            Bare => {}
        }
        if matches!(terrain, Beacon) {
            let q = p + axis * vec2(0., r);
            let power = 0.52 + 0.38 * (seconds * 3.).cos();
            self.disk(q, 34., glow.with_alpha(power), clear);
            self.line(
                q - Vec2::X * 52.,
                q + Vec2::X * 52.,
                1.3,
                glow.with_alpha(power),
            );
            self.disk(q, 4., Color::WHITE, glow);
        }
    }

    fn ring_plane(&mut self, path: impl Fn(f32) -> Vec2, r: f32, glow: Color, front: bool) {
        let start = if front { 64 } else { 0 };
        for i in start..start + 64 {
            let a = path(i as f32 * TAU / 128.);
            let b = path((i + 1) as f32 * TAU / 128.);
            self.line(a, b, r * 0.064, glow.with_alpha(0.35));
            self.line(a, b, 1.8, glow.with_alpha(0.90));
        }
    }

    pub fn world(&mut self, p: Vec2, r: f32, id: WorldId) {
        let (base, accent, terrain, orbit) = &SURVEYS[id.0 as usize];
        let base = rgb(*base).to_linear();
        let glow = rgb(*accent);
        let accent = glow.to_linear();
        let seed = id.0 as f32;
        let tilt = Mat2::from_angle((seed * 2.7 + 0.6).sin() * 0.49);
        let ring =
            |i| p + tilt * (Vec2::from_angle(i as f32 * TAU / 48.) * vec2(r * 1.41, r * 0.32));
        if matches!(orbit, Rings) {
            for i in 0..24 {
                self.line(ring(i), ring(i + 1), r * 0.08, glow.with_alpha(0.52));
            }
        }
        let (layers, steps) = if r > 25. { (9, 28) } else { (4, 14) };
        let point = |j: usize, i: usize| {
            let radial = (1.5 * j as f32 / layers as f32).sin();
            Vec2::from_angle((i as f32 + 0.5 * (j % 2) as f32) * TAU / steps as f32 + seed) * radial
        };
        let mut facet = |a: Vec2, b: Vec2, c: Vec2| {
            let xy = (a + b + c) / 3.;
            let uv = tilt * xy;
            let n = xy.extend((1. - xy.length_squared()).sqrt());
            let fleck = noise(uv * 3.3 + Vec2::splat(seed + 3.1));
            let dist = (uv - vec2(-0.15, 0.24)).length();
            let wave = uv.y * 13. + uv.x * uv.x * 3. + fleck * 5.;
            let pattern = match terrain {
                Tide => (wave.sin() + 0.3) * 0.4 + fleck * 0.38,
                Reef => 1. - (fleck - 0.46).abs() * 5.4,
                Strata => (uv.y * 18. + uv.x * uv.x * 2. + fleck * 1.6).sin() * 0.5 + 0.5,
                Squall => (wave + dist * 5.).sin() * 0.43 + fleck * 0.75,
                Grid => {
                    if (uv * 5.).floor().element_sum().rem_euclid(2.) < 1. {
                        0.13
                    } else {
                        0.78
                    }
                }
                Flats => (fleck - 0.34) * 2.8,
                Crater => (dist * 21. + fleck * 2.).cos() * 0.58 + 0.36,
                Rift => 1. - (uv.x * 1.5 + fleck - 0.53).abs() * 2.2,
                Beacon => (dist * 13.).cos() * 0.21 + fleck * 0.38,
            }
            .clamp(0., 1.);
            let sun = (n.dot(vec3(-0.67, 0.64, 0.37)) + 0.15).clamp(0., 1.);
            let rock = base.mix(&accent, pattern);
            let mut shade = rgb(0x0d152f)
                .to_linear()
                .mix(&rock, 0.08 + sun * (0.62 + 0.3 * fleck));
            if (matches!(terrain, Rift) || id == campaign::content::SYNOD_CAPITAL) && pattern > 0.67
            {
                shade = shade.mix(&accent, pattern * 0.8);
            }
            self.tri([a, b, c].map(|v| p + v * r), shade.into());
        };
        for j in 0..layers {
            for i in 0..steps {
                let a = point(j, i);
                let b = point(j, i + 1);
                let c = point(j + 1, i);
                let d = point(j + 1, i + 1);
                if j % 2 == 0 {
                    if j > 0 {
                        facet(a, c, b);
                    }
                    facet(c, b, d);
                } else {
                    facet(a, c, d);
                    facet(a, d, b);
                }
            }
        }
        self.arc(p, r, 1.3, 3.54, 1.35, glow.with_alpha(0.88));
        match orbit {
            Rings => {
                for i in 24..48 {
                    self.line(ring(i), ring(i + 1), r * 0.083, glow.with_alpha(0.83));
                }
            }
            Moons => {
                for (i, size) in [(2, 0.17), (21, 0.098)] {
                    let q = ring(i);
                    self.disk(q, r * size, Color::WHITE, glow);
                }
            }
            Lights => {
                for i in 0..13 {
                    let q = p + tilt
                        * vec2(
                            (seed + i as f32 * 1.73).sin() * 0.28 + 0.48,
                            (seed + i as f32 * 2.39).cos() * 0.47 - 0.12,
                        )
                        * r;
                    self.disk(q, (r * 0.039).max(0.8), Color::WHITE, glow.with_alpha(0.18));
                }
            }
            Bare => {}
        }
        if matches!(terrain, Beacon) {
            let q = p + tilt * vec2(-0.15, 0.24) * r;
            self.disk(q, r * 0.39, Color::WHITE, glow.with_alpha(0.));
            self.line(q - Vec2::X * r * 0.77, q + Vec2::X * r * 0.77, 1.1, glow);
        }
    }
}
