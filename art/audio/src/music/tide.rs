//! Two related but independently looping cues. A pair of suspended overtones rings
//! on after each stone strike; both scores answer the strike from the opposite bank.
use super::*;

fn stone(f: f32) -> Vec<f32> {
    let mut s = modal(
        1.8,
        &[
            (f, 0.9, 0.31),
            (f * 2.01, 0.35, 0.11),
            (f * 3.005, 0.22, 0.41),
            (f * 3.027, 0.17, 0.48),
            (f * 5.34, 0.13, 0.047),
        ],
    );
    fade_out(&mut s, 0.3);
    shape(s, |t| (t / 0.004).min(1.0))
}

/// Trim subsonic energy and lead into the downbeat with a pickup. Both the
/// room and filter state have wrapped already. Pickup lengths in samples put
/// each join where both channels are moving gently between transients.
fn finish(mut mix: St, pickup: usize) -> St {
    for channel in [&mut mix.l, &mut mix.r] {
        *channel = filter_loop(channel, Band::High, 0.707, 22.0);
        channel.rotate_right(pickup);
    }
    mix
}

/// The Undertow. D Phrygian with raised sixth, as in the field music. Sixteen
/// bars of 12/8 at 96 dotted quarters/min, pulling against the bass in 3+3+2+2+2.
pub fn highwater() -> St {
    const Q: usize = 10_000;
    let note = |d, oct| pitch(36.708, &[0, 1, 3, 5, 7, 9, 10], d, oct);
    let mut rng = Rng::new(0x71de);
    let mut mix = St::new(16 * 12 * Q);
    for (b, root) in [0, 0, 3, 1, 0, 2, 6, 4, 3, 5, 1, 1, 0, 3, 6, 1].into_iter().enumerate() {
        let at = |q| (12 * b + q) * Q;
        let thin = (8..10).contains(&b);
        let fill = b % 4 == 3;
        for (q, f, amp, pan) in [
            (0, 61., 0.56, 0.),
            (3, 115., 0.37, -0.3),
            (6, 72., 0.5, 0.1),
            (8, 151., 0.33, 0.35),
            (10, 106., 0.36, -0.35),
        ] {
            if !thin || q == 0 {
                mix.place(&drum(f, &mut rng), at(q), amp, pan, true);
            }
        }
        if fill {
            for i in 0..5 {
                let ghost = drum(128. + i as f32 * 11., &mut rng);
                mix.place(&ghost, at(9) + (i + 1) * Q / 2, 0.10 + 0.044 * i as f32, 0.45, true);
            }
        }
        for (q, d) in [(0, root), (3, root + 4), (6, root), (9, root - 1)] {
            if !thin || q % 6 == 0 {
                mix.place(&bass(note(d, 1), if thin { 0.85 } else { 0.39 }), at(q), 0.24, 0., true);
            }
        }
        if b >= 4 {
            for (d, pan) in [(root + 4, -0.55), (root + 8, 0.55)] {
                mix.place(&pad(note(d, 2), 2.35, 0.54, 0.66), at(0), 0.145, pan, true);
            }
        }
        let figure = if b % 2 == 0 {
            [4, 3, 7, 4, 8, 7]
        } else {
            [4, 6, 7, 3, 4, 1]
        };
        for (q, offset) in [0, 2, 3, 5, 7, 10].into_iter().zip(figure) {
            let stone = stone(note(root + offset, 2));
            mix.place(&stone, at(q), if q % 3 == 0 { 0.29 } else { 0.19 }, -0.39, true);
            mix.place(&stone, at(q + 2) + Q / 2, 0.07, 0.61, true);
        }
        if !thin && b >= 2 {
            for q in 0..12 {
                mix.place(
                    &shaker(&mut rng),
                    at(q) + 360,
                    if q % 3 == 0 { 0.14 } else { 0.065 },
                    0.43,
                    true,
                );
            }
        }
    }
    // Two calls, an exposed response across the break, then a descending answer.
    for (start, length, d) in [
        (16, 5, 3),
        (21, 2, 4),
        (23, 8, 7),
        (33, 6, 6),
        (53, 3, 4),
        (56, 3, 7),
        (59, 9, 9),
        (69, 3, 7),
        (72, 10, 6),
        (97, 7, 3),
        (105, 3, 4),
        (108, 10, 5),
        (118, 5, 3),
        (141, 3, 6),
        (144, 9, 8),
        (154, 4, 7),
        (159, 6, 4),
        (165, 9, 3),
        (175, 9, 1),
    ] {
        let voice = reed(note(d, 3), length as f32 * Q as f32 / SR - 0.09);
        mix.place(&voice, start * Q, 0.245, 0.14, true);
    }
    finish(reverb(&mix, 1.65, 0.4, 0.19, true), 32_600)
}

/// Occultation. E Lydian with the third lowered, a shadow of the galaxy palette.
/// Sixteen bars in 5/4 at 96 bpm; a slow glass line over a rotating stone pulse.
pub fn orbit() -> St {
    const Q: usize = 15_000;
    let note = |d, oct| pitch(41.203, &[0, 2, 3, 6, 7, 9, 11], d, oct);
    let mut rng = Rng::new(0x0b17);
    let mut mix = St::new(16 * 10 * Q);
    for (b, root) in [0, 0, 2, 2, 5, 4, 1, 1, 0, 0, 4, 5, 2, 1, 4, 4].into_iter().enumerate() {
        let at = |q| (10 * b + q) * Q;
        for (d, pan) in [(root, -0.45), (root + 4, 0.52), (root + 8, -0.22)] {
            mix.place(&pad(note(d, 2), 2.9, 0.75, 1.15), at(0), 0.19, pan, true);
        }
        let sub = tone(
            3.35,
            |_| note(root, 0),
            |t| (t / 0.22).min(1.) * ((3.35 - t) / 0.48).min(1.),
        );
        mix.place(&sub, at(0), 0.21, 0., true);
        let pan = if b % 2 == 0 { 0.48 } else { -0.48 };
        let line = [4, 8, 7, 4, 11, 8, 7, 4, 8, 7];
        for q in 0..10 {
            if (12..14).contains(&b) && q % 3 != 0 {
                continue;
            }
            let d = root + line[(q + 3 * (b % 4)) % 10];
            let tap = stone(note(d, 2));
            let amp = if matches!(q, 0 | 3 | 6 | 8) { 0.25 } else { 0.115 };
            mix.place(&tap, at(q), amp, pan, true);
            mix.place(&tap, at(q + 1) + Q / 2, 0.37 * amp, -pan, true);
        }
        for q in [0, 3, 6, 8] {
            if (12..14).contains(&b) && q != 0 {
                continue;
            }
            let f = if q == 0 || q == 6 { 57. } else { 105. };
            mix.place(&drum(f, &mut rng), at(q), 0.39, 0., true);
            if (3..12).contains(&b) {
                mix.place(&bass(note(root, 1), 0.265), at(q + 1), 0.135, -0.08, true);
            }
        }
    }
    for (start, len, d) in [
        (2, 6, 4),
        (8, 3, 8),
        (11, 7, 7),
        (22, 7, 6),
        (31, 5, 4),
        (42, 4, 5),
        (46, 3, 9),
        (49, 8, 8),
        (58, 4, 6),
        (65, 9, 4),
        (81, 5, 7),
        (86, 4, 8),
        (90, 8, 11),
        (101, 6, 10),
        (107, 8, 9),
        (121, 9, 6),
        (131, 7, 5),
        (142, 8, 4),
        (152, 8, 1),
    ] {
        mix.place(
            &glass(note(d, 3), len as f32 * Q as f32 / SR),
            start * Q,
            0.19,
            0.08,
            true,
        );
    }
    finish(reverb(&mix, 2.8, 0.52, 0.27, true), 43_700)
}
