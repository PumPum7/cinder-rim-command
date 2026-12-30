//! Oscillators, filters, reverb and buffers. Everything is 48 kHz, f32, deterministic.
pub const SR: f32 = 48_000.0;
pub const TAU: f32 = std::f32::consts::TAU;

/// SplitMix64. The only randomness in the generator.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0 to 1.
    pub fn uni(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    /// -1 to 1.
    pub fn bi(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
    /// 1 ± `pct`.
    pub fn jitter(&mut self, pct: f32) -> f32 {
        1.0 + self.bi() * pct
    }
}

pub fn secs(s: f32) -> usize {
    (s * SR).round() as usize
}

/// Sine with a time-varying frequency and amplitude; `t` is in seconds.
pub fn tone(dur: f32, freq: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut phase = 0.0f32;
    (0..secs(dur))
        .map(|i| {
            let t = i as f32 / SR;
            let s = phase.sin() * amp(t);
            phase = (phase + TAU * freq(t) / SR) % TAU;
            s
        })
        .collect()
}

/// Sum of decaying sines: `(frequency, amplitude, decay time)`.
pub fn modal(dur: f32, partials: &[(f32, f32, f32)]) -> Vec<f32> {
    let mut out = vec![0.0; secs(dur)];
    for &(f, a, tau) in partials {
        if f > SR * 0.45 {
            continue;
        }
        for (i, o) in out.iter_mut().enumerate() {
            let t = i as f32 / SR;
            *o += a * (TAU * f * t).sin() * (-t / tau).exp();
        }
    }
    out
}

pub fn noise(dur: f32, rng: &mut Rng) -> Vec<f32> {
    (0..secs(dur)).map(|_| rng.bi()).collect()
}

/// Sparse random impulses, `rate` per second.
pub fn crackle(dur: f32, rate: f32, rng: &mut Rng) -> Vec<f32> {
    (0..secs(dur)).map(|_| if rng.uni() < rate / SR { rng.bi() } else { 0.0 }).collect()
}

/// Multiplies by a function of time in seconds.
pub fn shape(mut buf: Vec<f32>, f: impl Fn(f32) -> f32) -> Vec<f32> {
    for (i, s) in buf.iter_mut().enumerate() {
        *s *= f(i as f32 / SR);
    }
    buf
}

/// Fast attack, exponential decay.
pub fn pluck(attack: f32, tau: f32) -> impl Fn(f32) -> f32 {
    move |t| (t / attack).min(1.0) * (-t / tau).exp()
}

/// Topology-preserving state-variable filter.
#[derive(Default, Clone, Copy)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// Returns `(low, band, high)`.
    pub fn tick(&mut self, x: f32, fc: f32, q: f32) -> (f32, f32, f32) {
        let g = (std::f32::consts::PI * fc.clamp(10.0, SR * 0.45) / SR).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1, x - k * v1 - v2)
    }
}

#[derive(Clone, Copy)]
pub enum Band {
    Low,
    Mid,
    High,
}

/// Filters with a cutoff that may move over time.
pub fn filter(buf: &[f32], band: Band, q: f32, fc: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut f = Svf::default();
    buf.iter()
        .enumerate()
        .map(|(i, &x)| {
            let (l, b, h) = f.tick(x, fc(i as f32 / SR), q);
            match band {
                Band::Low => l,
                Band::Mid => b,
                Band::High => h,
            }
        })
        .collect()
}

/// Filters a loop so that the filter state is continuous across the seam.
pub fn filter_loop(buf: &[f32], band: Band, q: f32, fc: f32) -> Vec<f32> {
    let twice: Vec<f32> = buf.iter().chain(buf.iter()).copied().collect();
    filter(&twice, band, q, |_| fc)[buf.len()..].to_vec()
}

/// Adds `src` at sample `at`.
pub fn add(dst: &mut Vec<f32>, src: &[f32], at: usize, gain: f32) {
    if dst.len() < at + src.len() {
        dst.resize(at + src.len(), 0.0);
    }
    for (i, &s) in src.iter().enumerate() {
        dst[at + i] += s * gain;
    }
}

pub fn fade_out(buf: &mut [f32], dur: f32) {
    let n = secs(dur).min(buf.len());
    let start = buf.len() - n;
    for i in 0..n {
        let k = 1.0 - i as f32 / n as f32;
        buf[start + i] *= k * k;
    }
}

pub fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0, |m, s| m.max(s.abs()))
}

pub fn from_db(d: f32) -> f32 {
    10f32.powf(d / 20.0)
}

/// Band-limited sawtooth-like tone built from sines, with `tilt` setting how fast
/// harmonics fall off (1 is a sawtooth) and `odd` keeping only odd harmonics.
pub fn harmonic(dur: f32, freq: impl Fn(f32) -> f32, max_harmonics: usize, tilt: f32, odd: bool) -> Vec<f32> {
    let mut phase = 0.0f64;
    (0..secs(dur))
        .map(|i| {
            let f = freq(i as f32 / SR);
            let top = ((SR * 0.42 / f) as usize).min(max_harmonics).max(1);
            let mut s = 0.0;
            let mut k = 1;
            while k <= top {
                s += (phase * k as f64).sin() as f32 / (k as f32).powf(tilt);
                k += if odd { 2 } else { 1 };
            }
            phase = (phase + (TAU * f / SR) as f64) % (TAU as f64 * 1024.0);
            s
        })
        .collect()
}

/// Stereo buffer.
pub struct St {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl St {
    pub fn new(len: usize) -> Self {
        Self { l: vec![0.0; len], r: vec![0.0; len] }
    }
    pub fn len(&self) -> usize {
        self.l.len()
    }
    /// Adds a mono sound with constant-power panning (-1 left, 1 right). With `wrap`,
    /// whatever runs past the end continues at the start, which makes a seamless loop.
    pub fn place(&mut self, src: &[f32], at: usize, gain: f32, pan: f32, wrap: bool) {
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let (gl, gr) = (a.cos() * gain, a.sin() * gain);
        let n = self.len();
        for (i, &s) in src.iter().enumerate() {
            let mut j = at + i;
            if j >= n {
                if !wrap {
                    break;
                }
                j %= n;
            }
            self.l[j] += s * gl;
            self.r[j] += s * gr;
        }
    }
    pub fn gain(&mut self, g: f32) {
        self.l.iter_mut().chain(self.r.iter_mut()).for_each(|s| *s *= g);
    }
    pub fn peak(&self) -> f32 {
        peak(&self.l).max(peak(&self.r))
    }
}

struct Comb {
    buf: Vec<f32>,
    pos: usize,
    feedback: f32,
    damp: f32,
    store: f32,
}

impl Comb {
    fn tick(&mut self, x: f32) -> f32 {
        let out = self.buf[self.pos];
        self.store = out * (1.0 - self.damp) + self.store * self.damp;
        self.buf[self.pos] = x + self.store * self.feedback;
        self.pos = (self.pos + 1) % self.buf.len();
        out
    }
}

struct Allpass {
    buf: Vec<f32>,
    pos: usize,
}

impl Allpass {
    fn tick(&mut self, x: f32) -> f32 {
        let delayed = self.buf[self.pos];
        self.buf[self.pos] = x + delayed * 0.5;
        self.pos = (self.pos + 1) % self.buf.len();
        delayed - x
    }
}

/// Comb and all-pass reverb. `rt60` is the decay time in seconds, `damp` (0 to 1) darkens
/// the tail and `wet` is the share added to the dry signal. With `looped` the input is run
/// through twice and the second pass is kept, so the tail of the end lands on the start.
pub fn reverb(input: &St, rt60: f32, damp: f32, wet: f32, looped: bool) -> St {
    const COMBS: [f32; 8] = [0.0253, 0.0269, 0.0290, 0.0307, 0.0322, 0.0338, 0.0353, 0.0367];
    const ALLPASSES: [f32; 4] = [0.0126, 0.0100, 0.0077, 0.0051];
    let n = input.len();
    let mut out = St::new(n);
    for (ch, spread) in [(0usize, 0.0f32), (1, 0.00052)] {
        let mut combs: Vec<Comb> = COMBS
            .iter()
            .map(|&d| {
                let len = secs(d + spread);
                Comb {
                    buf: vec![0.0; len],
                    pos: 0,
                    feedback: 10f32.powf(-3.0 * len as f32 / (SR * rt60)),
                    damp,
                    store: 0.0,
                }
            })
            .collect();
        let mut allpasses: Vec<Allpass> =
            ALLPASSES.iter().map(|&d| Allpass { buf: vec![0.0; secs(d + spread)], pos: 0 }).collect();
        let (src_l, src_r) = (&input.l, &input.r);
        let dst = if ch == 0 { &mut out.l } else { &mut out.r };
        for pass in 0..if looped { 2 } else { 1 } {
            let keep = pass == 1 || !looped;
            for i in 0..n {
                // Mostly its own channel, a little of the other, so the tail stays wide.
                let (own, other) = if ch == 0 { (src_l[i], src_r[i]) } else { (src_r[i], src_l[i]) };
                let x = (own * 0.8 + other * 0.2) * 0.12;
                let mut y: f32 = combs.iter_mut().map(|c| c.tick(x)).sum();
                for a in allpasses.iter_mut() {
                    y = a.tick(y);
                }
                if keep {
                    dst[i] = own + y * wet;
                }
            }
        }
    }
    out
}
