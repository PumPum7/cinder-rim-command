//! The chart uses one layer of translucent triangles, in painter's order.
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use std::f32::consts::TAU;

#[derive(Default)]
pub(super) struct Ink {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Ink {
    /// Print the same eight-cell silhouettes as the tactical HUD.
    pub fn icon(&mut self, p: Vec2, kind: sim::UnitKind, size: f32, color: Color) {
        let cell = size / 8.;
        for (i, b) in crate::ui::icons::stencil(kind).bytes().enumerate() {
            if b == b'#' {
                let a = p + vec2((i % 8) as f32 - 4., 3.5 - (i / 8) as f32) * cell;
                self.line(a, a + Vec2::X * cell, cell, color);
            }
        }
    }

    pub fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; self.points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }

    pub(super) fn gradient(&mut self, p: [Vec2; 3], c: [LinearRgba; 3]) {
        let order = if (p[1] - p[0]).perp_dot(p[2] - p[0]) > 0. {
            [0, 1, 2]
        } else {
            [0, 2, 1]
        };
        for i in order {
            self.points.push(p[i].extend(0.).to_array());
            self.colors.push(c[i].to_f32_array());
        }
    }

    pub fn tri(&mut self, p: [Vec2; 3], color: Color) {
        self.gradient(p, [color.to_linear(); 3]);
    }

    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, c: Color) {
        let u = (b - a).normalize_or_zero().perp() * width * 0.5;
        self.tri([a - u, b - u, b + u], c);
        self.tri([a - u, b + u, a + u], c);
    }

    pub fn disk(&mut self, p: Vec2, radius: f32, center: Color, edge: Color) {
        for i in 0..32 {
            let at = |i| p + Vec2::from_angle(TAU * i as f32 / 32.) * radius;
            self.gradient(
                [p, at(i), at(i + 1)],
                [center.to_linear(), edge.to_linear(), edge.to_linear()],
            );
        }
    }

    pub fn arc(&mut self, p: Vec2, radius: f32, a: f32, b: f32, width: f32, c: Color) {
        let n = ((b - a).abs() * 10.).ceil() as i32;
        for i in 0..n {
            let at = |i| p + Vec2::from_angle(a + (b - a) * i as f32 / n as f32) * radius;
            self.line(at(i), at(i + 1), width, c);
        }
    }

    /// Project concentric, slightly offset rings onto a hemisphere. Each facet
    /// receives a constant light value, with scattered mineral or ice deposits.
    pub fn globe(&mut self, p: Vec2, radius: f32, id: usize) {
        let body = [0x45b2ff, 0xff8045, 0xb5c2ee, 0x22dbd4, 0xb28fff, 0xf3cb71][id % 6];
        let base = Color::srgb_u8((body >> 16) as u8, (body >> 8) as u8, body as u8).to_linear();
        let light = vec3(-0.74, 0.64, 0.29).normalize();
        let point = |ring: usize, i: usize| {
            let r = [0., 0.35, 0.65, 0.89, 1.][ring];
            Vec2::from_angle((i as f32 + 0.5 * (ring % 2) as f32) * TAU / 14. + id as f32) * r
        };
        let mut facet = |a: Vec2, b: Vec2, c: Vec2| {
            let xy = (a + b + c) / 3.;
            let z = (1. - xy.length_squared()).sqrt();
            let n = xy.extend(z);
            let fleck = noise(xy * 3. + Vec2::splat(id as f32));
            let deposit = match id % 6 {
                0 => ((fleck - 0.49) * 3.1 + (xy.y.abs() - 0.7).max(0.) * 2.).clamp(0., 0.97),
                1 => ((fleck - 0.4) * 1.8).clamp(0., 0.83),
                3 => (xy.y * 12. + fleck).sin().max(0.) * 0.52,
                _ => (fleck - 0.52).max(0.) * 1.6,
            };
            let day = (n.dot(light) + 0.12).clamp(0., 1.);
            let ice = base.mix(&LinearRgba::WHITE, deposit);
            let mut shade = Color::srgb_u8(12, 21, 48)
                .to_linear()
                .mix(&ice, 0.05 + day * (0.6 + 0.4 * fleck));
            if id % 6 == 1 && fleck > 0.59 {
                shade = shade.mix(&Color::srgb_u8(255, 87, 28).to_linear(), 0.53);
            }
            self.tri([a, b, c].map(|v| p + v * radius), shade.into());
        };
        for ring in 0..4 {
            for i in 0..14 {
                let a = point(ring, i);
                let b = point(ring, i + 1);
                let c = point(ring + 1, i);
                let d = point(ring + 1, i + 1);
                if ring % 2 == 0 {
                    facet(a, c, b);
                    facet(c, b, d);
                } else {
                    facet(a, c, d);
                    facet(a, d, b);
                }
            }
        }
        self.arc(p, radius, 1.4, 3.55, 1.4, Color::WHITE.with_alpha(0.65));
    }
}

fn hash(x: i32, y: i32) -> f32 {
    let mut bits = (x as u32).wrapping_mul(0x5b8581) ^ (y as u32).wrapping_mul(0x1af24ec3);
    bits = (bits ^ (bits >> 16)).wrapping_mul(0xb5297a4d);
    (bits ^ (bits >> 13)) as f32 / u32::MAX as f32
}

pub(super) fn noise(p: Vec2) -> f32 {
    let cell = p.floor().as_ivec2();
    let t = p - p.floor();
    let row = |y| hash(cell.x, y) * (1. - t.x) + hash(cell.x + 1, y) * t.x;
    row(cell.y) * (1. - t.y) + row(cell.y + 1) * t.y
}

/// A broken ribbon of dust across a star field, generated once per visit.
pub(super) fn sky() -> Mesh {
    let mut ink = Ink::default();
    let point = |x, y| {
        let p = vec2(x as f32, y as f32);
        let cloud = noise(p * 0.05) * 0.6 + noise(p * 0.14) * 0.26 + noise(p * 0.39) * 0.14;
        let band = (1. - ((p.y - p.x * 0.37) / 30. + cloud * 1.2 - 0.6).abs()).max(0.);
        let light = band * band * cloud * cloud;
        let edge = Color::srgb_u8(7, 10, 20).to_linear();
        let fog = Color::srgb_u8(21, 83, 115)
            .to_linear()
            .mix(&Color::srgb_u8(99, 55, 123).to_linear(), noise(p * 0.02));
        (p * 10., edge.mix(&fog, light + cloud * 0.048))
    };
    for x in -108..108 {
        for y in -70..70 {
            let (a, ca) = point(x, y);
            let (b, cb) = point(x + 1, y);
            let (c, cc) = point(x + 1, y + 1);
            let (d, cd) = point(x, y + 1);
            ink.gradient([a, b, c], [ca, cb, cc]);
            ink.gradient([a, c, d], [ca, cc, cd]);
        }
    }
    for x in -27..=27 {
        for y in -17..=17 {
            let p = vec2(x as f32, y as f32) * 40.;
            ink.line(
                p - Vec2::Y,
                p + Vec2::Y,
                2.,
                Color::srgba(0.58, 0.79, 1., 0.13),
            );
        }
    }
    for i in 1..4900 {
        let p = (vec2(hash(i, 1), hash(i, 2)) - Vec2::splat(0.5)) * vec2(2160., 1400.);
        let t = hash(i, 3).powi(5);
        let c = Color::srgba(0.78, 0.91, 1., 0.13 + 0.7 * t);
        if t > 0.94 {
            ink.disk(p, 8., c.with_alpha(0.09), c.with_alpha(0.));
            ink.tri([p - Vec2::X * 2., p + Vec2::Y * 3., p + Vec2::X * 2.], c);
            ink.tri(
                [p - Vec2::X * 2., p - Vec2::Y * 3., p + Vec2::X * 2.],
                c.with_alpha(0.4),
            );
        }
        ink.line(
            p - Vec2::Y * (0.45 + t * 0.5),
            p + Vec2::Y * (0.45 + t * 0.5),
            0.9 + t,
            c,
        );
    }
    ink.finish()
}
