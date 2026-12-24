//! Vehicle dynamics, brake blending and pulse-mode selection. No audio here.
//!
//! Ported from `traction.js` of the web simulator. Given a preset, a notch and a time
//! step, [`step`] gives the drive state that the sound engine needs: speed, output
//! frequency, carrier frequency, pulse mode, modulation index, brake cylinder pressure.

use crate::presets::{Drive, Preset, Train};

/// Brake cylinder response as first-order rates (1/s). A full service application
/// reaches `SERVICE_MAX` of the maximum pressure; the headroom is what makes an
/// emergency application stronger.
pub const PNEU_APPLY: f64 = 1.7;
pub const PNEU_RELEASE: f64 = 0.72;
pub const PNEU_EMERGENCY: f64 = 4.2;
pub const SERVICE_MAX: f64 = 0.80;

/// Pad friction against sliding speed, UIC 541-3 rational form, fitted to a measured
/// curve to 0.8 %:  mu(v) = 0.4487 (1 + 0.18856 v) / (1 + 0.22830 v), v in m/s.
const PAD_MU0: f64 = 0.4487;
const PAD_A: f64 = 0.18856;
const PAD_B: f64 = 0.22830;
const PAD_VREF: f64 = 12.0;

pub fn pad_mu(v: f64) -> f64 {
    let x = v.max(0.0);
    PAD_MU0 * (1.0 + PAD_A * x) / (1.0 + PAD_B * x)
}

/// d(mu)/dv in closed form. It is negative at all speeds and much steeper at low
/// speed, which is why brakes squeal at the end of a stop.
pub fn pad_mu_slope(v: f64) -> f64 {
    let q = 1.0 + PAD_B * v.max(0.0);
    PAD_MU0 * (PAD_A - PAD_B) / (q * q)
}

pub const NOTCHES: [&str; 10] = ["EB", "B4", "B3", "B2", "B1", "N", "P1", "P2", "P3", "P4"];
/// Index of neutral in [`NOTCHES`].
pub const NOTCH_N: usize = 5;

/// Hz of rotor electrical frequency for each km/h of vehicle speed.
pub fn stator_per_kmh(t: &Train) -> f64 {
    (t.poles * t.gear) / (3.6 * std::f64::consts::PI * t.wheel)
}

pub fn motor_rpm(t: &Train, kmh: f64) -> f64 {
    (t.gear * kmh / (3.6 * std::f64::consts::PI * t.wheel)) * 60.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Async,
    Sync,
    OnePulse,
    Chopper,
    Off,
    Hold,
    Rand,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carrier {
    pub fc: f64,
    pub mode: Mode,
    pub n: u32,
    pub depth: f64,
    /// Sweeps of the carrier each second. 0 = no sweep.
    pub sweep: f64,
}

impl Carrier {
    pub fn label(&self, both: bool) -> String {
        match self.mode {
            Mode::Async => "ASYNC".into(),
            Mode::Sync => format!("{}-PULSE", self.n),
            Mode::OnePulse => "1-PULSE".into(),
            Mode::Chopper => "CHOP".into(),
            Mode::Off => "BYPASS".into(),
            Mode::Hold => if both { "CARRIER HOLD" } else { "BRAKE HOLD" }.into(),
            Mode::Rand => if self.sweep > 0.0 { "SWEPT PWM" } else { "RANDOM PWM" }.into(),
        }
    }
}

/// Carrier frequency and pulse mode for an output frequency.
pub fn carrier_for(drive: &Drive, f1: f64, kmh: f64, braking: bool) -> Carrier {
    let c = |fc, mode, n| Carrier { fc, mode, n, depth: 0.0, sweep: 0.0 };
    // Some drives pin the carrier to a fixed asynchronous value at low output
    // frequency, under braking only or in both directions.
    let bh = &drive.brake_hold;
    if bh.fc > 0.0 && f1 < bh.below_f1 && (braking || bh.both) {
        return c(bh.fc, Mode::Hold, 0);
    }
    if let Some(ch) = &drive.chopper {
        if kmh >= ch.bypass_kmh {
            return c(0.0, Mode::Off, 0);
        }
        if let (true, Some(fb)) = (braking, ch.fc_brake) {
            return c(fb, Mode::Chopper, 0);
        }
        let u = (kmh / ch.bypass_kmh).min(1.0);
        return c(ch.fc_low + (ch.fc_high - ch.fc_low) * u, Mode::Chopper, 0);
    }
    // Randomised (spread-spectrum) PWM at low output frequency.
    let rd = &drive.rand;
    if rd.depth > 0.0 && f1 < rd.up_to {
        let u = if rd.up_to > 0.0 { (f1 / rd.up_to).clamp(0.0, 1.0) } else { 0.0 };
        return Carrier {
            fc: rd.fc[0] + (rd.fc[1] - rd.fc[0]) * u,
            mode: Mode::Rand,
            n: 0,
            depth: rd.depth,
            sweep: rd.sweep,
        };
    }
    // Asynchronous segments: the carrier is linear across each segment in f1.
    let mut lo = 0.0;
    for seg in &drive.asynch {
        if f1 < seg.up_to {
            let u = if seg.up_to > lo { (f1 - lo) / (seg.up_to - lo) } else { 0.0 };
            return c(seg.fc[0] + (seg.fc[1] - seg.fc[0]) * u, Mode::Async, 0);
        }
        lo = seg.up_to;
    }
    // Synchronous: the carrier is locked to N * f1.
    for s in &drive.sync {
        if f1 < s.up_to {
            if s.n <= 1 {
                return c(f1, Mode::OnePulse, 1);
            }
            return c(s.n as f64 * f1, Mode::Sync, s.n);
        }
    }
    c(f1, Mode::OnePulse, 1)
}

/// The output frequency at which the drive reaches full voltage.
pub fn base_frequency(drive: &Drive) -> f64 {
    if let Some(b) = drive.base_f1 {
        return b;
    }
    if drive.chopper.is_some() || drive.sync.is_empty() {
        return 60.0;
    }
    for (i, s) in drive.sync.iter().enumerate() {
        if s.n <= 1 {
            return if i > 0 { drive.sync[i - 1].up_to } else { 60.0 };
        }
    }
    drive.sync[drive.sync.len() - 1].up_to
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub kmh: f64,
    pub notch: usize,
    pub demand: f64,
    pub torque: f64,
    pub demand_rate: f64,
    pub cross_hold: f64,
    pub f1: f64,
    pub fc: f64,
    pub mode: Mode,
    pub n: u32,
    pub mod_index: f64,
    pub slip: f64,
    pub rpm: f64,
    pub duty: f64,
    pub depth: f64,
    pub sweep: f64,
    pub braking: bool,
    pub regen: bool,
    pub regen_frac: f64,
    pub friction: f64,
    pub accel: f64,
    pub active: bool,
    pub hold: bool,
    pub inv_level: f64,
    pub inv_flux: f64,
    pub inv_fade: f64,
    pub bc: f64,
    pub bc_target: f64,
    pub bc_rate: f64,
    pub pad_force: f64,
    pub mu_frac: f64,
    pub squeal_tend: f64,
    pub regen_off: bool,
    pub distance: f64,
}

impl State {
    pub fn new() -> Self {
        Self { notch: NOTCH_N, inv_flux: 1.0, mu_frac: 1.0, ..Default::default() }
    }
}

/// Notch to torque demand, -1 to +1. EB is -1.25 and is friction only.
pub fn notch_demand(notch: usize) -> f64 {
    let n = notch as i32 - NOTCH_N as i32;
    if n == -5 { -1.25 } else { n as f64 / 4.0 }
}

/// Notch ramp rates, in demand units per second. Effort builds more slowly than it
/// releases, the rate of change of the rate (jerk) has a limit, and effort goes
/// through zero with a short dwell between power and brake.
const RAMP_POWER_UP: f64 = 0.55;
const RAMP_POWER_DOWN: f64 = 0.95;
const RAMP_BRAKE_UP: f64 = 0.75;
const RAMP_BRAKE_DOWN: f64 = 1.15;
const RAMP_JERK: f64 = 2.6;
const RAMP_CROSS_DWELL: f64 = 0.45;

fn ramp_demand(st: &mut State, dt: f64, emergency: bool, scale: f64) {
    let tgt = notch_demand(st.notch);
    // An emergency application bypasses the ramp; the air lag then shapes it.
    if emergency {
        st.demand = tgt;
        st.demand_rate = 0.0;
        st.cross_hold = 0.0;
        return;
    }
    let k = if scale > 0.0 { scale } else { 1.0 };
    let d = st.demand;
    let mut goal = tgt;
    if (tgt > 0.0 && d < -1e-3) || (tgt < 0.0 && d > 1e-3) {
        goal = 0.0;
        st.cross_hold = RAMP_CROSS_DWELL;
    } else if st.cross_hold > 0.0 && tgt != 0.0 && (tgt > 0.0) != (d > 0.0) {
        st.cross_hold -= dt;
        goal = 0.0;
    } else {
        st.cross_hold = 0.0;
    }
    let want = goal - d;
    if want.abs() < 1e-4 {
        st.demand = goal;
        st.demand_rate = 0.0;
        return;
    }
    let on_brake = if d.abs() > 0.01 { d < 0.0 } else { goal < 0.0 };
    let rising = goal.abs() > d.abs();
    let lim = k * match (on_brake, rising) {
        (true, true) => RAMP_BRAKE_UP,
        (true, false) => RAMP_BRAKE_DOWN,
        (false, true) => RAMP_POWER_UP,
        (false, false) => RAMP_POWER_DOWN,
    };
    // Ease off when the remaining distance is what the jerk limit needs to bring the
    // rate back to zero. This rounds the top of the ramp.
    let jerk = RAMP_JERK * k;
    let stop_dist = st.demand_rate * st.demand_rate / (2.0 * jerk);
    let desired = if want.abs() <= stop_dist { 0.0 } else { want.signum() * lim };
    let step = jerk * dt;
    st.demand_rate += (desired - st.demand_rate).clamp(-step, step);
    let mut nd = d + st.demand_rate * dt;
    if (want > 0.0 && nd >= goal) || (want < 0.0 && nd <= goal) {
        nd = goal;
        st.demand_rate = 0.0;
    }
    st.demand = nd;
}

/// Davis-style running resistance as a deceleration in m/s^2: about 1.5 N/kN at rest
/// and 11 N/kN at 140 km/h.
pub fn resistance(kmh: f64) -> f64 {
    0.0147 + 0.0000589 * kmh + 0.00000441 * kmh * kmh
}

/// Advances the vehicle and the drive by `dt` seconds.
pub fn step(preset: &Preset, st: &mut State, dt: f64) {
    let t = &preset.train;
    let d = &preset.drive;
    let v = st.kmh / 3.6;
    let emergency = st.notch == 0;
    ramp_demand(st, dt, emergency, t.ramp);

    // Brake blend. Regeneration works on motor EMF, so it fades as the train slows.
    st.braking = st.demand < 0.0;
    let brake_mag = if st.braking { st.demand.abs().min(1.25) } else { 0.0 };
    let regen_frac = if st.braking && !emergency && !st.regen_off {
        ((st.kmh - t.blend_lo) / (t.blend_hi - t.blend_lo).max(0.5)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    st.regen_frac = regen_frac;
    st.regen = st.braking && regen_frac > 0.02 && !emergency;

    // Brake cylinder: the pressure follows its target through a first-order lag and
    // fills faster than it exhausts. `mu_comp` says how well the controller corrects
    // the pressure for the change of pad friction with speed.
    let mu = pad_mu(v);
    st.mu_frac = mu / pad_mu(PAD_VREF);
    let need = brake_mag * (1.0 - regen_frac);
    let comp = t.mu_comp;
    st.bc_target = if emergency {
        1.0
    } else {
        (need * SERVICE_MAX * (1.0 - comp + comp / st.mu_frac)).min(1.0)
    };
    let rate = if emergency {
        PNEU_EMERGENCY
    } else if st.bc_target > st.bc {
        PNEU_APPLY
    } else {
        PNEU_RELEASE
    };
    let bc_prev = st.bc;
    st.bc += (st.bc_target - st.bc) * (rate * dt).min(1.0);
    // The rate comes before the snap to the target: the snap is one small step, and as
    // a rate it is a false spike that sounds as a burst of air.
    st.bc_rate = if dt > 0.0 { (st.bc - bc_prev) / dt } else { 0.0 };
    if (st.bc_target - st.bc).abs() < 0.0005 {
        st.bc = st.bc_target;
    }
    st.pad_force = st.bc;
    // Retardation is pressure times pad grip. The division keeps `train.brake` as the
    // deceleration of a full service application.
    st.friction = (st.bc / SERVICE_MAX) * st.mu_frac;
    // Squeal tendency from the friction gradient. Pad force enters as a square root
    // because squeal is a threshold instability.
    st.squeal_tend = (st.bc.max(0.0).sqrt() * (-pad_mu_slope(v) / 0.0145) * (v / 0.30).min(1.0))
        .clamp(0.0, 1.0);

    // Longitudinal.
    let mut a = 0.0;
    let v_base = t.base_kmh.unwrap_or(t.vmax * 0.34); // corner of the constant-power region
    if st.demand > 0.0 {
        let capable = if st.kmh < v_base { 1.0 } else { (v_base / st.kmh.max(1.0)).max(0.18) };
        // A notch limits the tractive effort, not the power: at a low notch the train
        // stays at constant effort up to a higher speed, then follows the same power
        // curve. The S7 and Class 378 recordings show this (see MEASUREMENTS.md).
        a = t.accel * st.demand.min(capable);
        a *= (1.0 - (st.kmh / t.vmax).powi(24)).max(0.0); // taper only near the line speed
    } else if st.braking {
        a = -t.brake * brake_mag * regen_frac;
    }
    // The friction brake acts on the pressure in the cylinder, not on the handle.
    a -= t.brake * st.friction;
    a -= resistance(st.kmh) * if v > 0.05 { 1.0 } else { 0.0 };
    st.kmh = (st.kmh + a * 3.6 * dt).max(0.0);
    // Stiction: a stopped train stays stopped.
    if st.kmh < 0.35 && st.demand <= 0.0 {
        st.kmh = 0.0;
    }
    st.accel = a;
    st.distance += (st.kmh / 3.6) * dt;

    // Electrical.
    st.rpm = motor_rpm(t, st.kmh);
    let f_rotor = stator_per_kmh(t) * st.kmh;
    let bh = &d.brake_hold;
    let hold_active =
        st.braking && st.notch != 0 && bh.fc > 0.0 && !st.regen_off && st.kmh > bh.cut_kmh.max(0.1);
    // Emergency brake is friction only: the inverter drops out.
    let inverter_active = (st.demand > 0.0 && st.kmh < t.vmax * 1.02)
        || (st.braking && st.notch != 0 && (regen_frac > 0.02 || hold_active));
    st.torque = if inverter_active {
        st.demand.abs().min(1.0) * if st.braking { regen_frac } else { 1.0 }
    } else {
        0.0
    };
    // Slip follows torque and reverses under regeneration.
    st.slip = d.slip * st.torque * if st.braking { -1.0 } else { 1.0 };
    st.f1 = (f_rotor + if inverter_active { st.slip } else { 0.0 }).max(0.0);

    // A small hysteresis on the mode boundaries: a mode holds until f1 is 0.25 Hz past
    // the threshold. Without it, the change of slip at a notch step makes the drive
    // chatter between two pulse modes.
    let braking_el = st.braking && st.notch != 0;
    let lo = carrier_for(d, (st.f1 - 0.25).max(0.0), st.kmh, braking_el);
    let hi = carrier_for(d, st.f1 + 0.25, st.kmh, braking_el);
    let now = carrier_for(d, st.f1, st.kmh, braking_el);
    let same = |c: &Carrier| c.mode == st.mode && c.n == st.n;
    let c = if (lo.mode, lo.n) != (hi.mode, hi.n) && !same(&now) && (same(&lo) || same(&hi)) {
        // Inside the hysteresis band: keep the present mode, at the present f1.
        let keep = if same(&lo) { lo } else { hi };
        match keep.mode {
            Mode::Sync => Carrier { fc: keep.n as f64 * st.f1, ..keep },
            Mode::OnePulse => Carrier { fc: st.f1, ..keep },
            _ => keep,
        }
    } else {
        now
    };
    st.fc = c.fc;
    st.mode = c.mode;
    st.n = c.n;
    st.depth = c.depth;
    st.sweep = c.sweep;

    st.mod_index = (st.f1 / base_frequency(d).max(1.0)).min(1.0);
    // Chopper duty: the motor voltage follows the speed, plus the resistance drop at
    // full current. The ripple is zero at a duty of 0 and of 1, and the largest at 0.5.
    st.duty = match &d.chopper {
        Some(ch) => (st.kmh / ch.bypass_kmh.max(1.0) + 0.06 * st.torque).clamp(0.04, 0.97),
        None => (0.25 + 0.75 * st.torque).min(1.0),
    };
    st.active = inverter_active;
    st.hold = st.mode == Mode::Hold;
    st.inv_level = if inverter_active { st.torque.max(if st.hold { 0.42 } else { 0.0 }) } else { 0.0 };

    // The handover from electric to friction brake is not a switch: the drive winds
    // the flux down as it unloads, and the tone tails off over a few tenths.
    let flux_target = if st.hold {
        1.0
    } else if st.braking {
        0.30 + 0.70 * regen_frac
    } else {
        1.0
    };
    st.inv_flux += (flux_target - st.inv_flux) * (3.0 * dt).min(1.0);
    let fade_to = if inverter_active { 1.0 } else { 0.0 };
    st.inv_fade += (fade_to - st.inv_fade) * ((if inverter_active { 9.0 } else { 2.4 }) * dt).min(1.0);
    if !inverter_active && st.inv_fade < 0.002 {
        st.inv_fade = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SweepPoint {
    pub kmh: f64,
    pub f1: f64,
    pub fc: f64,
    pub mode: Mode,
    pub n: u32,
    pub depth: f64,
}

/// fc and f1 against speed for the carrier chart.
pub fn sweep_carrier(preset: &Preset, samples: usize, braking: bool) -> Vec<SweepPoint> {
    let k = stator_per_kmh(&preset.train);
    (0..=samples)
        .map(|i| {
            let kmh = preset.train.vmax * i as f64 / samples as f64;
            let f1 = k * kmh + preset.drive.slip * 0.85 * if braking { -1.0 } else { 1.0 };
            let c = carrier_for(&preset.drive, f1.max(0.0), kmh, braking);
            SweepPoint { kmh, f1, fc: c.fc, mode: c.mode, n: c.n, depth: c.depth }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(id: &str) -> Preset {
        crate::presets::load().0.into_iter().find(|p| p.id == id).unwrap()
    }

    /// README of the web simulator: B4 gives 80 % cylinder and 1.27 m/s^2 with
    /// regeneration off, on a preset with `brake` 1.25.
    #[test]
    fn full_service_brake_figures() {
        let p = preset("lus7");
        let mut st = State::new();
        st.kmh = 60.0;
        st.regen_off = true;
        st.notch = 1;
        for _ in 0..3000 {
            step(&p, &mut st, 0.001);
        }
        assert!((st.bc - 0.80).abs() < 0.06, "bc {}", st.bc);
        assert!((-st.accel - 1.27).abs() < 0.12, "decel {}", -st.accel);
    }

    /// The S7 goes: randomised PWM, 15-pulse at f1 = 48 Hz (about 30 km/h), one-pulse.
    #[test]
    fn s7_mode_sequence() {
        let p = preset("lus7");
        let mut st = State::new();
        st.notch = 9;
        let (mut lock_kmh, mut seen) = (0.0, Vec::new());
        for _ in 0..60_000 {
            step(&p, &mut st, 0.001);
            if seen.last() != Some(&(st.mode, st.n)) {
                if st.mode == Mode::Sync && lock_kmh == 0.0 {
                    lock_kmh = st.kmh;
                }
                seen.push((st.mode, st.n));
            }
        }
        assert_eq!(seen[0].0, Mode::Rand);
        // Measured on the inductor recording: the lock is to 15-pulse, then 9-pulse.
        assert_eq!(&seen[1..3], &[(Mode::Sync, 15), (Mode::Sync, 9)]);
        assert_eq!(seen.last().unwrap().0, Mode::OnePulse);
        assert!((lock_kmh - 30.0).abs() < 1.5, "lock at {lock_kmh} km/h");
        assert!(st.kmh > 80.0);
    }
}
