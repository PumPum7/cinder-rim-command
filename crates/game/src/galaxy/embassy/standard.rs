//! Gold braid follows the cut of each delegation's double-pointed standard.
use super::super::ink::Ink;
use super::{GOLD, INK, WHITE};
use bevy::prelude::*;

pub(super) fn draw(ink: &mut Ink, p: Vec2, power: usize) -> Color {
    let (silk, thread) = match power {
        0 => (Color::srgb_u8(115, 49, 63), GOLD),
        1 => (Color::srgb_u8(36, 68, 127), Color::srgb_u8(151, 221, 255)),
        2 => (Color::srgb_u8(106, 52, 33), Color::srgb_u8(255, 164, 119)),
        _ => (Color::srgb_u8(17, 83, 73), Color::srgb_u8(167, 239, 157)),
    };
    let at = |x, y| p + vec2(x, y);
    ink.line(at(-45., 48.), at(45., 48.), 3., GOLD);
    ink.line(at(-37., 6.), at(37., 6.), 88., silk);
    for side in [-1., 1.] {
        let at = |x, y| at(x * side, y);
        ink.disk(at(45., 48.), 4., WHITE, GOLD);
        ink.tri([at(0., -38.), at(37., -38.), at(37., -64.)], silk);
        // Catch light along the left fold, shade the right.
        let fold = if side < 0. {
            WHITE.with_alpha(0.13)
        } else {
            INK.with_alpha(0.38)
        };
        ink.tri([at(0., 50.), at(37., 50.), at(37., -64.)], fold);
        ink.line(at(32., 48.), at(32., -55.), 1.6, thread);
        ink.line(at(32., -55.), at(0., -32.), 1.6, thread);
        ink.line(at(0., 42.), at(32., 42.), 1.6, thread);
        for i in 0..3 {
            let x = 14. + i as f32 * 6.;
            ink.line(at(x, -36.), at(x, -39.), 2., GOLD);
        }
    }
    crest(ink, p + Vec2::Y * 5., power, thread);
    thread
}

fn crest(ink: &mut Ink, p: Vec2, power: usize, color: Color) {
    use std::f32::consts::{PI, TAU};
    let at = |x, y| p + vec2(x, y);
    match power {
        // The winged lock of Ledger.
        0 => {
            for side in [-1., 1.] {
                for i in 0..3 {
                    let y = 18. - 10. * i as f32;
                    let tip = at(side * (27. - i as f32 * 2.), y);
                    ink.tri([at(side * 9., y - 6.), at(side * 9., y - 15.), tip], color);
                }
            }
            ink.arc(at(0., 11.), 9., 0., PI, 4., WHITE);
            ink.disk(p, 14., WHITE, color);
            ink.tri([at(-12., -7.), at(12., -7.), at(0., -25.)], color);
            ink.disk(p, 5., INK, INK);
            ink.tri([p, at(-3., -11.), at(3., -11.)], INK);
        }
        // Wick's revolving lantern above the crossing.
        1 => {
            ink.disk(at(0., 10.), 6., WHITE, GOLD);
            ink.tri([at(0., 25.), at(-9., 17.), at(9., 17.)], color);
            for s in [-1., 1.] {
                ink.tri([at(s * 8., 10.), at(s * 27., 17.), at(s * 27., 5.)], WHITE);
                ink.tri([at(0., 3.), at(0., -19.), at(s * 10., -19.)], color);
                ink.line(at(s * 17., -22.), at(s * 23., -12.), 2., color);
            }
            ink.line(at(-9., 2.), at(9., 2.), 3., WHITE);
            ink.line(at(-16., -19.), at(16., -19.), 4., WHITE);
        }
        // A broken cog from Midden's weighing yard.
        2 => {
            for offset in [0., PI] {
                ink.arc(p, 18., offset - 1.24, offset + 0.9, 6., color);
                for i in -2..=1 {
                    let tooth = Vec2::from_angle(offset + TAU * i as f32 / 12.);
                    ink.line(p + tooth * 19., p + tooth * 25., 6., color);
                }
            }
            ink.tri([at(10., 26.), at(-11., -3.), at(1., -3.)], WHITE);
            ink.tri([at(-10., -26.), at(11., 3.), at(-1., 3.)], GOLD);
        }
        // Twin harvests, rooted in the shallows.
        _ => {
            for (y, span) in [(-14., 24.), (-20., 16.), (-26., 8.)] {
                ink.line(at(-span, y), at(span, y), 2., WHITE);
            }
            ink.line(at(0., -14.), at(0., 26.), 2., GOLD);
            for s in [-1., 1.] {
                for i in 0..3 {
                    let y = -13. + i as f32 * 11.;
                    let x = s * (24. - i as f32 * 5.);
                    ink.tri([at(0., y), at(x, y + 17.), at(x * 0.68, y + 1.)], color);
                    ink.line(at(0., y), at(x, y + 17.), 1.4, WHITE);
                }
            }
        }
    }
}
