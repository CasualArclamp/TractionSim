//! The air compressor, rebuilt from two recordings.
//!
//! * The fast machine (a Class 321 at a stand): a shaft at 20 Hz. The sound is a comb of
//!   lines 20 Hz apart, with the most level near 90, 200 and 600 Hz. The speed goes past
//!   its steady value in the first second, and the machine stops in less than a second.
//! * The slow machine (a Class 315): 3.7 strokes each second. Each stroke is a burst of
//!   about 0.1 s in a band at 160 to 270 Hz, with almost no sound between the bursts.
//!   A weak motor tone is at 800 Hz.

use crate::dsp::{Biquad, Rng};

/// Shaft rate of the fast machine, Hz.
const FAST_HZ: f32 = 20.0;

pub struct Compressor {
    inv_fs: f32,
    /// Strokes each second of the slow machine. 0 = the fast machine.
    stroke: f32,
    on: bool,
    t_on: f32,
    speed: f32,
    ph: f32,
    cycle_gain: f32,
    env: f32,
    click: f32,
    odd: bool,
    tone: [f32; 2],
    rng: Rng,
    low: Biquad,
    mid: Biquad,
    high: Biquad,
    air: Biquad,
    body: Biquad,
    valve: Biquad,
}

impl Compressor {
    pub fn new(fs: f32) -> Self {
        let mut c = Self {
            inv_fs: 1.0 / fs,
            stroke: 0.0,
            on: false,
            t_on: 0.0,
            speed: 0.0,
            ph: 0.0,
            cycle_gain: 1.0,
            env: 0.0,
            click: 0.0,
            odd: false,
            tone: [0.0; 2],
            rng: Rng::new(0x51c0),
            low: Biquad::default(),
            mid: Biquad::default(),
            high: Biquad::default(),
            air: Biquad::default(),
            body: Biquad::default(),
            valve: Biquad::default(),
        };
        c.low.bandpass(fs, 90.0, 1.0);
        c.mid.bandpass(fs, 200.0, 4.0);
        c.high.bandpass(fs, 600.0, 1.2);
        c.air.bandpass(fs, 1300.0, 0.7);
        c.body.bandpass(fs, 225.0, 2.2);
        c.valve.bandpass(fs, 1150.0, 1.5);
        c
    }

    /// `stroke` = strokes each second of a slow machine, or 0 for the fast machine.
    pub fn set_kind(&mut self, stroke: f32) {
        self.stroke = stroke.max(0.0);
    }

    pub fn set(&mut self, on: bool) {
        if on && !self.on {
            self.t_on = 0.0;
        }
        self.on = on;
    }

    pub fn running(&self) -> bool {
        self.on
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let dt = self.inv_fs;
        // Motor speed. A start goes about 7 % past the steady speed (measured), and a
        // stop is quick: the pump is a brake.
        let slow = self.stroke > 0.0;
        if self.on {
            self.t_on += dt;
            let t = self.t_on;
            let tau = if slow { 0.6 } else { 0.55 };
            let want = 1.0 - (-t / tau).exp() + 0.07 * (t / 0.7) * (1.0 - t / 0.7).exp();
            self.speed += (want - self.speed) * (30.0 * dt).min(1.0);
        } else {
            self.speed -= self.speed * (if slow { 2.2 } else { 3.4 }) * dt;
            if self.speed < 0.004 {
                self.speed = 0.0;
                return 0.0;
            }
        }
        let s = self.speed;
        let level = s * s;
        let w = self.rng.white();
        if slow { self.slow(s, level, w) } else { self.fast(s, level, w) }
    }

    #[inline]
    fn fast(&mut self, s: f32, level: f32, w: f32) -> f32 {
        self.ph += FAST_HZ * s * self.inv_fs;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        // Three pressure pulses for each turn (the lines 60 Hz apart are the strong
        // ones). The three are not the same, which gives the weaker lines at 20 Hz.
        let p3 = self.ph * 3.0;
        let k = p3 as usize % 3;
        let x = p3 - p3.floor();
        self.cycle_gain = [1.0, 0.72, 0.86][k];
        let pulse = ((-14.0 * x).exp() - 1.0 / 14.0) * self.cycle_gain;
        let comb = 0.9 * self.low.tick(pulse) + 1.3 * self.mid.tick(pulse) + 1.7 * self.high.tick(pulse) + 0.02 * pulse;
        // Air noise that goes up and down with the turn.
        let breath = self.air.tick(w) * (0.6 + 0.4 * (std::f32::consts::TAU * self.ph).sin());
        (comb * 0.75 + breath * 0.3) * level
    }

    #[inline]
    fn slow(&mut self, s: f32, level: f32, w: f32) -> f32 {
        let dt = self.inv_fs;
        self.ph += self.stroke * s * dt;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
            self.odd = !self.odd;
            // The strokes are not all the same.
            self.cycle_gain = if self.odd { 1.0 } else { 0.85 } * (0.9 + 0.2 * self.rng.uni());
            self.click = self.cycle_gain;
        }
        // One burst for each stroke: about 15 ms up and 45 ms down (measured).
        let want = if self.ph < 0.06 { self.cycle_gain } else { 0.0 };
        self.env += (want - self.env) * dt / if want > self.env { 0.012 } else { 0.045 };
        self.click -= self.click * dt / 0.008;
        let thump = (std::f32::consts::TAU * self.ph * (240.0 / self.stroke.max(1.0))).sin() * self.env;
        let burst = self.body.tick(w * 5.0) * (0.10 + self.env) + thump * 0.35;
        let valve = self.valve.tick(w) * self.click * 0.25;
        // Motor tone, and a little steady air noise.
        let mut tone = 0.0;
        for (i, (hz, g)) in [(800.0, 0.008), (1130.0, 0.004)].into_iter().enumerate() {
            self.tone[i] += hz * s * dt;
            self.tone[i] -= self.tone[i].floor();
            tone += (std::f32::consts::TAU * self.tone[i]).sin() * g;
        }
        (burst * 1.4 + valve + tone + self.air.tick(w) * 0.2) * level
    }
}
