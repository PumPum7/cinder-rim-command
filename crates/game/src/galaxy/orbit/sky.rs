//! The limb is a strip of spherical terrain. Spend tessellation where the eye
//! can resolve it: a dense sliver of air, coarser facets in the night ocean.
use super::super::ink::noise;
use super::{Ink, WHITE, glow};
use bevy::prelude::*;

pub(super) fn draw(ink: &mut Ink, half: Vec2, t: f32, id: usize) {
    let drift = vec2((t * 0.21).sin(), (t * 0.13).cos()) * 14.;
    let sun = vec2(-half.x * 0.68, half.y * 0.52) + drift;
    let sunlight = Color::srgb_u8(255, 201, 145);
    glow(ink, sun, 200., sunlight.with_alpha(0.14));
    glow(ink, sun, 52., sunlight.with_alpha(0.6));
    ink.disk(sun, 8., WHITE, sunlight);
    for axis in [Vec2::X, Vec2::Y * 0.18] {
        for sign in [-1., 1.] {
            ink.tri(
                [
                    sun + axis.perp(),
                    sun - axis.perp(),
                    sun + axis * sign * 124.,
                ],
                sunlight.with_alpha(0.52),
            );
        }
    }
    let moon = sun + vec2(108., -24.) + drift;
    glow(ink, moon, 68., Color::srgba(0.45, 0.7, 1., 0.38));
    ink.globe(moon, 32., id);
    ink.disk(
        moon,
        32.,
        Color::srgba(0.05, 0.07, 0.14, 0.87),
        Color::srgba(0.05, 0.07, 0.14, 0.67),
    );

    let r = half.x.max(half.y) * 1.65;
    let centre = vec2(0.46 * half.x, -r - half.y * 0.24) + drift;
    let air = [0x4981ff, 0xcb6641, 0x997fdd, 0x139fab][id % 4];
    let air = Color::srgb_u8((air >> 16) as u8, (air >> 8) as u8, air as u8).to_linear();
    let night = Color::srgb_u8(4, 10, 26).to_linear();
    let sample = |i: usize, depth: f32| {
        let angle = -1.32 + i as f32 * 0.018;
        let dir = vec2(angle.sin(), angle.cos());
        let p = centre + dir * (r - depth);
        let day = (0.32 - angle).clamp(0., 1.);
        let shade = if depth < 0. {
            air.with_alpha((1. + depth / 95.).clamp(0., 1.).powi(4) * day * 0.6)
        } else if depth == 0. {
            air.mix(&LinearRgba::WHITE, day * 0.67)
        } else {
            let coord = vec2(angle * 23. + id as f32 + t * 0.06, depth.sqrt());
            let clouds = noise(coord) * noise(coord * 2.7);
            let light = (0.54 / (1. + depth * 0.09) + 0.23 * clouds) * (0.12 + day);
            night.mix(&air.mix(&LinearRgba::WHITE, clouds * 0.29), light)
        };
        (p, shade)
    };
    let depths = [
        -95., -42., -18., -6., -1., 0., 1.5, 4., 9., 15., 24., 35., 52., 74., 100., 131., 173.,
        228., 299., r,
    ];
    let mut prev = depths.map(|z| sample(0, z));
    for i in 1..=140 {
        let next = depths.map(|z| sample(i, z));
        for j in 1..depths.len() {
            let (a, b, c, d) = (prev[j - 1], prev[j], next[j], next[j - 1]);
            ink.gradient([a.0, b.0, c.0], [a.1, b.1, c.1]);
            ink.gradient([a.0, c.0, d.0], [a.1, c.1, d.1]);
        }
        prev = next;
    }
    // Small near-field debris crosses the camera faster than the horizon.
    for i in 1..76 {
        let seed = i as f32;
        let u = (seed * 0.618 + t * (0.007 + seed * 0.00016)).fract();
        let v = (seed * 0.193 + u * 0.22).fract();
        let p = (vec2(u, v) * 2. - Vec2::ONE) * half;
        let size = 0.7 + seed * 0.036;
        let x = Vec2::from_angle(t * 0.6 + seed) * size;
        ink.tri([p - x, p + x, p + x.perp() * 0.76], WHITE.with_alpha(0.24));
        ink.tri([p - x, p + x, p - x.perp() * 1.34], night.into());
    }
}
