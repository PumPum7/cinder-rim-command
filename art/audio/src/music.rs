//! Music, stings and ambience. Original compositions; see docs/audio.md for the scores.
//!
//! Instruments are all synthesised here: struck bars, a hollow reed, a filtered pulse
//! bass, skin drums, a shaker, a soft pad and a glass tone. No strings, brass or choir.
use crate::dsp::*;
use crate::sfx::bar;

mod tide;
pub use tide::{highwater, orbit};

/// Frequency of a scale degree. Degrees past the scale length climb an octave.
fn pitch(root: f32, scale: &[i32], degree: i32, octave: i32) -> f32 {
    let n = scale.len() as i32;
    let semis = scale[degree.rem_euclid(n) as usize] + 12 * (degree.div_euclid(n) + octave);
    root * 2f32.powf(semis as f32 / 12.0)
}

fn reed(freq: f32, dur: f32) -> Vec<f32> {
    let raw = harmonic(dur + 0.25, |t| freq * (1.0 + 0.005 * (t / 0.4).min(1.0) * (TAU * 4.7 * t).sin()), 11, 1.4, true);
    let body = filter(&raw, Band::Low, 1.2, |_| (freq * 5.0).min(6000.0));
    shape(body, move |t| (t / 0.04).min(1.0) * ((dur + 0.25 - t) / 0.25).clamp(0.0, 1.0))
}

fn bass(freq: f32, dur: f32) -> Vec<f32> {
    let raw = harmonic(dur + 0.05, |_| freq, 40, 1.0, false);
    let voiced = filter(&raw, Band::Low, 2.0, |t| freq * (3.0 + 8.0 * (-t / 0.09).exp()));
    shape(voiced, move |t| (t / 0.005).min(1.0) * ((dur + 0.05 - t) / 0.05).clamp(0.0, 1.0))
}

fn drum(freq: f32, rng: &mut Rng) -> Vec<f32> {
    let mut out = tone(0.45, |t| freq * (1.0 + 0.25 * (-t / 0.025).exp()), pluck(0.001, 0.11));
    add(&mut out, &tone(0.3, |_| freq * 1.59, pluck(0.001, 0.05)), 0, 0.4);
    let skin = filter(&noise(0.05, rng), Band::Mid, 0.8, |_| freq * 9.0);
    add(&mut out, &shape(skin, pluck(0.0005, 0.01)), 0, 0.5);
    fade_out(&mut out, 0.05);
    out
}

fn shaker(rng: &mut Rng) -> Vec<f32> {
    let grains = filter(&noise(0.07, rng), Band::High, 0.8, |_| 6500.0);
    shape(grains, pluck(0.004, 0.014))
}

fn pad(freq: f32, dur: f32, attack: f32, release: f32) -> Vec<f32> {
    let total = dur + release;
    let mut out = vec![0.0; secs(total)];
    for detune in [0.997, 1.0, 1.004] {
        add(&mut out, &harmonic(total, |_| freq * detune, 8, 1.7, false), 0, 0.33);
    }
    let soft = filter(&out, Band::Low, 0.7, |_| (freq * 4.0).min(3000.0));
    shape(soft, move |t| (t / attack).min(1.0) * ((total - t) / release).clamp(0.0, 1.0))
}

fn glass(freq: f32, dur: f32) -> Vec<f32> {
    let total = dur + 1.2;
    let mut out = tone(total, |_| freq, |_| 1.0);
    add(&mut out, &tone(total, |_| freq * 3.01, |_| 0.12), 0, 1.0);
    shape(out, move |t| {
        (t / 0.35).min(1.0) * ((total - t) / 1.2).clamp(0.0, 1.0) * (1.0 - 0.15 * (1.0 - (TAU * 3.1 * t).cos()) * 0.5)
    })
}

/// Battle track. 7/8 grouped 2+2+3 at 264 quavers a minute, 32 bars, D Phrygian with a
/// raised sixth, harmony in stacked fourths. The form is in docs/audio.md.
pub fn battle() -> St {
    const SCALE: [i32; 7] = [0, 1, 3, 5, 7, 9, 10];
    const D1: f32 = 36.708;
    let quaver = 10_909usize;
    let bar_len = quaver * 7;
    let mut mix = St::new(bar_len * 32);
    let mut rng = Rng::new(0xBA77);
    // Root degree of each four-bar phrase.
    let roots = [0, 0, 2, 1, 0, 3, 1, 4];
    let q = |n: f32| n * quaver as f32 / SR;

    for b in 0..32usize {
        let at = |eighth: f32| b * bar_len + (eighth * quaver as f32) as usize;
        let phrase = b / 4;
        let root = roots[phrase];
        let breakdown = (24..28).contains(&b);
        let last_of_phrase = b % 4 == 3;

        // Drums: low, high, low on the 2+2+3 pulse, and a rising fill to end each phrase.
        if !breakdown {
            for (eighth, f, gain) in [(0.0, 82.0, 1.0), (2.0, 123.0, 0.7), (4.0, 82.0, 0.85)] {
                mix.place(&drum(f, &mut rng), at(eighth), 0.38 * gain, -0.1, true);
            }
            if b % 2 == 1 && !last_of_phrase {
                mix.place(&drum(164.0, &mut rng), at(6.0), 0.3, 0.3, true);
            }
            if last_of_phrase {
                for i in 0..6 {
                    let f = 98.0 * 2f32.powf(i as f32 / 8.0);
                    mix.place(&drum(f, &mut rng), at(4.0 + i as f32 * 0.5), 0.28 + 0.04 * i as f32, -0.4 + 0.16 * i as f32, true);
                }
            }
        } else if b % 2 == 0 {
            mix.place(&drum(62.0, &mut rng), at(0.0), 0.5, 0.0, true);
        }
        if b >= 4 && !(24..26).contains(&b) {
            for e in 0..7 {
                let accent = if matches!(e, 0 | 2 | 4) { 1.0 } else { 0.55 };
                mix.place(&shaker(&mut rng), at(e as f32), 0.15 * accent, 0.5, true);
            }
        }

        // Bass: sparse in the opening and the breakdown, driving elsewhere.
        if b < 4 || breakdown {
            mix.place(&bass(pitch(D1, &SCALE, root, 1), q(5.0)), at(0.0), 0.24, 0.0, true);
        } else {
            for (eighth, len, degree) in [(0.0, 1.8, 0), (2.0, 0.8, 0), (4.0, 1.8, 4), (6.0, 0.8, -1)] {
                mix.place(&bass(pitch(D1, &SCALE, root + degree, 1), q(len)), at(eighth), 0.24, 0.0, true);
            }
        }

        // Bar ostinato: root, fourth, seventh, so every bar spells a stack of fourths.
        if !breakdown {
            let figure = if b % 2 == 0 { [0, 3, 6, 3, 4, 7, 3] } else { [0, 3, 6, 3, 7, 4, 3] };
            for (e, degree) in figure.into_iter().enumerate() {
                let accent = if matches!(e, 0 | 2 | 4) { 1.0 } else { 0.6 };
                let f = pitch(D1, &SCALE, root + degree, 3);
                mix.place(&bar(f, 0.9, 0.8), at(e as f32), 0.3 * accent, -0.35, true);
                if (16..24).contains(&b) {
                    mix.place(&bar(f * 2.0, 0.6, 0.5), at(e as f32), 0.1 * accent, 0.45, true);
                }
            }
        }

        // Pad: one stack of fourths for each phrase, from the second section on.
        if b >= 8 && b % 4 == 0 {
            for (i, degree) in [0, 3, 6].into_iter().enumerate() {
                let f = pitch(D1, &SCALE, root + degree, 2);
                mix.place(&pad(f, q(27.0), 0.6, 0.5), at(0.0), 0.17, -0.5 + 0.5 * i as f32, true);
            }
        }
    }

    // Reed melody: `(start quaver, length, degree)` within each four-bar phrase.
    let melody: [(usize, &[(f32, f32, i32)]); 5] = [
        (2, &[(0.0, 5.0, 4), (5.0, 2.0, 5), (7.0, 4.0, 6), (11.0, 3.0, 5), (14.0, 7.0, 4), (21.0, 3.0, 2), (24.0, 4.0, 3)]),
        (3, &[(0.0, 5.0, 3), (5.0, 2.0, 4), (7.0, 7.0, 5), (14.0, 4.0, 4), (18.0, 3.0, 3), (21.0, 7.0, 1)]),
        (4, &[(0.0, 3.0, 7), (3.0, 2.0, 6), (5.0, 2.0, 5), (7.0, 7.0, 7), (14.0, 3.0, 8), (17.0, 4.0, 7), (21.0, 7.0, 4)]),
        (5, &[(0.0, 5.0, 5), (5.0, 2.0, 6), (7.0, 4.0, 7), (11.0, 3.0, 8), (14.0, 7.0, 9), (21.0, 3.0, 8), (24.0, 4.0, 7)]),
        (7, &[(0.0, 7.0, 8), (7.0, 7.0, 7), (14.0, 7.0, 5), (21.0, 7.0, 4)]),
    ];
    for (phrase, notes) in melody {
        for &(start, len, degree) in notes {
            let at = phrase * 4 * bar_len + (start * quaver as f32) as usize;
            mix.place(&reed(pitch(D1, &SCALE, degree, 3), q(len) - 0.03), at, 0.3, 0.15, true);
        }
    }
    reverb(&mix, 1.4, 0.35, 0.22, true)
}

/// Galaxy track. 5/4 at 60 beats a minute, 12 bars, E Lydian, harmony in stacked fifths.
pub fn galaxy() -> St {
    const SCALE: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
    const E1: f32 = 41.203;
    let beat = 48_000usize;
    let mut mix = St::new(beat * 60);
    let at = |phrase: usize, b: f32| phrase * 10 * beat + (b * beat as f32) as usize;
    let roots = [0, 5, 1, 4, 2, 0];
    // `(beat, length, degree)` for the glass line in each two-bar phrase.
    let lines: [&[(f32, f32, i32)]; 6] = [
        &[(1.0, 3.0, 4), (4.5, 2.0, 8), (7.0, 3.0, 6)],
        &[(0.5, 3.0, 5), (4.0, 2.0, 9), (6.5, 3.5, 7)],
        &[(1.0, 3.0, 8), (4.5, 2.0, 10), (7.0, 3.0, 5)],
        &[(0.5, 3.0, 11), (4.0, 2.0, 8), (6.5, 3.5, 4)],
        &[(1.0, 3.0, 9), (4.5, 2.0, 6), (7.0, 3.0, 3)],
        &[(0.5, 4.0, 3), (5.0, 5.0, 4)],
    ];
    for phrase in 0..6 {
        let root = roots[phrase];
        // Root, fifth and ninth; the last phrase adds the raised fourth on top.
        let mut chord = vec![root, root + 4, root + 8];
        if phrase == 5 {
            chord.push(root + 10);
        }
        for (i, degree) in chord.into_iter().enumerate() {
            let f = pitch(E1, &SCALE, degree, 2);
            mix.place(&pad(f, 9.0, 2.0, 3.0), at(phrase, 0.0), 0.16, -0.6 + 0.4 * i as f32, true);
        }
        let drone = tone(12.0, |_| pitch(E1, &SCALE, root, 1), |t| (t / 3.0).min(1.0) * ((12.0 - t) / 3.0).clamp(0.0, 1.0));
        mix.place(&drone, at(phrase, 0.0), 0.2, 0.0, true);
        for &(b, len, degree) in lines[phrase] {
            mix.place(&glass(pitch(E1, &SCALE, degree, 4), len), at(phrase, b), 0.1, 0.25, true);
        }
        // Tide bell: one high bar with echoes that cross the stereo field and die away.
        for (b, degree) in [(0.0, root + 7), (7.5, root + 4)] {
            let f = pitch(E1, &SCALE, degree, 5);
            for echo in 0..6 {
                let gain = 0.09 * 0.5f32.powi(echo);
                let pan = if echo % 2 == 0 { -0.6 } else { 0.6 };
                mix.place(&bar(f, 2.5, 0.5), at(phrase, b + 0.75 * echo as f32), gain, pan, true);
            }
        }
    }
    reverb(&mix, 3.5, 0.45, 0.4, true)
}

fn faded(mut st: St) -> St {
    fade_out(&mut st.l, 0.5);
    fade_out(&mut st.r, 0.5);
    st
}

/// Victory: the battle key's fourths climb and settle on an open D chord with a ninth.
pub fn victory() -> St {
    const SCALE: [i32; 7] = [0, 1, 3, 5, 7, 9, 10];
    const D1: f32 = 36.708;
    let mut mix = St::new(secs(6.0));
    let mut rng = Rng::new(0x71C);
    for (i, degree) in [0, 3, 6, 9].into_iter().enumerate() {
        let at = secs(0.26) * i;
        mix.place(&bar(pitch(D1, &SCALE, degree, 3), 1.6, 1.0), at, 0.4, -0.4 + 0.25 * i as f32, false);
        mix.place(&drum(82.0 + 20.0 * i as f32, &mut rng), at, 0.35, 0.0, false);
    }
    let land = secs(1.2);
    mix.place(&drum(62.0, &mut rng), land, 0.7, 0.0, false);
    // D, A, E, A: no third, so it reads as resolved without sounding triumphant.
    for (i, semis) in [0, 7, 14, 19].into_iter().enumerate() {
        let f = D1 * 4.0 * 2f32.powf(semis as f32 / 12.0);
        mix.place(&pad(f, 2.2, 0.15, 2.0), land, 0.2, -0.5 + 0.33 * i as f32, false);
        mix.place(&bar(f * 2.0, 3.0, 0.7), land + secs(0.07) * i, 0.22, 0.5 - 0.33 * i as f32, false);
    }
    mix.place(&reed(D1 * 8.0 * 2f32.powf(14.0 / 12.0), 2.0), land, 0.16, 0.1, false);
    faded(reverb(&mix, 2.2, 0.35, 0.3, false))
}

/// Defeat: bars fall and stop on the flattened second, over a low beating semitone.
pub fn defeat() -> St {
    const SCALE: [i32; 7] = [0, 1, 3, 5, 7, 9, 10];
    const D1: f32 = 36.708;
    let mut mix = St::new(secs(7.0));
    let mut rng = Rng::new(0xDEF);
    for (i, degree) in [7, 6, 4, 1].into_iter().enumerate() {
        let at = secs(0.55) * i;
        mix.place(&bar(pitch(D1, &SCALE, degree, 2), 2.4, 0.6), at, 0.4, 0.3 - 0.2 * i as f32, false);
    }
    for at in [0.0, 1.65] {
        mix.place(&drum(55.0, &mut rng), secs(at), 0.6, 0.0, false);
    }
    for (f, pan) in [(D1 * 2.0, -0.4), (D1 * 2.0 * 2f32.powf(1.0 / 12.0), 0.4)] {
        mix.place(&pad(f, 3.0, 1.2, 2.5), secs(0.4), 0.3, pan, false);
    }
    mix.place(&reed(pitch(D1, &SCALE, 1, 2), 2.6), secs(1.65), 0.14, 0.0, false);
    faded(reverb(&mix, 2.8, 0.5, 0.35, false))
}

/// Battlefield ambience: wind over open ground, a low rumble and far-off thuds.
pub fn ambience() -> St {
    let len = 32.0f32;
    let n = secs(len);
    let mut mix = St::new(n);
    let mut rng = Rng::new(0xA3B1);
    // Swells use whole numbers of cycles so that they close at the seam.
    let swell = |cycles: [f32; 3], phase: f32| {
        move |t: f32| {
            let x = t / len * TAU;
            0.55 + 0.2 * (x * cycles[0] + phase).sin() + 0.15 * (x * cycles[1] + phase * 2.0).sin() + 0.1 * (x * cycles[2]).sin()
        }
    };
    for (pan, cycles, phase) in [(-0.8, [2.0, 5.0, 11.0], 0.3), (0.8, [3.0, 4.0, 13.0], 1.7)] {
        let raw = noise(len, &mut rng);
        let wind = shape(filter_loop(&raw, Band::Mid, 0.9, 420.0), swell(cycles, phase));
        let hiss = shape(filter_loop(&raw, Band::Mid, 0.7, 2600.0), swell([cycles[1], cycles[0], 7.0], phase + 1.0));
        let rumble = filter_loop(&noise(len, &mut rng), Band::Low, 0.7, 70.0);
        mix.place(&wind, 0, 0.5, pan, true);
        mix.place(&hiss, 0, 0.08, pan, true);
        mix.place(&rumble, 0, 0.6, pan * 0.4, true);
    }
    for (time, pan) in [(2.1, -0.5), (6.8, 0.6), (9.3, 0.1), (15.4, -0.7), (19.0, 0.4), (24.6, -0.2), (27.9, 0.7)] {
        let f = 45.0 * rng.jitter(0.25);
        let thud = filter(&tone(1.2, |t| f * (1.0 + 0.3 * (-t / 0.05).exp()), pluck(0.02, 0.3)), Band::Low, 0.7, |_| 160.0);
        mix.place(&thud, secs(time), 0.2 * rng.jitter(0.3), pan, true);
    }
    reverb(&mix, 2.5, 0.6, 0.25, true)
}
