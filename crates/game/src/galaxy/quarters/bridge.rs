//! The room and the view outside. Depth comes from how far each layer follows the gaze.
use super::*;
use crate::galaxy::ink::noise;
use campaign::{Campaign, Phase, WorldKind};

/// Upper and lower edges of the glass.
fn brow(x: f32, half: f32) -> f32 {
    300. - 44. * (x / half).powi(2)
}
fn sill(x: f32, half: f32) -> f32 {
    34. + 10. * (x / half).powi(2)
}

pub(super) fn space(ink: &mut Ink, game: &Campaign, v: View) {
    nebula(ink, v);
    stars(ink, v);
    let sun = vec2(262., 232.) - v.gaze * 3.;
    let gold = Color::srgb_u8(255, 226, 178);
    pool(
        ink,
        sun,
        Vec2::splat(150.),
        gold.with_alpha(0.2),
        gold.with_alpha(0.),
    );
    pool(
        ink,
        sun,
        Vec2::splat(34.),
        gold.with_alpha(0.75),
        gold.with_alpha(0.),
    );
    ink.disk(sun, 7., WHITE, gold);

    // Headquarters keeps station over the capital, or the best yard still held.
    let ours = |w: &&campaign::World| w.owner == Some(League);
    let home = game
        .worlds()
        .iter()
        .find(|w| ours(w) && w.capital_of == Some(League))
        .or_else(|| {
            game.worlds()
                .iter()
                .filter(ours)
                .max_by_key(|w| (w.yard, w.output))
        });
    ink.globe(vec2(118., 252.) - v.gaze * 6., 17., 2);
    if let Some(w) = home {
        planet(
            ink,
            vec2(-138., 8.) - v.gaze * 9.,
            214.,
            w.kind,
            w.damage,
            v.time,
        );
    }
    if game.phase() == Phase::Battles {
        // Distant fire, one glow for each battle still to settle.
        for i in 0..game.pending_battles().len().min(4) {
            let p = vec2(170. + 46. * i as f32, 96. + 60. * scatter(i, 3.)) - v.gaze * 5.;
            let glow = 0.12 + 0.3 * swell(v.time + i as f32 * 1.7, 1.3);
            pool(
                ink,
                p,
                vec2(34., 20.),
                CORAL.with_alpha(glow),
                CORAL.with_alpha(0.),
            );
        }
    }

    // The squadron on station has one hull for each League fleet.
    let fleets = game.fleets().iter().filter(|f| f.side == League).count();
    for i in (0..fleets.min(8)).rev() {
        let depth = 1. - i as f32 * 0.09;
        let berth = vec2(
            100. + 78. * (i % 3) as f32 + 26. * (i / 3) as f32,
            82. + 42. * (i / 3) as f32 + 19. * (i % 3) as f32,
        );
        let drift = vec2(
            6. * (v.time * 0.09 + i as f32).sin(),
            2.4 * (v.time * 0.31 + i as f32 * 1.9).sin(),
        );
        ship(
            ink,
            berth + drift - v.gaze * 15. * depth,
            30. * depth,
            v.time + i as f32,
        );
    }
    shuttle(ink, v);
}

fn nebula(ink: &mut Ink, v: View) {
    const X: i32 = 34;
    const Y: i32 = 11;
    let shift = v.gaze * 0.02 + vec2(v.time * 0.0035, 0.);
    let point = |x: i32, y: i32| {
        let p = vec2(
            (x as f32 / X as f32 * 2. - 1.) * v.half.x,
            20. + y as f32 * 29.,
        );
        let q = p * 0.0085 + shift;
        let dust = noise(q + 9.) * 0.6 + noise(q * 2.7 + 4.) * 0.4;
        let veil = (1. - ((p.y - 175. - p.x * 0.16) / 118.).abs()).max(0.) * dust;
        let hue =
            Color::srgb_u8(28, 116, 138).mix(&Color::srgb_u8(134, 66, 126), noise(q * 0.8 + 30.));
        (p, Color::srgb_u8(5, 10, 23).mix(&hue, veil * 0.85))
    };
    for x in 0..X {
        for y in 0..Y {
            let q = [
                point(x, y),
                point(x + 1, y),
                point(x + 1, y + 1),
                point(x, y + 1),
            ];
            quad(ink, q.map(|q| q.0), q.map(|q| q.1));
        }
    }
}

fn stars(ink: &mut Ink, v: View) {
    let span = v.half.x * 2.;
    for i in 0..230 {
        let depth = scatter(i, 1.);
        let x = scatter(i, 2.) * span + v.time * (0.25 + depth * 0.7);
        let p = vec2(x.rem_euclid(span) - v.half.x, 24. + scatter(i, 5.) * 286.)
            - v.gaze * (1. + depth * 4.);
        let size = 0.8 + depth * depth * 1.8;
        let light = 0.3 + 0.35 * depth + 0.25 * swell(v.time + i as f32, 0.7 + depth);
        let hue = if i % 7 == 0 { AMBER } else { WHITE };
        ink.line(p, p + Vec2::X * size, size, hue.with_alpha(light));
        if i % 41 == 0 {
            for axis in [Vec2::X, Vec2::Y] {
                ink.line(
                    p - axis * 5.,
                    p + axis * 5.,
                    0.7,
                    WHITE.with_alpha(light * 0.5),
                );
            }
        }
    }
}

fn planet(ink: &mut Ink, p: Vec2, radius: f32, kind: WorldKind, damage: u32, time: f32) {
    let (low, high) = match kind {
        WorldKind::Ocean => (Color::srgb_u8(13, 76, 112), Color::srgb_u8(83, 190, 184)),
        WorldKind::Furnace => (Color::srgb_u8(82, 36, 31), Color::srgb_u8(224, 116, 62)),
        WorldKind::Mine => (Color::srgb_u8(92, 74, 58), Color::srgb_u8(214, 178, 118)),
        WorldKind::Ruin => (Color::srgb_u8(59, 56, 69), Color::srgb_u8(148, 139, 139)),
        WorldKind::Colony => (Color::srgb_u8(38, 88, 79), Color::srgb_u8(178, 196, 128)),
        WorldKind::Relay => (Color::srgb_u8(64, 78, 112), Color::srgb_u8(186, 204, 232)),
    };
    let sun = vec3(0.66, 0.62, 0.42).normalize();
    let haze = high.mix(&WHITE, 0.3);
    const RINGS: usize = 13;
    const STEPS: usize = 64;
    let turn = |i: usize| Vec2::from_angle(TAU * i as f32 / STEPS as f32);
    let shade = |ring: usize, i: usize| {
        let r = (ring as f32 / RINGS as f32 * TAU * 0.25).sin();
        let xy = turn(i) * r;
        let n = xy.extend((1. - r * r).max(0.).sqrt());
        let map = vec2(n.x.atan2(n.z + 0.001) + time * 0.006, n.y.asin());
        let land = noise(map * 4.2 + 20.) * 0.65 + noise(map * 10. + 7.) * 0.35;
        let cloud = noise(map * vec2(3., 8.) + vec2(time * 0.006, 50.));
        let day = (n.dot(sun) * 1.25 + 0.1).clamp(0., 1.);
        let ground = low
            .mix(&high, ((land - 0.52) * 4.).clamp(0., 1.))
            .mix(&WHITE, ((cloud - 0.56) * 2.2).clamp(0., 0.62));
        let rim = r.powi(7) * day * 0.5;
        (
            p + xy * radius,
            Color::srgb_u8(4, 11, 24)
                .mix(&ground, day * 0.9)
                .mix(&haze, rim),
        )
    };
    // Air first, so the limb cuts cleanly across it.
    for i in 0..STEPS {
        let glow = |i| {
            let lit = (turn(i).dot(sun.truncate()) + 0.35).clamp(0., 1.);
            haze.with_alpha(lit * 0.42)
        };
        let (a, b) = (turn(i), turn(i + 1));
        quad(
            ink,
            [
                p + a * radius,
                p + b * radius,
                p + b * radius * 1.09,
                p + a * radius * 1.09,
            ],
            [
                glow(i),
                glow(i + 1),
                haze.with_alpha(0.),
                haze.with_alpha(0.),
            ],
        );
    }
    for ring in 0..RINGS {
        for i in 0..STEPS {
            let q = [
                shade(ring, i),
                shade(ring + 1, i),
                shade(ring + 1, i + 1),
                shade(ring, i + 1),
            ];
            quad(ink, q.map(|q| q.0), q.map(|q| q.1));
        }
    }
    // Settlements on the night side; war damage puts some of them out.
    for i in 0..54 {
        if i % 4 < damage.min(3) as usize {
            continue;
        }
        let spot = vec2(-0.86 + 0.8 * scatter(i, 8.), 0.16 + 0.62 * scatter(i, 9.));
        if spot.length() < 0.95 && spot.extend(0.4).dot(sun) < 0.12 {
            let glow = 0.35 + 0.3 * swell(time + i as f32, 0.6);
            let at = p + spot * radius;
            ink.line(at, at + Vec2::X * 1.8, 1.8, AMBER.with_alpha(glow));
        }
    }
}

/// A League tender in profile: long tide-cut keel, stepped deck, paired drive booms.
fn ship(ink: &mut Ink, p: Vec2, s: f32, time: f32) {
    let at = |x: f32, y: f32| p + vec2(x, y) * s;
    let hull = Color::srgb_u8(74, 108, 126);
    let lit = Color::srgb_u8(158, 194, 200);
    let shadow = Color::srgb_u8(19, 36, 51);
    let flame = 0.55 + 0.2 * swell(time, 2.1);
    for y in [-0.12, 0.1] {
        quad(
            ink,
            [
                at(-0.96, y + 0.05),
                at(-1.7, y),
                at(-1.7, y),
                at(-0.96, y - 0.05),
            ],
            [
                LEAGUE.with_alpha(flame),
                LEAGUE.with_alpha(0.),
                LEAGUE.with_alpha(0.),
                LEAGUE.with_alpha(flame),
            ],
        );
        ink.line(at(-0.98, y), at(-0.3, y), s * 0.1, shadow);
    }
    quad(
        ink,
        [
            at(-0.72, 0.03),
            at(1.16, 0.06),
            at(0.5, -0.24),
            at(-0.55, -0.2),
        ],
        [hull, lit, shadow, shadow],
    );
    quad(
        ink,
        [
            at(-0.72, 0.03),
            at(-0.42, 0.21),
            at(0.44, 0.17),
            at(1.16, 0.06),
        ],
        [hull, lit, lit, lit],
    );
    slab(
        ink,
        [
            at(-0.3, 0.2),
            at(-0.2, 0.37),
            at(0.02, 0.37),
            at(0.14, 0.18),
        ],
        hull,
    );
    ink.line(at(-0.1, 0.36), at(-0.1, 0.56), 1., lit);
    for x in [-0.36, -0.12, 0.12, 0.36] {
        ink.line(
            at(x, -0.03),
            at(x + 0.09, -0.03),
            1.2,
            AMBER.with_alpha(0.8),
        );
    }
}

fn shuttle(ink: &mut Ink, v: View) {
    let t = (v.time / 19.).fract();
    let along = |t: f32| {
        let from = vec2(-v.half.x - 40., 118.);
        let to = vec2(v.half.x + 40., 262.);
        from.lerp(to, t) + Vec2::Y * (t * TAU * 0.5).sin() * 34. - v.gaze * 20.
    };
    for i in 0..14 {
        let (a, b) = (
            along(t - i as f32 * 0.006),
            along(t - (i + 1) as f32 * 0.006),
        );
        ink.line(a, b, 1.8, LEAGUE.with_alpha(0.4 * (1. - i as f32 / 14.)));
    }
    let (p, q) = (along(t), along(t + 0.004));
    let u = (q - p).normalize_or_zero();
    ink.tri(
        [
            p + u * 8.,
            p - u * 5. + u.perp() * 4.,
            p - u * 5. - u.perp() * 4.,
        ],
        WHITE,
    );
}

pub(super) fn hull(ink: &mut Ink, v: View) {
    let shift = v.gaze * vec2(3., 2.);
    let wide = v.half.x + 24.;
    let tall = v.half.y + 24.;
    let lamp = if v.alarm {
        AMBER.mix(&CORAL, 0.55 * swell(v.time, 1.6))
    } else {
        Color::srgb_u8(166, 226, 226)
    };
    let edge = |x: f32, f: fn(f32, f32) -> f32| vec2(x, f(x, v.half.x)) + shift;

    // Streaks of the room's own light in the glass.
    for (x, w) in [(-505., 34.), (-60., 60.), (12., 14.), (352., 44.)] {
        let ghost = |a| WHITE.with_alpha(a);
        quad(
            ink,
            [
                vec2(x, 306.) + shift,
                vec2(x + w, 306.) + shift,
                vec2(x + w - 104., 30.) + shift,
                vec2(x - 104., 30.) + shift,
            ],
            [ghost(0.03), ghost(0.014), ghost(0.), ghost(0.006)],
        );
    }

    const N: i32 = 44;
    let deck = Color::srgb_u8(18, 39, 54);
    let ceiling = Color::srgb_u8(16, 32, 45);
    for i in 0..N {
        let x = |i: i32| -wide + 2. * wide * i as f32 / N as f32;
        let (l, r) = (x(i), x(i + 1));
        let (a, b) = (edge(l, brow), edge(r, brow));
        quad(
            ink,
            [a, b, vec2(r, tall), vec2(l, tall)],
            [ceiling, ceiling, DARK, DARK],
        );
        ink.line(a, b, 7., STEEL);
        ink.line(
            a - Vec2::Y * 4.,
            b - Vec2::Y * 4.,
            1.4,
            lamp.with_alpha(0.5),
        );
        let (a, b) = (edge(l, sill), edge(r, sill));
        quad(
            ink,
            [a, b, vec2(r, -tall), vec2(l, -tall)],
            [deck, deck, DARK, DARK],
        );
    }

    // Deck plates share one vanishing point behind the glass.
    let far = vec2(0., 150.) + shift;
    for i in -11..=11 {
        let foot = vec2(i as f32 * 134., -tall) + shift * 2.;
        let top = far.lerp(foot, 0.33);
        ink.line(top, foot, 1.3, BLUE.with_alpha(0.65));
    }
    for i in 0..7 {
        let y = 6. - 7. * (i as f32 + 1.).powf(1.9);
        ink.line(vec2(-wide, y), vec2(wide, y), 1.2, BLUE.with_alpha(0.55));
    }

    // Mullions lean outward with the glass.
    for (top, foot, w) in [
        (-198., -252., 11.),
        (198., 252., 11.),
        (-424., -512., 15.),
        (424., 512., 15.),
    ] {
        let a = edge(top, brow);
        let b = edge(foot, sill);
        slab(
            ink,
            [
                a - Vec2::X * w * 0.5,
                a + Vec2::X * w * 0.5,
                b + Vec2::X * w,
                b - Vec2::X * w,
            ],
            Color::srgb_u8(8, 18, 28),
        );
        let side = -f32::signum(foot);
        ink.line(
            a + Vec2::X * side * w * 0.5,
            b + Vec2::X * side * w,
            1.5,
            lamp.with_alpha(0.38),
        );
        ink.line(a, vec2(top * 0.72, tall), 9., Color::srgb_u8(9, 19, 29));
    }

    // Recessed lamps, each with a loose cone of light.
    for i in -2..=2 {
        let p = edge(i as f32 * 220., brow) + vec2(0., 13.);
        let level = 0.8 + 0.2 * swell(v.time + i as f32 * 1.4, 0.8);
        beam(
            ink,
            (p, 62.),
            (p - Vec2::Y * 340., 150.),
            lamp.with_alpha(0.17 * level),
        );
        ink.line(p - Vec2::X * 40., p + Vec2::X * 40., 11., DARK);
        ink.line(
            p - Vec2::X * 33.,
            p + Vec2::X * 33.,
            4.,
            lamp.with_alpha(level),
        );
    }

    // Helm desks along the sill.
    for i in 0..9 {
        let p = edge(-320. + i as f32 * 80., sill) - Vec2::Y * 9.;
        slab(
            ink,
            [
                p + vec2(-37., 12.),
                p + vec2(37., 12.),
                p + vec2(33., -26.),
                p + vec2(-33., -26.),
            ],
            Color::srgb_u8(10, 22, 33),
        );
        ink.line(p + vec2(-37., 12.), p + vec2(37., 12.), 2., BLUE);
        let hue = if v.alarm && i % 4 == 1 { AMBER } else { LEAGUE };
        slab(
            ink,
            [
                p + vec2(-27., 5.),
                p + vec2(27., 5.),
                p + vec2(25., -13.),
                p + vec2(-25., -13.),
            ],
            hue.with_alpha(0.13),
        );
        for k in 0..7 {
            let x = -21. + k as f32 * 7.;
            let h = 3. + 10. * swell(v.time + (i * 7 + k) as f32 * 2.3, 0.9);
            ink.line(
                p + vec2(x, -11.),
                p + vec2(x, -11. + h),
                3.,
                hue.with_alpha(0.55),
            );
        }
    }
}

/// The watch on deck, lit from the projection.
pub(super) fn watch(ink: &mut Ink, v: View) {
    let shift = -v.gaze * vec2(5., 1.5);
    let light = if v.alarm { AMBER } else { LEAGUE };
    for (x, height, seed) in [(-291_f32, 134., 0.), (289., 140., 2.1)] {
        let p = vec2(x, -122.) + shift;
        pool(
            ink,
            p,
            vec2(34., 7.),
            DARK.with_alpha(0.85),
            DARK.with_alpha(0.),
        );
        officer(ink, p, height, -x.signum(), light, v.time + seed);
    }
}

fn officer(ink: &mut Ink, p: Vec2, h: f32, facing: f32, light: Color, time: f32) {
    let breath = 0.004 * (time * 1.1).sin();
    let at = |x: f32, y: f32| p + vec2(x * facing, y + if y > 0.5 { breath } else { 0. }) * h;
    let cloth = Color::srgb_u8(17, 32, 45);
    let fold = Color::srgb_u8(38, 68, 82);
    for x in [-0.055, 0.05] {
        slab(
            ink,
            [
                at(x - 0.04, 0.4),
                at(x + 0.04, 0.4),
                at(x + 0.035, 0.),
                at(x - 0.035, 0.),
            ],
            cloth,
        );
        ink.line(at(x - 0.03, 0.012), at(x + 0.06, 0.012), h * 0.03, cloth);
    }
    // Split watch coat, belted, with a stiff storm collar.
    quad(
        ink,
        [
            at(-0.1, 0.56),
            at(0.09, 0.56),
            at(0.125, 0.22),
            at(-0.15, 0.2),
        ],
        [cloth, fold, fold, cloth],
    );
    quad(
        ink,
        [
            at(-0.15, 0.81),
            at(0.13, 0.81),
            at(0.09, 0.54),
            at(-0.1, 0.54),
        ],
        [cloth, fold, fold, cloth],
    );
    ink.line(at(-0.1, 0.55), at(0.095, 0.55), h * 0.02, STEEL);
    slab(
        ink,
        [
            at(-0.075, 0.87),
            at(0.065, 0.86),
            at(0.09, 0.8),
            at(-0.1, 0.8),
        ],
        fold,
    );
    // One arm behind the back, the other holding a slate.
    ink.line(at(-0.13, 0.78), at(-0.17, 0.6), h * 0.055, cloth);
    ink.line(at(-0.17, 0.6), at(-0.06, 0.53), h * 0.05, cloth);
    ink.line(at(0.11, 0.78), at(0.13, 0.61), h * 0.055, fold);
    ink.line(at(0.13, 0.61), at(0.24, 0.63), h * 0.045, fold);
    slab(
        ink,
        [at(0.2, 0.63), at(0.32, 0.67), at(0.32, 0.69), at(0.2, 0.65)],
        light.with_alpha(0.85),
    );
    ink.disk(at(0.005, 0.925), h * 0.057, fold, cloth);
    // A soft crew cap, folded to the side.
    slab(
        ink,
        [
            at(-0.065, 0.94),
            at(-0.05, 1.),
            at(0.05, 0.985),
            at(0.068, 0.945),
        ],
        cloth,
    );
    for (a, b) in [
        (at(0.13, 0.8), at(0.095, 0.56)),
        (at(0.095, 0.54), at(0.125, 0.23)),
        (at(0.06, 0.95), at(0.045, 0.885)),
    ] {
        ink.line(a, b, 1.5, light.with_alpha(0.62));
    }
}
