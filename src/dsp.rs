//! Small DSP parts for the sound engine: filters, noise, delay, reverb, dynamics.

use std::f32::consts::PI;

/// xorshift32. Fast and good enough for noise.
#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1).wrapping_mul(2654435761).max(1))
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// Uniform in 0..1.
    #[inline]
    pub fn uni(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    /// Uniform in -1..1 (white noise).
    #[inline]
    pub fn white(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.uni()
    }
}

/// One-pole smoother for gains and other control values.
#[derive(Clone, Copy, Default)]
pub struct Smooth {
    pub y: f32,
    k: f32,
}

impl Smooth {
    /// `tau` is the time constant in seconds.
    pub fn new(fs: f32, tau: f32) -> Self {
        Self { y: 0.0, k: 1.0 - (-1.0 / (fs * tau.max(1e-5))).exp() }
    }
    #[inline]
    pub fn tick(&mut self, target: f32) -> f32 {
        self.y += (target - self.y) * self.k;
        self.y
    }
}

/// One-pole lowpass / highpass.
#[derive(Clone, Copy, Default)]
pub struct OnePole {
    y: f32,
    k: f32,
}

impl OnePole {
    pub fn new(fs: f32, hz: f32) -> Self {
        let mut s = Self::default();
        s.set(fs, hz);
        s
    }
    pub fn set(&mut self, fs: f32, hz: f32) {
        self.k = 1.0 - (-2.0 * PI * hz.clamp(0.01, fs * 0.45) / fs).exp();
    }
    #[inline]
    pub fn lp(&mut self, x: f32) -> f32 {
        self.y += (x - self.y) * self.k;
        self.y
    }
    #[inline]
    pub fn hp(&mut self, x: f32) -> f32 {
        x - self.lp(x)
    }
}

/// Biquad, transposed direct form II. Coefficients from the RBJ Audio EQ Cookbook,
/// the same formulas as the Web Audio BiquadFilterNode that the first simulator used.
#[derive(Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }
}

impl Biquad {
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        let inv = 1.0 / a[0];
        self.b0 = b[0] * inv;
        self.b1 = b[1] * inv;
        self.b2 = b[2] * inv;
        self.a1 = a[1] * inv;
        self.a2 = a[2] * inv;
        if !(self.z1.is_finite() && self.z2.is_finite()) {
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
    }
    fn wq(fs: f32, hz: f32, q: f32) -> (f32, f32, f32) {
        let w = 2.0 * PI * hz.clamp(8.0, fs * 0.46) / fs;
        (w.cos(), w.sin(), w.sin() / (2.0 * q.max(0.05)))
    }
    pub fn lowpass(&mut self, fs: f32, hz: f32, q: f32) {
        let (c, _, al) = Self::wq(fs, hz, q);
        self.set([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]);
    }
    pub fn highpass(&mut self, fs: f32, hz: f32, q: f32) {
        let (c, _, al) = Self::wq(fs, hz, q);
        self.set([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]);
    }
    /// Bandpass with 0 dB gain at the centre.
    pub fn bandpass(&mut self, fs: f32, hz: f32, q: f32) {
        let (c, _, al) = Self::wq(fs, hz, q);
        self.set([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al]);
    }
    pub fn peaking(&mut self, fs: f32, hz: f32, q: f32, db: f32) {
        let (c, _, al) = Self::wq(fs, hz, q);
        let a = 10f32.powf(db / 40.0);
        self.set([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a]);
    }
}

/// A sine oscillator with a phase accumulator.
#[derive(Clone, Copy, Default)]
pub struct Osc {
    pub ph: f32,
}

impl Osc {
    /// Advances by `hz` and gives the phase in turns, 0..1.
    #[inline]
    pub fn advance(&mut self, hz: f32, inv_fs: f32) -> f32 {
        self.ph += hz * inv_fs;
        self.ph -= self.ph.floor();
        self.ph
    }
    #[inline]
    pub fn sine(&mut self, hz: f32, inv_fs: f32) -> f32 {
        (self.advance(hz, inv_fs) * 2.0 * PI).sin()
    }
}


/// Delay line with a fractional read, for Doppler and reflections.
pub struct Delay {
    buf: Vec<f32>,
    w: usize,
}

impl Delay {
    pub fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.next_power_of_two().max(4)], w: 0 }
    }
    #[inline]
    pub fn push(&mut self, x: f32) {
        self.w = (self.w + 1) & (self.buf.len() - 1);
        self.buf[self.w] = x;
    }
    /// Reads `d` samples back, with linear interpolation.
    #[inline]
    pub fn read(&self, d: f32) -> f32 {
        let d = d.clamp(0.0, (self.buf.len() - 3) as f32);
        let i = d as usize;
        let f = d - i as f32;
        let m = self.buf.len() - 1;
        let a = self.buf[(self.w + self.buf.len() - i) & m];
        let b = self.buf[(self.w + self.buf.len() - i - 1) & m];
        a + (b - a) * f
    }
    #[inline]
    pub fn read_int(&self, d: usize) -> f32 {
        self.buf[(self.w + self.buf.len() - d) & (self.buf.len() - 1)]
    }
}

/// Stereo reverb: discrete early reflections, then a feedback delay network of eight
/// lines with a Householder mix and damping.
///
/// The first simulator found that a dense tail alone is not audible under continuous
/// traction noise, and that the early reflections give the "inside something" effect.
/// This keeps that structure: a pre-delay, seven early returns with alternate sign,
/// and a tail that arrives late.
pub struct Reverb {
    fs: f32,
    pre: Delay,
    lines: Vec<Delay>,
    lens: [usize; 8],
    damp: [OnePole; 8],
    gain: [f32; 8],
    lp_in: OnePole,
    hp_in: OnePole,
    /// Early-reflection level and tail level.
    pub early: f32,
    pub tail: f32,
    /// Scale of the early-reflection times (1 = a car body, 3 = a station).
    pub size: f32,
}

const ER: [(f32, f32); 7] =
    [(13.0, 0.95), (21.0, -0.78), (34.0, 0.66), (47.0, -0.54), (63.0, 0.44), (82.0, -0.34), (101.0, 0.26)];

impl Reverb {
    pub fn new(fs: f32) -> Self {
        // Mutually prime line lengths, 29 to 79 ms.
        let ms = [29.7, 37.1, 41.9, 47.3, 53.9, 61.3, 68.9, 79.1];
        let mut lens = [0usize; 8];
        for (l, m) in lens.iter_mut().zip(ms) {
            *l = (fs * m / 1000.0) as usize | 1;
        }
        let mut r = Self {
            fs,
            pre: Delay::new((fs * 0.5) as usize),
            lines: lens.iter().map(|&l| Delay::new(l + 8)).collect(),
            lens,
            damp: [OnePole::new(fs, 4000.0); 8],
            gain: [0.0; 8],
            lp_in: OnePole::new(fs, 3400.0),
            hp_in: OnePole::new(fs, 90.0),
            early: 1.0,
            tail: 1.0,
            size: 1.0,
        };
        r.set(0.9, 3400.0);
        r
    }
    /// Sets the decay time (s, to -60 dB) and the damping corner.
    pub fn set(&mut self, rt60: f32, damp_hz: f32) {
        for i in 0..8 {
            self.gain[i] = 10f32.powf(-3.0 * self.lens[i] as f32 / (self.fs * rt60.max(0.05)));
            self.damp[i].set(self.fs, damp_hz);
        }
        self.lp_in.set(self.fs, damp_hz);
    }
    /// One sample of the mono send in, the wet stereo pair out.
    #[inline]
    pub fn tick(&mut self, send: f32) -> (f32, f32) {
        let x = self.hp_in.hp(self.lp_in.lp(send));
        self.pre.push(x);
        let ms = self.fs / 1000.0;
        let (mut el, mut er) = (0.0, 0.0);
        for (k, (t, g)) in ER.iter().enumerate() {
            let d = (9.0 + t * self.size) * ms;
            el += self.pre.read(d) * g;
            er += self.pre.read(d + 1.1 * ms * ((k % 3) + 1) as f32) * g * 0.88;
        }
        // Tail: read, Householder mix, damp, write back. Input arrives 40 ms late.
        let tin = self.pre.read((9.0 + 40.0 * self.size) * ms) * 0.35;
        let mut v = [0.0f32; 8];
        let mut sum = 0.0;
        for i in 0..8 {
            v[i] = self.lines[i].read_int(self.lens[i]);
            sum += v[i];
        }
        let h = sum * 0.25;
        let (mut tl, mut tr) = (0.0, 0.0);
        for i in 0..8 {
            let fb = self.damp[i].lp((v[i] - h) * self.gain[i]);
            self.lines[i].push(fb + tin);
            if i % 2 == 0 {
                tl += v[i];
            } else {
                tr += v[i];
            }
        }
        (el * 0.42 * self.early + tl * 0.5 * self.tail, er * 0.42 * self.early + tr * 0.5 * self.tail)
    }
}

/// Stereo-linked feed-forward compressor with a soft knee, then a tanh saturator. It
/// stands in for the Web Audio DynamicsCompressor and WaveShaper of the first
/// simulator, with the same settings.
pub struct Dynamics {
    env: f32,
    att: f32,
    rel: f32,
}

impl Dynamics {
    pub fn new(fs: f32) -> Self {
        Self { env: 0.0, att: 1.0 - (-1.0 / (fs * 0.006)).exp(), rel: 1.0 - (-1.0 / (fs * 0.22)).exp() }
    }
    #[inline]
    pub fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        // Saturator first, as in the original chain.
        let sat = |x: f32| (x * 1.35).tanh() / 1.35f32.tanh();
        let (l, r) = (sat(l), sat(r));
        let peak = l.abs().max(r.abs());
        let k = if peak > self.env { self.att } else { self.rel };
        self.env += (peak - self.env) * k;
        let db = 20.0 * self.env.max(1e-6).log10();
        // Threshold -16 dB, knee 22 dB, ratio 3.4.
        let (thr, knee, ratio) = (-16.0f32, 22.0f32, 3.4f32);
        let over = db - thr;
        let red = if over <= -knee / 2.0 {
            0.0
        } else if over < knee / 2.0 {
            (1.0 / ratio - 1.0) * (over + knee / 2.0).powi(2) / (2.0 * knee)
        } else {
            (1.0 / ratio - 1.0) * over
        };
        // Make-up gain, so that the level is near the uncompressed one.
        let g = 10f32.powf((red + 5.0) / 20.0);
        (l * g, r * g)
    }
}

/// A slow random vector (two lowpassed noise values) for a tone that is not pure: the
/// level and the pitch of the tone move at random, as narrow-band noise does.
#[derive(Clone, Copy, Default)]
pub struct Wander {
    s: [f32; 4],
}

impl Wander {
    /// `k` is the lowpass coefficient, `2 pi cutoff / fs`. Each output has a power of 1.
    #[inline]
    pub fn tick(&mut self, rng: &mut Rng, k: f32) -> (f32, f32) {
        let a = 1.0 - k;
        // Power of two cascaded one-pole lowpass filters on white noise of power 1/3.
        let norm = (3.0 * (1.0 - a * a).powi(3) / (k.powi(4) * (1.0 + a * a))).sqrt();
        self.s[0] += (rng.white() - self.s[0]) * k;
        self.s[1] += (self.s[0] - self.s[1]) * k;
        self.s[2] += (rng.white() - self.s[2]) * k;
        self.s[3] += (self.s[2] - self.s[3]) * k;
        (self.s[1] * norm, self.s[3] * norm)
    }
}

/// Two allpass chains whose outputs are 90 degrees apart from about 50 Hz to 23 kHz at
/// 48 kHz (coefficients: O. Niemitalo, "Hilbert transform", public domain).
#[derive(Clone, Copy, Default)]
pub struct Quad {
    s: [[[f32; 4]; 4]; 2],
    z: f32,
}

impl Quad {
    const C: [[f32; 4]; 2] = [
        [0.479_400_87, 0.876_218_5, 0.976_597_9, 0.997_499_26],
        [0.161_758_5, 0.733_028_9, 0.945_349_8, 0.990_599_1],
    ];
    #[inline]
    fn chain(st: &mut [[f32; 4]; 4], c: &[f32; 4], mut x: f32) -> f32 {
        for (s, &c) in st.iter_mut().zip(c) {
            // y[n] = c (x[n] + y[n-2]) - x[n-2]
            let y = c * (x + s[3]) - s[1];
            s[1] = s[0];
            s[0] = x;
            s[3] = s[2];
            s[2] = y;
            x = y;
        }
        x
    }
    /// Returns `a` at 0 degrees plus `b` at 90 degrees.
    #[inline]
    pub fn sum(&mut self, a: f32, b: f32) -> f32 {
        let i = self.z;
        self.z = Self::chain(&mut self.s[0], &Self::C[0], a);
        i + Self::chain(&mut self.s[1], &Self::C[1], b)
    }
}

/// FIR decimator by 4 for the oversampled PWM model (windowed sinc, 32 taps).
pub struct Decim4 {
    taps: [f32; 32],
    buf: [f32; 32],
    w: usize,
}

impl Decim4 {
    pub fn new() -> Self {
        let mut taps = [0.0f32; 32];
        let mut sum = 0.0;
        for (i, t) in taps.iter_mut().enumerate() {
            let x = i as f32 - 15.5;
            // Cut at 0.105 of the high rate (20 kHz at 192 kHz), Blackman window.
            let s = (2.0 * PI * 0.105 * x).sin() / (PI * x);
            let w = 0.42 - 0.5 * (2.0 * PI * i as f32 / 31.0).cos() + 0.08 * (4.0 * PI * i as f32 / 31.0).cos();
            *t = s * w;
            sum += *t;
        }
        for t in &mut taps {
            *t /= sum;
        }
        Self { taps, buf: [0.0; 32], w: 0 }
    }
    #[inline]
    pub fn push(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w = (self.w + 1) & 31;
    }
    #[inline]
    pub fn out(&self) -> f32 {
        let mut acc = 0.0;
        for i in 0..32 {
            acc += self.taps[i] * self.buf[(self.w + i) & 31];
        }
        acc
    }
}

/// Equal-power pan. `p` is -1 (left) to +1 (right).
#[inline]
pub fn pan(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * 0.25 * PI;
    (a.cos(), a.sin())
}

