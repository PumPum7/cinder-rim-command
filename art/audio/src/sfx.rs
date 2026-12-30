//! One-shot effects. Each function takes a variation number and returns mono samples.
//!
//! Design rules, so nothing drifts towards a familiar film sound:
//! - No falling sine or saw sweeps in the mid or high range (the stock "laser").
//! - League weapons are cold and pneumatic: a click, two struck-tube tones that glide
//!   slightly *up*, and a short breath of air.
//! - Synod weapons are hot: a furnace chuff of darkening noise, a saturated thud and
//!   ember crackle.
use crate::dsp::*;

#[derive(Clone, Copy)]
pub enum Kind {
    Line,
    Skirmisher,
    Heavy,
    Walker,
    Breacher,
    Carrier,
    Siege,
}

fn finish(buf: Vec<f32>) -> Vec<f32> {
    // Remove any offset, then half a millisecond in, trim silence and a short fade out.
    let mut buf = filter(&buf, Band::High, 0.7, |_| 25.0);
    let n = secs(0.0005);
    for i in 0..n.min(buf.len()) {
        buf[i] *= i as f32 / n as f32;
    }
    let top = peak(&buf);
    while buf.len() > secs(0.02) && buf.last().is_some_and(|s| s.abs() < top * 0.002) {
        buf.pop();
    }
    fade_out(&mut buf, 0.012);
    buf
}

/// Six-second strafe. Two staggered impellers and turbulent air crossing overhead;
/// keep the high band free for the individual shell impacts from the simulation.
pub fn gunship_run() -> Vec<f32> {
    let mut rng = Rng::new(0x71de);
    let mut out = vec![];
    for (offset, hz) in [(0.0, 76.0), (0.09, 79.0)] {
        let engine = harmonic(5.9, |t| hz * (1.0 - 0.19 * ((t - 2.96) * 2.3).tanh()), 6, 1.35, false);
        let blades = shape(engine, |t| 0.29 + 0.11 * (TAU * 14.0 * t).cos());
        add(&mut out, &blades, secs(offset), 1.0);
    }
    let wake = filter(&noise(6., &mut rng), Band::Mid, 0.7, |t| 270. + 1260. / (1. + (t - 3.08).powi(2)));
    add(&mut out, &wake, 0, 1.6);
    finish(shape(out, |t| {
        let range = 1.0 + ((t - 3.0) * 1.23).powi(2);
        (t / 0.36).min(1.0) * ((6.0 - t) / 0.8).min(1.0) / range.sqrt()
    }))
}

struct LeagueGun {
    dur: f32,
    tubes: [(f32, f32); 2],
    air: (f32, f32, f32),
    sub: (f32, f32),
    taps: u32,
}

pub fn fire_league(kind: Kind, variant: u32) -> Vec<f32> {
    let gun = match kind {
        Kind::Line => LeagueGun { dur: 0.30, tubes: [(520.0, 0.045), (1370.0, 0.028)], air: (1800.0, 0.07, 0.5), sub: (0.0, 0.0), taps: 1 },
        Kind::Skirmisher => LeagueGun { dur: 0.22, tubes: [(810.0, 0.028), (2140.0, 0.018)], air: (2600.0, 0.04, 0.4), sub: (0.0, 0.0), taps: 2 },
        Kind::Heavy => LeagueGun { dur: 0.55, tubes: [(190.0, 0.11), (470.0, 0.07)], air: (900.0, 0.16, 0.7), sub: (95.0, 0.6), taps: 1 },
        Kind::Breacher => LeagueGun { dur: 0.30, tubes: [(260.0, 0.035), (1190.0, 0.021)], air: (3400.0, 0.06, 3.2), sub: (122.0, 0.95), taps: 1 },
        Kind::Carrier => LeagueGun { dur: 0.26, tubes: [(355.0, 0.035), (930.0, 0.018)], air: (1420.0, 0.05, 0.9), sub: (164.0, 0.45), taps: 3 },
        Kind::Siege => LeagueGun { dur: 0.95, tubes: [(149.0, 0.13), (414.0, 0.045)], air: (1250.0, 0.21, 2.4), sub: (68.0, 1.1), taps: 1 },
        Kind::Walker => LeagueGun { dur: 1.0, tubes: [(110.0, 0.22), (290.0, 0.14)], air: (600.0, 0.30, 0.9), sub: (52.0, 1.0), taps: 1 },
    };
    let mut rng = Rng::new(0x1EA6 + kind as u64 * 97 + variant as u64 * 7919);
    let mut out = Vec::new();
    for tap in 0..gun.taps {
        let tune = rng.jitter(0.05) * (1.0 + 0.06 * tap as f32);
        let mut shot = vec![0.0; secs(gun.dur)];
        for (i, (f, tau)) in gun.tubes.into_iter().enumerate() {
            let f = f * tune * rng.jitter(0.02);
            // The pitch settles upwards as the pressure equalises.
            let glide = move |t: f32| f * (1.0 + 0.12 * (1.0 - (-t / 0.012).exp()));
            add(&mut shot, &tone(gun.dur, glide, pluck(0.0008, tau)), 0, if i == 0 { 0.9 } else { 0.5 });
        }
        let click = filter(&noise(0.004, &mut rng), Band::High, 0.7, |_| 3000.0);
        add(&mut shot, &shape(click, |t| 1.0 - t / 0.004), 0, 0.7);
        let (fc, tau, gain) = gun.air;
        let air = filter(&noise(gun.dur, &mut rng), Band::Mid, 1.2, |_| fc * tune);
        add(&mut shot, &shape(air, pluck(0.002, tau)), 0, gain);
        if gun.sub.1 > 0.0 {
            let (f, gain) = gun.sub;
            add(&mut shot, &tone(gun.dur, |_| f * tune, pluck(0.004, gun.tubes[0].1 * 1.3)), 0, gain);
        }
        add(&mut out, &shot, secs(0.055) * tap as usize, 1.0 - 0.3 * tap as f32);
    }
    finish(out)
}

struct SynodGun {
    dur: f32,
    chuff: (f32, f32, f32),
    thud: (f32, f32, f32),
    embers: (f32, f32),
    flutter: (f32, f32),
}

pub fn fire_synod(kind: Kind, variant: u32) -> Vec<f32> {
    let gun = match kind {
        Kind::Line => SynodGun { dur: 0.32, chuff: (4200.0, 450.0, 0.06), thud: (140.0, 0.05, 0.9), embers: (180.0, 0.09), flutter: (0.0, 0.0) },
        Kind::Skirmisher => SynodGun { dur: 0.20, chuff: (6000.0, 1200.0, 0.03), thud: (210.0, 0.03, 0.5), embers: (260.0, 0.05), flutter: (0.0, 0.0) },
        Kind::Heavy => SynodGun { dur: 0.60, chuff: (3000.0, 300.0, 0.20), thud: (90.0, 0.09, 1.0), embers: (140.0, 0.25), flutter: (34.0, 0.6) },
        Kind::Breacher => SynodGun { dur: 0.38, chuff: (8100.0, 780.0, 0.09), thud: (109.0, 0.05, 1.2), embers: (750.0, 0.07), flutter: (0.0, 0.0) },
        Kind::Carrier => SynodGun { dur: 0.42, chuff: (4600.0, 650.0, 0.13), thud: (160.0, 0.06, 0.9), embers: (250.0, 0.11), flutter: (18.0, 0.95) },
        Kind::Siege => SynodGun { dur: 1.0, chuff: (3700.0, 140.0, 0.32), thud: (66.0, 0.14, 1.3), embers: (320.0, 0.22), flutter: (0.0, 0.0) },
        Kind::Walker => SynodGun { dur: 1.30, chuff: (2400.0, 180.0, 0.40), thud: (46.0, 0.25, 1.4), embers: (120.0, 0.50), flutter: (21.0, 0.4) },
    };
    let mut rng = Rng::new(0x5E0D + kind as u64 * 131 + variant as u64 * 6007);
    let tune = rng.jitter(0.07);
    let (f0, f1, tau) = gun.chuff;
    let sweep = move |t: f32| f1 + (f0 * tune - f1) * (-t / (tau * 0.6)).exp();
    let (rate, depth) = gun.flutter;
    let chuff = shape(filter(&noise(gun.dur, &mut rng), Band::Low, 0.9, sweep), |t| {
        pluck(0.002, tau)(t) * (1.0 - depth * 0.5 * (1.0 - (TAU * rate * t).cos()))
    });
    let (f, thud_tau, gain) = gun.thud;
    let f = f * tune;
    let thud: Vec<f32> = tone(gun.dur, |t| f * (1.0 + 0.5 * (-t / 0.02).exp()), pluck(0.001, thud_tau))
        .into_iter()
        .map(|s| (s * 2.0).tanh())
        .collect();
    let (ember_rate, ember_tau) = gun.embers;
    let embers = filter(&crackle(gun.dur, ember_rate, &mut rng), Band::High, 0.8, |_| 1500.0);
    let mut out = chuff;
    add(&mut out, &thud, 0, gain * 0.6);
    add(&mut out, &shape(embers, pluck(0.01, ember_tau)), 0, 1.6);
    finish(out)
}

/// Initial fracture, pressure wave and a wider, delayed shower of debris.
pub fn shell_landed(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0x501D + variant as u64);
    let tune = rng.jitter(0.09);
    let split = filter(&noise(0.16, &mut rng), Band::Mid, 0.8, |_| 2500.0);
    let mut out = shape(split, pluck(0.001, 0.021));
    let wave = tone(1.1, |t| tune * (44.0 + 80.0 * (-t / 0.042).exp()), pluck(0.009, 0.19));
    add(&mut out, &wave, secs(0.01), 0.64);
    let roll = filter(&noise(1.65, &mut rng), Band::Low, 1.1, |t| 135.0 + 820.0 * (-t / 0.16).exp());
    add(&mut out, &shape(roll, pluck(0.016, 0.39)), secs(0.021), 4.2);
    let debris = filter(&crackle(1.2, 125.0, &mut rng), Band::Mid, 1.2, |_| 1850.0 * tune);
    add(&mut out, &shape(debris, pluck(0.08, 0.24)), secs(0.14), 1.8);
    finish(out)
}

/// A small pressure injector: seal, air jet, spring return.
pub fn heal(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xAE10 + variant as u64);
    let tune = rng.jitter(0.08);
    let pin = modal(0.055, &[(730.0 * tune, 0.4, 0.009), (2360.0 * tune, 0.24, 0.006)]);
    let jet = filter(&noise(0.31, &mut rng), Band::Mid, 2.4, |t| tune * (1250.0 + 1830.0 * (t * 6.0).min(1.0)));
    let mut out = pin.clone();
    add(&mut out, &shape(jet, pluck(0.03, 0.085)), secs(0.014), 1.5);
    add(&mut out, &pin, secs(0.202), 0.54);
    finish(out)
}

/// A carrier's sliding hatch: the heavy stop comes first when releasing the lock,
/// last when sealing it. A lighter catch marks the other end of the travel.
pub fn hatch(opening: bool, variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xCA70 + variant as u64 + 73 * opening as u64);
    let tune = rng.jitter(0.06);
    let stop = modal(0.38, &[(86.0 * tune, 0.7, 0.065), (282.0 * tune, 0.5, 0.035), (771.0, 0.26, 0.023)]);
    let catch = modal(0.11, &[(483.0 * tune, 0.45, 0.018), (1480.0, 0.25, 0.009)]);
    let rail = filter(&noise(0.26, &mut rng), Band::Mid, 1.3, |t| 470.0 + 2100.0 * t);
    let slide = shape(rail, |t| (TAU * 0.5 * t / 0.26).sin() * (1.0 + 0.4 * (TAU * 38.0 * t).cos()));
    let mut out = Vec::new();
    add(&mut out, &stop, if opening { 0 } else { secs(0.29) }, 1.0);
    add(&mut out, &catch, if opening { secs(0.29) } else { 0 }, 1.0);
    add(&mut out, &slide, secs(0.03), 0.85);
    finish(out)
}

/// Twin ducted fans spool up under a broadening wash of exhaust. The wash
/// crests at two seconds, leaving space for the separate landing gear sound.
pub fn ship_approach(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xD005 + variant as u64);
    let dur = 2.4;
    let spool = |t: f32| (t / 2.0).min(1.0).powi(2);
    let gain = |t: f32| spool(t) * (1.0 - (t - 1.94).max(0.0) / 0.46).powi(2);
    let wash = filter(&noise(dur, &mut rng), Band::Low, 0.8, |t| 260.0 + 1350.0 * spool(t));
    let mut out = shape(wash, |t| gain(t) * (1.0 + 0.25 * (TAU * 13.0 * t).sin()));
    for rate in [74.0, 77.3] {
        let rotor = tone(dur, |t| rate * (1.0 + 0.39 * spool(t)), gain);
        add(&mut out, &rotor, 0, 0.13);
    }
    let intake = filter(&noise(dur, &mut rng), Band::Mid, 6.0, |t| 340.0 + 310.0 * spool(t));
    add(&mut out, &shape(intake, gain), 0, 0.44);
    finish(out)
}

/// Shock absorbers take the weight in two stages; compressed air vents outward.
pub fn ship_arrival(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xD115 + variant as u64);
    let tune = rng.jitter(0.06);
    let gear = modal(0.84, &[(68.0 * tune, 0.71, 0.15), (173.0 * tune, 0.5, 0.08), (612.0, 0.17, 0.042)]);
    let jet = filter(&noise(1.28, &mut rng), Band::Mid, 0.8, |t| 410.0 + 1450.0 * (-t / 0.34).exp());
    let mut out = shape(jet, pluck(0.074, 0.31));
    add(&mut out, &gear, 0, 1.0);
    add(&mut out, &gear, secs(0.118 * tune), 0.6);
    finish(out)
}

/// Paired bursts of the same fluttering narrow-band radio static, not a pitched siren.
pub fn orbital_warning() -> Vec<f32> {
    let mut rng = Rng::new(0x5C4E);
    let mut out = Vec::new();
    for (at, dur) in [(0.0, 0.24), (0.32, 0.53)] {
        let buzz = filter(&noise(dur, &mut rng), Band::Mid, 8.0, |_| 860.0);
        let edge = filter(&noise(dur, &mut rng), Band::Mid, 3.0, |_| 1590.0);
        let mut pulse = buzz;
        add(&mut pulse, &edge, 0, 0.46);
        let alert = shape(pulse, |t| {
            let taper = (t / 0.018).min(1.0) * ((dur - t) / 0.06).min(1.0);
            taper * (0.68 + 0.32 * (TAU * 29.0 * t).cos())
        });
        add(&mut out, &alert, secs(at), 1.0);
    }
    finish(out)
}

/// A sustained electrical arc over a deep pressure front and successive thunder returns.
pub fn orbital_impact(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0x0B17 + variant as u64);
    let arc = filter(&noise(0.57, &mut rng), Band::Mid, 1.3, |t| 740.0 + 2400.0 * t);
    let mut out = shape(arc, |t| pluck(0.006, 0.16)(t) * (0.74 + 0.26 * (TAU * 53.0 * t).cos()));
    let pressure = tone(1.35, |t| 49.0 + 42.0 * (-t / 0.09).exp(), pluck(0.037, 0.29));
    add(&mut out, &pressure, 0, 0.47);
    for (at, level) in [(0.035, 3.3), (0.34, 2.5), (0.69, 1.5)] {
        let boom = filter(&noise(1.72, &mut rng), Band::Low, 1.0, |t| 125.0 + 470.0 * (-t / 0.18).exp());
        add(&mut out, &shape(boom, pluck(0.046, 0.41)), secs(at), level);
    }
    finish(out)
}

/// Brittle snap and a loose sequence of smaller pieces tumbling to a stop.
pub fn cover_collapse(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xC0DE + variant as u64);
    let snap = filter(&noise(0.14, &mut rng), Band::Mid, 0.85, |_| 1810.0);
    let mut out = shape(snap, pluck(0.004, 0.038));
    for n in 0..15 {
        let t = n as f32 / 15.0;
        let at = 0.07 + 0.8 * t + 0.048 * rng.uni();
        let hz = rng.jitter(0.35) * (145.0 + 340.0 * t);
        let chunk = modal(0.18, &[(hz, 0.42, 0.023), (2.79 * hz, 0.21, 0.012)]);
        let grit = filter(&noise(0.12, &mut rng), Band::Mid, 1.0, |_| 5.2 * hz);
        add(&mut out, &chunk, secs(at), 1.0 - t);
        add(&mut out, &shape(grit, pluck(0.002, 0.026)), secs(at), 0.85 - 0.6 * t);
    }
    finish(out)
}

/// A miss striking the ground: a dull thud and scattering grit.
pub fn impact_ground(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0x6E0 + variant as u64 * 311);
    let tune = rng.jitter(0.15);
    let mut out = shape(filter(&noise(0.3, &mut rng), Band::Low, 0.8, |_| 320.0 * tune), pluck(0.001, 0.05));
    let grit = filter(&crackle(0.3, 900.0, &mut rng), Band::Mid, 0.8, |_| 3200.0 * tune);
    add(&mut out, &shape(grit, pluck(0.006, 0.07)), 0, 0.9);
    finish(out)
}

/// A hit on infantry armour: a short, dull knock.
pub fn impact_body(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xB0D + variant as u64 * 733);
    let tune = rng.jitter(0.12);
    let mut out = modal(0.18, &[(240.0 * tune, 1.0, 0.030), (610.0 * tune, 0.5, 0.018), (1490.0 * tune, 0.2, 0.008)]);
    let slap = filter(&noise(0.05, &mut rng), Band::Mid, 0.9, |_| 1100.0 * tune);
    add(&mut out, &shape(slap, pluck(0.0005, 0.012)), 0, 0.8);
    finish(out)
}

/// A hit on walker plating: a clang with an inharmonic ring.
pub fn impact_hull(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0x4011 + variant as u64 * 977);
    let tune = rng.jitter(0.10);
    let partials: Vec<(f32, f32, f32)> = [(410.0, 1.0, 0.30), (973.0, 0.7, 0.22), (1634.0, 0.5, 0.15), (2441.0, 0.35, 0.10), (3597.0, 0.2, 0.06)]
        .into_iter()
        .map(|(f, a, tau)| (f * tune * rng.jitter(0.03), a, tau))
        .collect();
    let mut out = modal(0.7, &partials);
    let click = filter(&noise(0.02, &mut rng), Band::High, 0.7, |_| 2500.0);
    add(&mut out, &shape(click, pluck(0.0003, 0.004)), 0, 1.2);
    finish(out)
}

fn blast(dur: f32, boom_hz: f32, roar_hz: f32, debris: f32, rng: &mut Rng) -> Vec<f32> {
    let tune = rng.jitter(0.08);
    let boom: Vec<f32> = tone(dur, |t| boom_hz * tune * (0.6 + 0.7 * (-t / 0.06).exp()), pluck(0.002, dur * 0.22))
        .into_iter()
        .map(|s| (s * 2.5).tanh())
        .collect();
    let roar = filter(&noise(dur, rng), Band::Low, 0.7, |t| 120.0 + roar_hz * tune * (-t / (dur * 0.18)).exp());
    let mut out = boom;
    add(&mut out, &shape(roar, pluck(0.004, dur * 0.25)), 0, 1.3);
    let bits = filter(&crackle(dur, debris, rng), Band::High, 0.8, |_| 900.0);
    add(&mut out, &shape(bits, |t| (t / (dur * 0.15)).min(1.0) * (-t / (dur * 0.35)).exp()), 0, 1.4);
    out
}

/// A walker round landing: a small blast.
pub fn impact_blast(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xB1A5 + variant as u64 * 389);
    finish(blast(0.7, 85.0, 3500.0, 300.0, &mut rng))
}

/// A walker destroyed: a long blast with a groan of failing metal underneath.
pub fn explosion(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0xE4B + variant as u64 * 211);
    let mut out = blast(2.4, 48.0, 5000.0, 420.0, &mut rng);
    let tune = rng.jitter(0.1);
    let groan = modal(2.4, &[(131.0 * tune, 1.0, 0.9), (207.0 * tune, 0.7, 0.7), (349.0 * tune, 0.4, 0.5), (563.0 * tune, 0.25, 0.3)]);
    add(&mut out, &groan, secs(0.08), 0.35);
    finish(out)
}

/// One walker footfall: weight on the ground, then the joint settling.
pub fn step_walker(variant: u32) -> Vec<f32> {
    let mut rng = Rng::new(0x57E9 + variant as u64 * 499);
    let tune = rng.jitter(0.08);
    let mut out = tone(0.5, |t| 58.0 * tune * (1.0 + 0.4 * (-t / 0.03).exp()), pluck(0.003, 0.09));
    let dirt = filter(&noise(0.3, &mut rng), Band::Low, 0.8, |_| 500.0 * tune);
    add(&mut out, &shape(dirt, pluck(0.002, 0.045)), 0, 0.7);
    let joint = modal(0.3, &[(730.0 * tune, 0.5, 0.05), (1810.0 * tune, 0.3, 0.03)]);
    add(&mut out, &joint, secs(0.06), 0.25);
    let vent = filter(&noise(0.25, &mut rng), Band::High, 0.7, |_| 4000.0);
    add(&mut out, &shape(vent, pluck(0.02, 0.06)), secs(0.09), 0.12);
    finish(out)
}

/// A hollow, slightly nasal signal tone used for rout and rally calls.
fn call(freq: f32, dur: f32) -> Vec<f32> {
    let voice = harmonic(dur, |t| freq * (1.0 + 0.004 * (TAU * 5.5 * t).sin()), 9, 1.3, true);
    let beat = harmonic(dur, |_| freq * 1.012, 5, 1.6, true);
    let mut out = filter(&voice, Band::Mid, 1.5, |_| freq * 3.0);
    add(&mut out, &filter(&beat, Band::Mid, 1.5, |_| freq * 3.0), 0, 0.6);
    shape(out, move |t| (t / 0.03).min(1.0) * ((dur - t) / 0.12).clamp(0.0, 1.0))
}

/// A squad breaks: three falling tones that end on an unresolved step, over a low shudder.
pub fn rout() -> Vec<f32> {
    let mut rng = Rng::new(0x2007);
    let mut out = Vec::new();
    for (i, (f, len)) in [(392.0, 0.34), (349.2, 0.34), (277.2, 0.75)].into_iter().enumerate() {
        add(&mut out, &call(f, len), secs(0.3) * i, 0.8);
    }
    let shudder = filter(&noise(1.5, &mut rng), Band::Low, 0.8, |_| 180.0);
    add(&mut out, &shape(shudder, |t| (t / 0.5).min(1.0) * ((1.5 - t) / 0.8).clamp(0.0, 1.0)), 0, 0.5);
    finish(out)
}

/// A squad recovers: two rising tones.
pub fn rally() -> Vec<f32> {
    let mut out = Vec::new();
    add(&mut out, &call(293.7, 0.28), 0, 0.8);
    add(&mut out, &call(392.0, 0.5), secs(0.24), 0.8);
    finish(out)
}

/// A struck metal bar with the overtones of a free bar.
pub fn bar(freq: f32, dur: f32, bright: f32) -> Vec<f32> {
    let mut out = modal(
        dur,
        &[
            (freq, 1.0, dur * 0.30),
            (freq * 2.756, 0.45 * bright, dur * 0.14),
            (freq * 5.404, 0.25 * bright, dur * 0.07),
            (freq * 8.933, 0.12 * bright, dur * 0.035),
        ],
    );
    fade_out(&mut out, dur * 0.2);
    out
}

/// Objective taken by the player: three bars rising in fourths, left ringing.
pub fn objective_won() -> Vec<f32> {
    let mut out = Vec::new();
    for (i, f) in [293.7, 392.0, 523.3].into_iter().enumerate() {
        add(&mut out, &bar(f, 1.4, 1.0), secs(0.13) * i, 0.7);
        add(&mut out, &bar(f * 2.0, 0.9, 0.6), secs(0.13) * i, 0.25);
    }
    finish(out)
}

/// Objective taken by the enemy: two low bars a tritone apart, falling.
pub fn objective_lost() -> Vec<f32> {
    let mut out = Vec::new();
    add(&mut out, &bar(293.7, 1.3, 0.7), 0, 0.8);
    add(&mut out, &bar(207.7, 1.6, 0.7), secs(0.22), 0.8);
    add(&mut out, &tone(1.6, |_| 73.4, pluck(0.02, 0.5)), secs(0.22), 0.5);
    finish(out)
}

fn blip(freq: f32, dur: f32, tau: f32) -> Vec<f32> {
    modal(dur, &[(freq, 1.0, tau), (freq * 1.5, 0.35, tau * 0.7), (freq * 2.756, 0.15, tau * 0.4)])
}

pub fn ui(name: &str) -> Vec<f32> {
    let mut rng = Rng::new(0x71);
    let mut out = Vec::new();
    match name {
        "click" => {
            add(&mut out, &blip(1900.0, 0.05, 0.008), 0, 0.8);
            let tick = filter(&noise(0.003, &mut rng), Band::High, 0.7, |_| 4000.0);
            add(&mut out, &tick, 0, 0.4);
        }
        "hover" => add(&mut out, &blip(2600.0, 0.03, 0.005), 0, 0.6),
        "select" => add(&mut out, &blip(660.0, 0.16, 0.035), 0, 0.8),
        "order" => {
            add(&mut out, &blip(520.0, 0.08, 0.018), 0, 0.8);
            add(&mut out, &blip(780.0, 0.14, 0.03), secs(0.07), 0.8);
        }
        "deny" => {
            for i in 0..2 {
                let buzz = harmonic(0.07, |_| 155.0, 7, 1.2, true);
                add(&mut out, &shape(buzz, |t| (t / 0.004).min(1.0) * ((0.07 - t) / 0.015).clamp(0.0, 1.0)), secs(0.1) * i, 0.6);
            }
        }
        "pause" => {
            add(&mut out, &blip(440.0, 0.12, 0.03), 0, 0.7);
            add(&mut out, &blip(330.0, 0.2, 0.05), secs(0.09), 0.7);
        }
        "resume" => {
            add(&mut out, &blip(330.0, 0.12, 0.03), 0, 0.7);
            add(&mut out, &blip(440.0, 0.2, 0.05), secs(0.09), 0.7);
        }
        "open" => {
            let swish = filter(&noise(0.18, &mut rng), Band::Mid, 1.0, |t| 900.0 + 9000.0 * t);
            add(&mut out, &shape(swish, |t| (t / 0.06).min(1.0) * ((0.18 - t) / 0.1).clamp(0.0, 1.0)), 0, 0.5);
            add(&mut out, &blip(880.0, 0.2, 0.04), secs(0.1), 0.5);
        }
        // A lasting decision is waiting: three slow bars, deliberately not cheerful.
        "decision" => {
            for (i, f) in [220.0, 293.7, 311.1].into_iter().enumerate() {
                add(&mut out, &bar(f, 1.5, 0.8), secs(0.28) * i, 0.7);
            }
        }
        other => panic!("unknown interface sound {other}"),
    }
    finish(out)
}
