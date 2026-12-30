//! Salvos interpolate between historical launch and future impact poses,
//! never chasing the target's current pose. Tails sample the same flight path.
use super::{Ink, Lens, WHITE, color, glow};
use bevy::prelude::*;
use campaign::{Impact, OrbitReport, StrikeKind};

pub(super) fn draw(ink: &mut Ink, r: &OrbitReport, ms: f32, lens: &Lens) {
    for (i, s) in r.strikes.iter().enumerate() {
        let age = ms - s.at as f32;
        let since = ms - s.impact as f32;
        if age < 0. {
            break;
        }
        if since > 1550. {
            continue;
        }
        let source = r.pose(s.from, s.at as f32);
        let target = r.pose(s.to, s.impact as f32);
        let a = lens.project(&source);
        let b = lens.project(&target);
        let dir = (b - a).normalize_or_zero();
        let muzzle = a + dir * lens.radius(&source, r.ships[s.from].class) * 0.68;
        let tint = color(r.ships[s.from].side);
        let side = if i % 2 == 0 { 1. } else { -1. };
        let offset = match s.result {
            Impact::Miss => dir * 56. + dir.perp() * side * 55.,
            Impact::Intercepted => -dir * 52.,
            _ => dir.perp() * side * 3.,
        };
        let hit = b + offset;
        let warm = Color::srgb_u8(255, 154, 56);
        if since >= 0. {
            if s.result == Impact::Miss {
                continue;
            }
            let (scale, life) = match s.result {
                Impact::Destroyed => (2.65, 1550.),
                Impact::Crippled => (1.73, 1140.),
                Impact::Captured | Impact::Repelled => (1.33, 860.),
                _ => (0.73 + s.damage.min(35) as f32 * 0.015, 610.),
            };
            if since < life {
                let flash = if s.result == Impact::Captured {
                    tint
                } else {
                    warm
                };
                burst(ink, hit, scale, since / life, flash, i as f32);
            }
            continue;
        }
        let f = (age / (age - since)).clamp(0., 1.);
        let (width, bend, tail) = match s.kind {
            StrikeKind::Lance => (3.4, 0., 0.84),
            StrikeKind::Guns => (1.25, 0., 0.09),
            StrikeKind::Broadside => (2.4, 0., 0.17),
            StrikeKind::Flak => (1.6, 0., 0.12),
            StrikeKind::Torpedo => (3.2, 0.19, 0.32),
            StrikeKind::Boarding => (4.6, -0.13, 0.23),
        };
        if age < 165. {
            glow(ink, muzzle, width * 12., tint.with_alpha(1. - age / 165.));
            glow(ink, muzzle, width * 4., WHITE);
        }
        let n = s.shots.clamp(1, 7);
        for k in 0..n {
            let rank = k as f32 - (n - 1) as f32 * 0.5;
            let progress = f * (1. - (1. - f) * k as f32 * 0.113);
            let at = |u: f32| {
                let t = u.max(0.);
                let curve = dir.perp() * side * bend * muzzle.distance(hit) * 4. * t * (1. - t);
                let spread = rank * (if s.kind == StrikeKind::Flak { 14. } else { 6. });
                muzzle.lerp(hit, t) + curve + dir.perp() * spread * (1.3 - t)
            };
            let head = at(progress);
            let mut last = head;
            for j in 1..=8 {
                let step = j as f32 / 8.;
                let p = at(progress - step * tail);
                ink.line(last, p, width * 3.3, tint.with_alpha(0.29 * (1. - step)));
                ink.line(last, p, width, tint.with_alpha(1. - step));
                last = p;
            }
            glow(ink, head, width * 4., tint);
            ink.line(head, at(progress - 0.034), width * 0.62, WHITE);
            if bend != 0. {
                let nose = (head - at(progress - 0.01)).normalize_or_zero();
                let wing = nose.perp() * width;
                ink.tri([head - wing, head + wing, head + nose * width * 3.5], WHITE);
                ink.tri([head, head + wing, head + nose * width * 3.5], tint);
            }
        }
    }
}

fn burst(ink: &mut Ink, p: Vec2, scale: f32, age: f32, tint: Color, seed: f32) {
    let fade = (1. - age).powi(2);
    let radius = scale * age.sqrt();
    glow(ink, p, scale * 64., tint.with_alpha(fade));
    glow(ink, p, scale * 25., WHITE.with_alpha(fade * fade));
    let axis = Vec2::X * 78. * scale * fade;
    ink.line(p - axis, p + axis, 1.9, WHITE.with_alpha(fade));
    ink.arc(
        p,
        58. * radius,
        0.,
        std::f32::consts::TAU,
        scale,
        tint.with_alpha(fade * 0.67),
    );
    for i in 1..=23 {
        let v = Vec2::from_angle(seed + i as f32 * 2.39);
        let speed = 16. + ((i * 37) % 57) as f32;
        let q = p + v * radius * speed;
        ink.line(
            q,
            q + v * fade * scale * 9.,
            1.55,
            tint.with_alpha(1. - age),
        );
        if scale > 1.5 {
            let x = Vec2::from_angle(i as f32 + age * 13.) * scale * (1. - age);
            ink.tri(
                [q + x, q - x, q + x.perp() * 2.5],
                Color::srgb_u8(86, 55, 47),
            );
            glow(ink, q, 6. * fade, WHITE.with_alpha(fade));
        }
    }
}
