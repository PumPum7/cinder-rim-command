//! Level, clipping and loop-seam measurements on finished files.
use crate::wav::Wav;

pub struct Report {
    pub seconds: f32,
    pub channels: usize,
    /// Highest sample, dBFS.
    pub sample_peak: f32,
    /// Highest value after 4x oversampling, dBTP.
    pub true_peak: f32,
    /// Samples at full scale.
    pub clipped: usize,
    /// ITU-R BS.1770 integrated loudness, LUFS. `None` when the file is shorter than one
    /// 400 ms block or nothing passes the gate.
    pub lufs: Option<f32>,
    /// Loudest 400 ms block, LUFS.
    pub momentary_max: f32,
    pub rms: f32,
    /// Mean sample value, as a share of full scale.
    pub dc: f32,
    /// First and last sample, dBFS: a one-shot that starts or ends far from zero clicks.
    pub first: f32,
    pub last: f32,
    pub seam: Option<Seam>,
}

pub struct Seam {
    /// Jump from the last sample to the first, dBFS.
    pub step: f32,
    /// The same jump divided by the 99.9th percentile of ordinary sample-to-sample steps.
    pub step_ratio: f32,
    /// Change of slope across the seam divided by the 99.9th percentile inside the file.
    pub bend_ratio: f32,
    /// Level of the first 100 ms minus the level of the last 100 ms, dB.
    pub level_jump: f32,
}

fn db(x: f64) -> f32 {
    (20.0 * x.max(1e-10).log10()) as f32
}

struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// K-weighting for 48 kHz from BS.1770.
fn k_weight(x: &[f64]) -> Vec<f64> {
    let mut shelf = Biquad {
        b: [1.53512485958697, -2.69169618940638, 1.19839281085285],
        a: [-1.69065929318241, 0.73248077421585],
        z: [0.0; 2],
    };
    let mut highpass = Biquad { b: [1.0, -2.0, 1.0], a: [-1.99004745483398, 0.99007225036621], z: [0.0; 2] };
    x.iter().map(|&s| highpass.tick(shelf.tick(s))).collect()
}

fn loudness(channels: &[Vec<f64>], rate: u32) -> (Option<f32>, f32) {
    let block = (rate as usize * 2) / 5;
    let hop = block / 4;
    let weighted: Vec<Vec<f64>> = channels.iter().map(|c| k_weight(c)).collect();
    let n = weighted[0].len();
    let mut powers = Vec::new();
    let mut start = 0;
    while start + block <= n {
        let p: f64 = weighted.iter().map(|c| c[start..start + block].iter().map(|s| s * s).sum::<f64>() / block as f64).sum();
        powers.push(p);
        start += hop;
    }
    let lufs = |p: f64| -0.691 + 10.0 * p.max(1e-12).log10();
    let momentary = powers.iter().fold(f64::MIN, |m, &p| m.max(lufs(p))) as f32;
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let above: Vec<f64> = powers.iter().copied().filter(|&p| lufs(p) > -70.0).collect();
    if above.is_empty() {
        return (None, momentary);
    }
    let gate = lufs(mean(&above)) - 10.0;
    let kept: Vec<f64> = above.into_iter().filter(|&p| lufs(p) > gate).collect();
    if kept.is_empty() {
        return (None, momentary);
    }
    (Some(lufs(mean(&kept)) as f32), momentary)
}

/// Highest absolute value between samples, by 4x windowed-sinc interpolation.
fn true_peak(x: &[f64]) -> f64 {
    const HALF: isize = 12;
    let mut taps = Vec::new();
    for phase in 1..4 {
        let frac = phase as f64 / 4.0;
        let row: Vec<f64> = (-HALF + 1..=HALF)
            .map(|k| {
                let d = k as f64 - frac;
                let window = 0.5 + 0.5 * (std::f64::consts::PI * d / HALF as f64).cos();
                (std::f64::consts::PI * d).sin() / (std::f64::consts::PI * d) * window
            })
            .collect();
        taps.push(row);
    }
    let mut peak = x.iter().fold(0.0f64, |m, s| m.max(s.abs()));
    let n = x.len() as isize;
    for i in 0..n {
        // Only look between samples that are already loud; it cannot peak elsewhere.
        if x[i as usize].abs() < peak * 0.5 {
            continue;
        }
        for row in &taps {
            let mut s = 0.0;
            for (j, &t) in row.iter().enumerate() {
                let idx = i + j as isize - HALF + 1;
                if idx >= 0 && idx < n {
                    s += x[idx as usize] * t;
                }
            }
            peak = peak.max(s.abs());
        }
    }
    peak
}

fn percentile(mut v: Vec<f64>, p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * p) as usize]
}

fn seam(channels: &[Vec<f64>], rate: u32) -> Seam {
    let mut worst = Seam { step: -200.0, step_ratio: 0.0, bend_ratio: 0.0, level_jump: 0.0 };
    for x in channels {
        let n = x.len();
        let steps: Vec<f64> = x.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        let bends: Vec<f64> = x.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).collect();
        let step = (x[0] - x[n - 1]).abs();
        let bend = (x[1] - 2.0 * x[0] + x[n - 1]).abs().max((x[0] - 2.0 * x[n - 1] + x[n - 2]).abs());
        let window = rate as usize / 10;
        let rms = |s: &[f64]| (s.iter().map(|v| v * v).sum::<f64>() / s.len() as f64).sqrt();
        let jump = db(rms(&x[..window])) - db(rms(&x[n - window..]));
        worst.step = worst.step.max(db(step));
        worst.step_ratio = worst.step_ratio.max((step / percentile(steps, 0.999).max(1e-9)) as f32);
        worst.bend_ratio = worst.bend_ratio.max((bend / percentile(bends, 0.999).max(1e-9)) as f32);
        if jump.abs() > worst.level_jump.abs() {
            worst.level_jump = jump;
        }
    }
    worst
}

pub fn measure(wav: &Wav, looped: bool) -> Report {
    let channels: Vec<Vec<f64>> =
        wav.channels.iter().map(|c| c.iter().map(|&s| s as f64 / 32768.0).collect()).collect();
    let all = || channels.iter().flatten();
    let count = all().count() as f64;
    let (lufs, momentary_max) = loudness(&channels, wav.rate);
    let edge = |i: usize| db(channels.iter().fold(0.0f64, |m, c| m.max(c[i].abs())));
    let frames = channels[0].len();
    Report {
        seconds: frames as f32 / wav.rate as f32,
        channels: channels.len(),
        sample_peak: db(all().fold(0.0f64, |m, s| m.max(s.abs()))),
        true_peak: db(channels.iter().fold(0.0f64, |m, c| m.max(true_peak(c)))),
        clipped: wav.channels.iter().flatten().filter(|&&s| s >= 32767 || s <= -32767).count(),
        lufs,
        momentary_max,
        rms: db((all().map(|s| s * s).sum::<f64>() / count).sqrt()),
        dc: (all().sum::<f64>() / count) as f32,
        first: edge(0),
        last: edge(frames - 1),
        seam: looped.then(|| seam(&channels, wav.rate)),
    }
}
