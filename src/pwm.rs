//! The inverter and motor as a waveform model.
//!
//! The first simulator put 24 sine tones at the PWM sideband frequencies
//! `k*fc +/- n*f1`. This module computes the cause instead. For each sample it
//! compares three phase references with a triangle carrier, which gives the three
//! switch states of the inverter. The stator flux is the time integral of the voltage
//! space vector. The part of the flux that is not the fundamental is the ripple, and
//! the ripple is what moves the motor iron:
//!
//! - `d`: ripple along the flux. It changes the flux magnitude, thus the radial force
//!   on the stator (the "breathing" of the frame).
//! - `q`: ripple across the flux. It is the torque ripple, which goes into the
//!   gearbox and the bogie.
//! - `a`: ripple seen by one phase, in the fixed frame. An induction-coil pickup
//!   hears this, and small differences between phases make it audible.
//! - `cm`: the common-mode part, which the line filter and the DC link carry.
//!
//! All sidebands, the cancellation of triplen orders, the change of spectrum with
//! modulation index, the six-step harmonics and the spread of a dithered carrier then
//! come from the waveform. Nothing is put there by hand.
//!
//! The model runs at four times the output rate. Each switch state is the mean over
//! one step, with the edge time found by linear interpolation, so an edge is correct
//! to a fraction of a sample.

use crate::dsp::{Decim4, OnePole, Rng, Quad};
use crate::traction::Mode;
use std::f64::consts::TAU;

pub const OS: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct PwmIn {
    pub f1: f32,
    pub fc: f32,
    pub mode: Mode,
    pub n: u32,
    /// Modulation index as a fraction of the six-step voltage, 0..1.
    pub m: f32,
    /// Dither depth for randomised PWM, as a fraction of the carrier.
    pub depth: f32,
    /// Sweeps of the carrier each second (a sawtooth of `depth`). 0 = random dither.
    pub sweep: f32,
    /// Chopper duty cycle.
    pub duty: f32,
    /// Output frequency at which the drive reaches full voltage.
    pub f_base: f32,
    /// Mix of the four ripple components.
    /// Weights: d, q, phase a, common mode, and the sum of the three phases with
    /// a different delay each (steady level, used for the dither haze).
    pub mix: [f32; 5],
}

pub struct Pwm {
    fs_os: f64,
    /// Fundamental and carrier phase, turns.
    theta: f64,
    car: f64,
    /// Carrier rate factor in randomised PWM, new for each half period.
    jitter: f64,
    saw: f64,
    rng: Rng,
    prev: [f32; 3],
    prev_chop: f32,
    psi: (f32, f32),
    cm: f32,
    chop: f32,
    hp_d: OnePole,
    hp_q: OnePole,
    hp_c: OnePole,
    leak: f32,
    decim: Decim4,
    decim_q: Decim4,
    q_side: f32,
    quad: Quad,
    /// Phase b and phase c ripple, for the delayed sum.
    ring: Vec<[f32; 2]>,
    at: usize,
    lag: [usize; 2],
}

#[inline]
fn tri(x: f64) -> f32 {
    // Triangle in -1..1 with its peak at x = 0.
    let f = x - x.floor();
    (4.0 * (f - 0.5).abs() - 1.0) as f32
}

/// Mean of a switch state (+1 / -1) over one step, given the comparator input at the
/// start and at the end of the step.
#[inline]
fn avg(d0: f32, d1: f32) -> f32 {
    if (d0 >= 0.0) == (d1 >= 0.0) {
        if d1 >= 0.0 { 1.0 } else { -1.0 }
    } else {
        // Crossing at fraction t = d0 / (d0 - d1).
        let t = d0 / (d0 - d1);
        if d0 >= 0.0 { 2.0 * t - 1.0 } else { 1.0 - 2.0 * t }
    }
}

impl Pwm {
    pub fn new(fs: f32, seed: u32) -> Self {
        let fs_os = fs as f64 * OS as f64;
        let mut rng = Rng::new(seed);
        Self {
            fs_os,
            theta: rng.uni() as f64,
            car: rng.uni() as f64,
            jitter: 1.0,
            saw: 0.0,
            rng,
            prev: [0.0; 3],
            prev_chop: 0.0,
            psi: (0.0, 0.0),
            cm: 0.0,
            chop: 0.0,
            hp_d: OnePole::new(fs_os as f32, 18.0),
            hp_q: OnePole::new(fs_os as f32, 18.0),
            hp_c: OnePole::new(fs_os as f32, 30.0),
            leak: 1.0 - (TAU * 1.2 / fs_os) as f32,
            decim: Decim4::new(),
            decim_q: Decim4::new(),
            q_side: 0.0,
            quad: Quad::default(),
            ring: vec![[0.0; 2]; 2048],
            at: 0,
            // 2.9 ms and 6.7 ms: about 1 m and 2.3 m of path difference.
            lag: [((0.0029 * fs_os) as usize).min(2047), ((0.0067 * fs_os) as usize).min(2047)],
        }
    }

    /// One output sample. `detune` scales the free-running carrier (two inverters on
    /// one train do not have the same clock).
    #[inline]
    pub fn tick(&mut self, p: &PwmIn, detune: f64) -> f32 {
        let dt = 1.0 / self.fs_os;
        // Flux scale: |psi| = 1 at rated flux, and it falls as 1/f1 above base speed.
        let k_flux = (TAU * p.f_base as f64 / (4.0 / std::f64::consts::PI) * dt) as f32;
        for _ in 0..OS {
            self.theta += p.f1 as f64 * dt;
            if self.theta >= 1.0 {
                self.theta -= 1.0;
            }
            let y = match p.mode {
                Mode::Chopper | Mode::Off => self.chopper(p, dt),
                _ => self.three_phase(p, dt, detune, k_flux),
            };
            self.decim.push(y);
            self.decim_q.push(self.q_side);
        }
        // d and q are the two parts of one ripple vector that turns. The length of the
        // vector is steady, but each part alone goes up and down with the fundamental:
        // a beat. With q a quarter cycle late, the sum has the steady level of the vector.
        self.quad.sum(self.decim.out(), self.decim_q.out())
    }

    #[inline]
    fn three_phase(&mut self, p: &PwmIn, dt: f64, detune: f64, k_flux: f32) -> f32 {
        // Carrier.
        let one_pulse = p.mode == Mode::OnePulse;
        match p.mode {
            Mode::Sync => {
                // Locked: N carrier periods in one period of the fundamental.
                self.car = p.n as f64 * self.theta;
            }
            Mode::Rand if p.sweep > 0.0 => {
                // Swept carrier (Class 700 on DC): a rising sawtooth of the carrier rate.
                self.saw += p.sweep as f64 * dt;
                if self.saw >= 1.0 {
                    self.saw -= 1.0;
                }
                self.car += p.fc as f64 * (1.0 + p.depth as f64 * (2.0 * self.saw - 1.0)) * detune * dt;
            }
            Mode::Rand => {
                // A new carrier rate for each half period. The sum of two uniform
                // draws gives a triangular spread, which measures closer to the S7
                // than a flat one.
                let before = (self.car * 2.0).floor();
                self.car += p.fc as f64 * self.jitter * dt;
                if (self.car * 2.0).floor() != before {
                    let r = (self.rng.uni() + self.rng.uni() - 1.0) as f64;
                    self.jitter = 1.0 + 1.6 * p.depth as f64 * r;
                }
            }
            _ => self.car += p.fc as f64 * detune * dt,
        }
        if self.car > 4096.0 {
            self.car -= 4096.0;
        }
        let c = if one_pulse { 0.0 } else { tri(self.car) };
        // References. Sine PWM reaches a fundamental of 1 at M = 1 and the six-step
        // wave has 4/pi, so M goes past 1 (overmodulation: pulses drop out) as the
        // drive nears full voltage.
        let m = p.m * 1.2732;
        let th = (self.theta * TAU) as f32;
        let (s0, c0) = th.sin_cos();
        // sin(th - 120 deg), sin(th + 120 deg) from one sin_cos.
        let refs = [s0, -0.5 * s0 - 0.8660254 * c0, -0.5 * s0 + 0.8660254 * c0];
        let mut s = [0.0f32; 3];
        for i in 0..3 {
            let d = if one_pulse { refs[i] } else { m * refs[i] - c };
            s[i] = avg(self.prev[i], d);
            self.prev[i] = d;
        }
        // Voltage space vector and common mode.
        let va = (2.0 / 3.0) * (s[0] - 0.5 * s[1] - 0.5 * s[2]);
        let vb = (2.0 / 3.0) * 0.8660254 * (s[1] - s[2]);
        let v0 = (s[0] + s[1] + s[2]) * (1.0 / 3.0);
        // Flux: leaky integral of the voltage.
        self.psi.0 = self.psi.0 * self.leak + va * k_flux;
        self.psi.1 = self.psi.1 * self.leak + vb * k_flux;
        self.cm = self.cm * self.leak + v0 * k_flux;
        // To the frame that turns with the fundamental. There the fundamental is DC,
        // and a highpass leaves the ripple only.
        let d = self.hp_d.hp(self.psi.0 * c0 + self.psi.1 * s0);
        let q = self.hp_q.hp(-self.psi.0 * s0 + self.psi.1 * c0);
        // Back to the fixed frame for the ripple of phase a.
        let a = d * c0 - q * s0;
        let cm = self.hp_c.hp(self.cm);
        // One phase alone has a level that goes up and down two times in each cycle of
        // the fundamental. With noise-like (dithered) ripple that is a beat. The motors
        // radiate all three phases from different places, so the sum is steady: the
        // three phases get different delays, and then their powers add.
        let beta = d * s0 + q * c0;
        self.ring[self.at] = [-0.5 * a + 0.8660254 * beta, -0.5 * a - 0.8660254 * beta];
        let n = self.ring.len();
        let b = self.ring[(self.at + n - self.lag[0]) % n][0];
        let c = self.ring[(self.at + n - self.lag[1]) % n][1];
        self.at = (self.at + 1) % n;
        let all = (a + b + c) * 0.57735;
        self.q_side = p.mix[1] * q;
        p.mix[0] * d + p.mix[2] * a + p.mix[3] * cm + p.mix[4] * all
    }

    /// DC chopper: one switch, the motor current ripple is the integral of the
    /// switch state less its mean.
    #[inline]
    fn chopper(&mut self, p: &PwmIn, dt: f64) -> f32 {
        if p.mode == Mode::Off || p.fc <= 1.0 {
            self.chop *= 0.999;
            return self.hp_d.hp(self.chop);
        }
        self.car += p.fc as f64 * dt;
        if self.car > 4096.0 {
            self.car -= 4096.0;
        }
        let saw = (self.car - self.car.floor()) as f32;
        let d = p.duty - saw;
        // The saw wraps one time each period: do not interpolate across the wrap.
        let s = if d > self.prev_chop + 0.5 { 1.0 } else { avg(self.prev_chop, d) };
        self.prev_chop = d;
        let k = (TAU * p.fc as f64 * dt) as f32;
        self.chop = self.chop * self.leak + (s - (2.0 * p.duty - 1.0)) * k * 0.5;
        self.hp_d.hp(self.chop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfft::{FftPlanner, num_complex::Complex};

    fn spectrum(p: PwmIn, secs: f32) -> (Vec<f32>, f32) {
        let fs = 48_000.0;
        let mut pwm = Pwm::new(fs, 7);
        let n = (fs * secs) as usize;
        for _ in 0..4800 {
            pwm.tick(&p, 1.0);
        }
        let mut buf: Vec<Complex<f32>> = (0..n)
            .map(|i| {
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
                Complex::new(pwm.tick(&p, 1.0) * w, 0.0)
            })
            .collect();
        FftPlanner::new().plan_fft_forward(n).process(&mut buf);
        (buf[..n / 2].iter().map(|c| c.norm()).collect(), fs / n as f32)
    }

    fn peak_near(spec: &[f32], bin_hz: f32, hz: f32, span: f32) -> f32 {
        let (a, b) = (((hz - span) / bin_hz) as usize, ((hz + span) / bin_hz) as usize);
        spec[a..=b].iter().cloned().fold(0.0, f32::max)
    }

    fn input(mode: Mode, f1: f32, fc: f32, n: u32, m: f32) -> PwmIn {
        PwmIn { f1, fc, mode, n, m, depth: 0.0, sweep: 0.0, duty: 0.5, f_base: 60.0, mix: [0.0, 0.0, 1.0, 0.0, 0.0] }
    }

    /// Phase ripple of asynchronous sine PWM: `fc +/- 2 f1` and `2 fc +/- f1` are
    /// present, and the carrier itself (a common-mode component) is not. The web
    /// simulator's README gives the same set from a recording: 400 +/- 2 f1, 800 +/- f1.
    #[test]
    fn async_sidebands_are_where_theory_puts_them() {
        let (f1, fc) = (30.0, 400.0);
        let (s, hz) = spectrum(input(Mode::Async, f1, fc, 0, 0.5), 2.0);
        let at = |f: f32| peak_near(&s, hz, f, 2.0);
        let floor = peak_near(&s, hz, 520.0, 3.0);
        for f in [fc - 2.0 * f1, fc + 2.0 * f1, 2.0 * fc - f1, 2.0 * fc + f1] {
            assert!(at(f) > 30.0 * floor, "no line at {f} Hz: {} against {floor}", at(f));
        }
        assert!(at(fc) < 0.05 * at(fc + 2.0 * f1), "carrier is in the phase ripple");
        assert!(at(fc + f1) < 0.05 * at(fc + 2.0 * f1), "odd sideband on the first group");
    }

    /// Six-step: the phase ripple has orders 5, 7, 11, 13 and no triplen orders.
    #[test]
    fn six_step_harmonics() {
        let f1 = 100.0;
        let (s, hz) = spectrum(input(Mode::OnePulse, f1, f1, 1, 1.0), 2.0);
        let at = |h: f32| peak_near(&s, hz, h * f1, 2.0);
        assert!(at(5.0) > 20.0 * at(3.0) && at(7.0) > 20.0 * at(9.0));
        assert!(at(11.0) > 20.0 * at(9.0));
        // Flux ripple falls as 1 / h^2.
        let ratio = at(5.0) / at(7.0);
        assert!((ratio - 1.96).abs() < 0.4, "h5 / h7 = {ratio}");
    }

    /// In the turning frame (torque ripple) six-step gives orders 6 and 12.
    #[test]
    fn torque_ripple_is_at_six_f1() {
        let f1 = 100.0;
        let mut p = input(Mode::OnePulse, f1, f1, 1, 1.0);
        p.mix = [0.0, 1.0, 0.0, 0.0, 0.0];
        let (s, hz) = spectrum(p, 2.0);
        let at = |h: f32| peak_near(&s, hz, h * f1, 2.0);
        assert!(at(6.0) > 20.0 * at(5.0) && at(12.0) > 10.0 * at(11.0));
    }
}
