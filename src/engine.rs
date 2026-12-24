//! The sound engine. All sound is computed; there are no samples.
//!
//! Sources:
//!
//! - INVERTER: two inverter and motor groups from the waveform model in `pwm.rs`,
//!   plus the rotor slot tones and (S7) the start chirp, through the motor and body
//!   resonances.
//! - GEAR: mesh tones with sidebands from the two shafts, backlash rattle, gearcase
//!   resonance, motor fan.
//! - ROLL: structure-borne rolling noise (inside), airborne rolling noise (outside),
//!   wind, rail joints for each axle, points, flange squeal on curves.
//! - BRAKE: air into and out of the brake cylinder (from the rate of change of
//!   pressure), the stutter at the start of a release, distributor knocks, pad rub
//!   and squeal.
//! - AUX: ventilation, DC-link hum, auxiliary converter tones, compressor.
//!
//! A listener model then places the sources: in the saloon, in the cab, or on a
//! platform with distance, delay (Doppler) and direction for four points along the
//! train. Last: early reflections and reverb, a compressor and a saturator.
//!
//! The brake, gear, compressor and joint voices are ported from `engine.js` of the web
//! simulator, with its measured constants.

use crate::dsp::*;
use crate::presets::{Doors, Preset};
use crate::pwm::{Pwm, PwmIn};
use crate::traction::{self, Mode as PulseMode, State};
use std::f32::consts::TAU;

/// Samples in one control block.
pub const BLOCK: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub master: f32,
    pub inverter: f32,
    pub gear: f32,
    pub roll: f32,
    pub brake: f32,
    pub aux: f32,
    pub reverb: f32,
}

impl Default for Mix {
    fn default() -> Self {
        Self { master: 0.75, inverter: 1.0, gear: 1.0, roll: 1.0, brake: 1.0, aux: 1.0, reverb: 0.34 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listener {
    Saloon,
    Cab,
    Platform,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Open,
    Tunnel,
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scenery {
    pub listener: Listener,
    pub scene: Scene,
    /// Jointed rail. Off = welded rail.
    pub jointed: bool,
    /// How many curves the line has, 0..1.
    pub curves: f32,
    /// Distance between stations, m. The platform listener is at each station.
    pub station_m: f32,
}

impl Default for Scenery {
    fn default() -> Self {
        Self { listener: Listener::Saloon, scene: Scene::Mixed, jointed: true, curves: 0.3, station_m: 1200.0 }
    }
}

/// Air noise shape, fitted in the web simulator to a reference air-release recording
/// (third-octave error 2.6 dB RMS).
mod air {
    pub const VENT_HP_LO: f32 = 1000.0;
    pub const VENT_HP_SPAN: f32 = 620.0;
    pub const VENT_HP_Q: f32 = 0.7;
    pub const VENT_TOP: f32 = 11000.0;
    pub const VENT_BODY_HZ: f32 = 520.0;
    pub const VENT_BODY_REL: f32 = 0.13;
    pub const STUTTER_GAP0: f32 = 0.155;
    pub const STUTTER_RATIO: f32 = 0.70;
    pub const STUTTER_COUNT: f32 = 7.0;
    pub const STUTTER_DUR: f32 = 0.075;
    pub const DUCK_FLOOR: f32 = 0.05;
    pub const DUCK_HOLD: f32 = 0.26;
    pub const DUCK_RATE: f32 = 6.5;
    pub const CHARGE_HP_LO: f32 = 1500.0;
    pub const CHARGE_HP_SPAN: f32 = 520.0;
    pub const CHARGE_TOP: f32 = 7200.0;
}

/// Where a one-shot voice goes.
#[derive(Clone, Copy, PartialEq)]
enum Bus {
    Brake,
    Aux,
    /// A point along the train (bogie).
    Joint(u8),
}

/// A burst of air: noise through a highpass that sweeps, with attack, hold and decay.
#[derive(Clone, Copy)]
struct Hiss {
    live: bool,
    t: f32,
    delay: f32,
    dur: f32,
    attack: f32,
    hold: f32,
    level: f32,
    f0: f32,
    f1: f32,
    q: f32,
    body: f32,
    hp: Biquad,
    top: Biquad,
    blp: Biquad,
    bus: Bus,
}

/// Level of the compressor in the auxiliaries bus.
const COMP_LEVEL: f32 = 0.5;

/// A short noise click through a bandpass (the 90 ms click buffer of the web
/// simulator: noise * exp(-26 t) * (1 - t), played at a chosen rate).
#[derive(Clone, Copy)]
struct Click {
    live: bool,
    t: f32,
    delay: f32,
    rate: f32,
    gain: f32,
    bp: Biquad,
    bus: Bus,
}

/// A swept tone with a fast attack and an exponential decay.
#[derive(Clone, Copy)]
struct Thump {
    live: bool,
    t: f32,
    delay: f32,
    f0: f32,
    f1: f32,
    sweep: f32,
    attack: f32,
    dur: f32,
    gain: f32,
    tri: bool,
    ph: f32,
    bus: Bus,
}

/// One inverter and motor group with its gearbox.
struct Group {
    pwm: Pwm,
    eq: [Biquad; 4],
    res1: Biquad,
    res2: Biquad,
    top: Biquad,
    hp: Biquad,
    slot: [Osc; 7],
    mesh: [Osc; 4],
    pinion: Osc,
    axle: Osc,
    rattle_bp: Biquad,
    gear_res: Biquad,
    gear_lp: Biquad,
    fan: Osc,
    fan_bp: Biquad,
    /// Speed and carrier ratio to the first group.
    ratio: f32,
    detune: f64,
}

/// A point along the train for the platform listener.
struct Emitter {
    delay: Delay,
    d: Smooth,
    g: Smooth,
    pan: Smooth,
    air: OnePole,
    off: f32,
}

/// Doors: a chime, the noise of the door leaves, and a thump at the end.
#[derive(Default)]
struct DoorVoice {
    /// 0 = idle, 1 = opening, 2 = closing.
    mode: u8,
    t: f32,
    osc: [Osc; 2],
    gate: f32,
    bp: Biquad,
    hp: Biquad,
    thump_due: u8,
    thumped: bool,
}

/// Seconds of door movement: opening, closing.
const DOOR_SLIDE: [f32; 2] = [2.3, 1.9];

/// A short squeal with clean harmonics: the pads grip in the last moment of a stop,
/// and sometimes again when the train settles.
#[derive(Clone, Copy, Default)]
struct Chirp {
    live: bool,
    t: f32,
    delay: f32,
    dur: f32,
    f0: f32,
    /// Rise of the pitch at the end, as a fraction.
    glide: f32,
    level: f32,
    ph: f32,
    h2: f32,
    h3: f32,
    wander: Wander,
}

/// Rate of the slow drift of a squeal tone, Hz.
const SQ_DRIFT_HZ: f32 = 4.0;
/// Bandwidth of the rough part of a squeal tone, as a fraction of its frequency.
const SQ_ROUGH_BW: f32 = 0.005;
/// The squeal starts below this speed, km/h.
const SQ_KMH: f32 = 11.0;
/// Level of the squeal tones.
const SQ_LEVEL: f32 = 0.065;

/// One squeal mode of a disc brake: a narrow tone that comes and goes.
struct SqMode {
    hz: f32,
    level: f32,
    osc: Osc,
    gain: f32,
    want: f32,
    /// Frequency factor: slow drift, and jumps in the last moment before the stop.
    bend: f32,
    wander: Wander,
    rough: Wander,
    /// Seconds until this tone starts, counted from the start of the squeal.
    delay: f32,
    /// Extra pitch at the start of the tone, as a fraction. It falls to zero.
    hook: f32,
}

#[derive(Default, Clone, Copy)]
struct Targets {
    // inverter
    pin: Option<PwmIn>,
    inv_gain: f32,
    slot_hz: f32,
    slot_gain: f32,
    f1: f32,
    // gear
    f_mesh: f32,
    revs: f32,
    axle_revs: f32,
    mesh_gain: [f32; 4],
    pinion_depth: f32,
    axle_depth: f32,
    rattle_gain: f32,
    fan_hz: f32,
    fan_gain: f32,
    // roll
    roll_in: f32,
    roll_out: f32,
    rumble: f32,
    wind: f32,
    ring: f32,
    flange: f32,
    // brake
    charge: f32,
    vent: f32,
    pad: f32,
    sq: [f32; 3],
    sq_modal: f32,
    sq_base: f32,
    sq_jit: f32,
    sq_am: f32,
    // aux
    blow: f32,
    vent_fan: f32,
    hum: f32,
    aux_tone: f32,
    comp_bus: f32,
}

pub struct Engine {
    fs: f32,
    inv_fs: f32,
    rng: Rng,
    t: f64,
    tg: Targets,
    groups: Vec<Group>,
    // smoothed gains
    s_inv: Smooth,
    s_slot: Smooth,
    s_mesh: [Smooth; 4],
    s_rattle: Smooth,
    s_pin: Smooth,
    s_axl: Smooth,
    s_fan: Smooth,
    s_roll_in: Smooth,
    s_roll_out: Smooth,
    s_rumble: Smooth,
    s_wind: Smooth,
    s_ring: Smooth,
    s_flange: Smooth,
    s_charge: Smooth,
    s_vent: Smooth,
    s_pad: Smooth,
    s_sq: [Smooth; 3],
    s_sqjit: Smooth,
    s_sqam: Smooth,
    s_blow: Smooth,
    s_ventfan: Smooth,
    s_hum: Smooth,
    s_compb: Smooth,
    s_tun: Smooth,
    s_mix: [Smooth; 7],
    s_lis: [Smooth; 3],
    // start chirp
    chirp_t: f32,
    chirp: Option<[f32; 4]>,
    chirp_osc: Osc,
    was_active: bool,
    // rolling noise
    brown: [f32; 2],
    roll_hp: [OnePole; 2],
    roll_lp1: [OnePole; 2],
    roll_lp2: [OnePole; 2],
    pink: [f32; 2],
    out_bp: [Biquad; 2],
    ring: [Biquad; 3],
    rumble_lp: Biquad,
    wind_hp: [Biquad; 2],
    flange_bp: [Biquad; 3],
    flange_am: OnePole,
    // joints and curves
    axle_seen: [i64; 6],
    next_points: f64,
    next_curve: f64,
    curve_end: f64,
    curve_amt: f32,
    // brake
    charge_hp: Biquad,
    charge_top: Biquad,
    vent_hp: Biquad,
    vent_peak: Biquad,
    vent_top: Biquad,
    vent_lp: Biquad,
    pad_bp: Biquad,
    sq_osc: Osc,
    sq_jit_lp: Biquad,
    sq_am_lp: Biquad,
    sq_f: [Biquad; 3],
    sq_hp: Biquad,
    sq_env: f32,
    sq_modes: Vec<SqMode>,
    s_sqm: Smooth,
    vent_body: f32,
    air_release: Option<[f32; 3]>,
    bc_prev: f32,
    vent_fired: bool,
    sq_on: bool,
    door: DoorVoice,
    door_cfg: Option<Doors>,
    door_gain: f32,
    air_pulse: Option<[f32; 2]>,
    pulse_ref: f32,
    pulse_wait: f32,
    sq_mod: f32,
    was_moving: bool,
    hiss_top: Option<f32>,
    stop_chirp: [Chirp; 3],
    vent_duck: f32,
    vent_hold: f32,
    // aux
    blow_bp: Biquad,
    vent_lp1: OnePole,
    vent_lp2: OnePole,
    vent_brown: f32,
    hum: [Osc; 3],
    aux_osc: [Osc; 6],
    aux_hz: [f32; 6],
    // AC supply: tones of the line converter and the transformer hum.
    line: Vec<(f32, f32, Osc)>,
    line_hum: f32,
    line_on: bool,
    line_g: f32,
    line_hum_osc: [Osc; 3],
    comp: crate::comp::Compressor,
    comp_running: bool,
    // voices
    hiss: [Hiss; 16],
    click: [Click; 24],
    thump: [Thump; 24],
    // listener and space
    emit: Vec<Emitter>,
    x_front: f32,
    reverb: Reverb,
    dynamics: Dynamics,
    listener: Listener,
    /// 0 = open air, 1 = tunnel.
    pub tunnel: f32,
}

fn safe_hz(f: f32) -> f32 {
    if f.is_finite() { f.clamp(10.0, 18000.0) } else { 10.0 }
}

impl Engine {
    pub fn new(fs: f32) -> Self {
        let mut rng = Rng::new(0x51a7_e001);
        let sm = |tau: f32| Smooth::new(fs, tau);
        let groups = (0..2)
            .map(|i| Group {
                pwm: Pwm::new(fs, 11 + i as u32 * 97),
                eq: [Biquad::default(); 4],
                res1: Biquad::default(),
                res2: Biquad::default(),
                top: Biquad::default(),
                hp: {
                    let mut b = Biquad::default();
                    b.highpass(fs, 55.0, 0.707);
                    b
                },
                slot: [Osc { ph: rng.uni() }; 7],
                mesh: [Osc { ph: rng.uni() }; 4],
                pinion: Osc { ph: rng.uni() },
                axle: Osc { ph: rng.uni() },
                rattle_bp: Biquad::default(),
                gear_res: Biquad::default(),
                gear_lp: {
                    let mut b = Biquad::default();
                    b.lowpass(fs, 7000.0, 0.7);
                    b
                },
                fan: Osc::default(),
                fan_bp: Biquad::default(),
                // The two groups run at the same speed and carrier: a difference gives
                // a beat on each tone, which the recordings do not have.
                ratio: 1.0,
                detune: 1.0,
            })
            .collect();
        let bq = |f: &dyn Fn(&mut Biquad)| {
            let mut b = Biquad::default();
            f(&mut b);
            b
        };
        let dead_hiss = Hiss {
            live: false,
            t: 0.0,
            delay: 0.0,
            dur: 0.0,
            attack: 0.0,
            hold: 0.0,
            level: 0.0,
            f0: 1000.0,
            f1: 1000.0,
            q: 0.7,
            body: 0.0,
            hp: Biquad::default(),
            top: Biquad::default(),
            blp: Biquad::default(),
            bus: Bus::Brake,
        };
        let dead_click =
            Click { live: false, t: 0.0, delay: 0.0, rate: 1.0, gain: 0.0, bp: Biquad::default(), bus: Bus::Aux };
        let dead_thump = Thump {
            live: false,
            t: 0.0,
            delay: 0.0,
            f0: 100.0,
            f1: 50.0,
            sweep: 0.05,
            attack: 0.0,
            dur: 0.1,
            gain: 0.0,
            tri: false,
            ph: 0.0,
            bus: Bus::Aux,
        };
        // Points along the train, metres behind the front.
        let emit = [6.0f32, 22.0, 40.0, 58.0]
            .iter()
            .map(|&off| Emitter {
                delay: Delay::new((fs * 8.0) as usize),
                d: sm(0.08),
                g: sm(0.05),
                pan: sm(0.05),
                air: OnePole::new(fs, 12000.0),
                off,
            })
            .collect();
        let mut e = Self {
            fs,
            inv_fs: 1.0 / fs,
            t: 0.0,
            tg: Targets::default(),
            groups,
            s_inv: sm(0.03),
            s_slot: sm(0.04),
            s_mesh: [sm(0.06); 4],
            s_rattle: sm(0.09),
            s_pin: sm(0.08),
            s_axl: sm(0.08),
            s_fan: sm(0.2),
            s_roll_in: sm(0.08),
            s_roll_out: sm(0.08),
            s_rumble: sm(0.08),
            s_wind: sm(0.08),
            s_ring: sm(0.1),
            s_flange: sm(0.12),
            s_charge: sm(0.035),
            s_vent: sm(0.045),
            s_pad: sm(0.07),
            s_sq: [sm(0.05); 3],
            s_sqjit: sm(0.06),
            s_sqam: sm(0.06),
            s_blow: sm(0.25),
            s_ventfan: sm(0.4),
            s_hum: sm(0.25),
            s_compb: sm(0.05),
            s_tun: sm(0.35),
            s_mix: [sm(0.05); 7],
            s_lis: [sm(0.15); 3],
            chirp_t: -1.0,
            chirp: None,
            chirp_osc: Osc::default(),
            was_active: false,
            brown: [0.0; 2],
            roll_hp: [OnePole::new(fs, 22.0); 2],
            roll_lp1: [OnePole::new(fs, 900.0); 2],
            roll_lp2: [OnePole::new(fs, 2000.0); 2],
            pink: [0.0; 2],
            out_bp: [Biquad::default(); 2],
            ring: [Biquad::default(); 3],
            rumble_lp: Biquad::default(),
            wind_hp: [Biquad::default(); 2],
            flange_bp: [Biquad::default(); 3],
            flange_am: OnePole::new(fs, 9.0),
            axle_seen: [0; 6],
            next_points: 400.0,
            next_curve: 300.0,
            curve_end: 0.0,
            curve_amt: 0.0,
            charge_hp: Biquad::default(),
            charge_top: bq(&|b| b.lowpass(fs, air::CHARGE_TOP, 0.6)),
            vent_hp: Biquad::default(),
            vent_peak: bq(&|b| b.peaking(fs, 2000.0, 1.5, 3.5)),
            vent_top: bq(&|b| b.lowpass(fs, air::VENT_TOP, 0.55)),
            vent_lp: bq(&|b| b.lowpass(fs, air::VENT_BODY_HZ, 0.8)),
            pad_bp: Biquad::default(),
            sq_osc: Osc::default(),
            sq_jit_lp: bq(&|b| b.lowpass(fs, 26.0, 0.7)),
            sq_am_lp: bq(&|b| b.lowpass(fs, 55.0, 1.2)),
            sq_f: [Biquad::default(); 3],
            sq_hp: Biquad::default(),
            sq_env: 0.0,
            sq_modes: Vec::new(),
            s_sqm: sm(0.03),
            vent_body: 1.0,
            air_release: None,
            bc_prev: 0.0,
            vent_fired: false,
            sq_on: false,
            door: DoorVoice::default(),
            door_cfg: None,
            door_gain: 1.0,
            air_pulse: None,
            pulse_ref: 0.0,
            pulse_wait: 0.0,
            sq_mod: 0.5,
            was_moving: false,
            hiss_top: None,
            stop_chirp: [Chirp::default(); 3],
            vent_duck: 1.0,
            vent_hold: 0.0,
            blow_bp: bq(&|b| b.bandpass(fs, 380.0, 0.5)),
            vent_lp1: OnePole::new(fs, 30.0),
            vent_lp2: OnePole::new(fs, 700.0),
            vent_brown: 0.0,
            hum: [Osc::default(); 3],
            aux_osc: [Osc::default(); 6],
            aux_hz: [0.0; 6],
            line: Vec::new(),
            line_hum: 0.0,
            line_on: false,
            line_g: 0.0,
            line_hum_osc: [Osc::default(); 3],
            comp: crate::comp::Compressor::new(fs),
            comp_running: false,
            hiss: [dead_hiss; 16],
            click: [dead_click; 24],
            thump: [dead_thump; 24],
            emit,
            x_front: 30.0,
            reverb: Reverb::new(fs),
            dynamics: Dynamics::new(fs),
            listener: Listener::Saloon,
            tunnel: 0.0,
            rng,
        };
        for (i, f) in [1100.0f32, 1900.0, 2750.0].iter().enumerate() {
            e.ring[i].bandpass(fs, *f, 9.0);
        }
        e
    }

    /// A new train: filters that depend only on the preset.
    pub fn apply_preset(&mut self, p: &Preset) {
        let fs = self.fs;
        self.sq_modes = p
            .mech
            .squeal
            .iter()
            .map(|m| SqMode { hz: m[0] as f32, level: m[1] as f32, osc: Osc::default(), gain: 0.0, want: 0.5, bend: 1.0, wander: Wander::default(), rough: Wander::default(), delay: 0.0, hook: 0.0 })
            .collect();
        self.door_cfg = p.mech.doors.clone();
        self.comp.set_kind(p.mech.comp_stroke as f32);
        self.door.bp.bandpass(self.fs, 700.0, 0.8);
        self.door.hp.lowpass(self.fs, 2200.0, 0.7);
        self.air_pulse = p.mech.air_pulse.map(|r| [r[0] as f32, r[1] as f32]);
        self.air_release = p.mech.air_release.map(|r| [r[0] as f32, r[1] as f32, r[2] as f32]);
        match self.air_release {
            Some(r) => {
                // A bright jet: the measured release has its energy at 4 to 6.3 kHz.
                self.vent_top.lowpass(fs, safe_hz(r[1]), 0.6);
                self.vent_peak.peaking(fs, safe_hz((r[0] * r[1]).sqrt()), 1.2, 4.0);
                self.vent_body = 0.0;
            }
            None => {
                self.vent_top.lowpass(fs, air::VENT_TOP, 0.55);
                self.vent_peak.peaking(fs, 2000.0, 1.5, 3.5);
                self.vent_body = 1.0;
            }
        }
        let d = &p.drive;
        for g in &mut self.groups {
            g.res1.peaking(fs, safe_hz(d.res.f as f32), d.res.q as f32, d.res.g as f32);
            // A second body mode, less strong.
            g.res2.peaking(fs, safe_hz(d.res.f as f32 * 2.35), d.res.q as f32 * 1.6, d.res.g as f32 * 0.55);
            g.gear_res.peaking(fs, safe_hz(p.mech.gear_res as f32), 1.6, 6.0);
        }
        for (i, hz) in self.aux_hz.iter_mut().enumerate() {
            *hz = p.mech.aux_tones.get(i).copied().unwrap_or(0.0) as f32;
        }
        let line: Vec<[f64; 2]> = p.ac.as_ref().map(|a| a.line.clone()).unwrap_or_default();
        if line.len() != self.line.len() || line.iter().zip(&self.line).any(|(a, b)| a[0] as f32 != b.0 || a[1] as f32 != b.1) {
            self.line = line.iter().map(|l| (l[0] as f32, l[1] as f32, Osc::default())).collect();
        }
        self.line_hum = p.ac.as_ref().map_or(0.0, |a| a.hum as f32);
        if p.ac.is_none() {
            self.line_on = false;
        }
    }

    /// The line converter runs (the main breaker is closed on the AC supply).
    pub fn set_line(&mut self, on: bool) {
        self.line_on = on;
    }

    /// The sounds of a change of supply at a stand. To AC: the pantograph goes up and
    /// meets the wire, then the main breaker closes. To DC: the breaker opens, then
    /// the pantograph comes down. The times are estimates.
    pub fn supply_change(&mut self, to_ac: bool) {
        if to_ac {
            self.hiss_top = Some(5000.0);
            self.hiss(0.0, 1500.0, 900.0, 0.05, 0.9, 0.5, 0.09, 0.0, Bus::Aux);
            self.thump(1.5, 140.0, 70.0, 0.06, 0.0, 0.14, 0.10, true, Bus::Aux);
            self.click(1.5, 1.3, 1100.0, 1.4, 0.06, Bus::Aux);
            self.thump(3.0, 210.0, 78.0, 0.05, 0.0, 0.10, 0.13, true, Bus::Aux);
            self.click(3.0, 1.2, 900.0, 1.4, 0.10, Bus::Aux);
        } else {
            self.line_on = false;
            self.thump(0.3, 210.0, 78.0, 0.05, 0.0, 0.10, 0.13, true, Bus::Aux);
            self.click(0.3, 1.2, 900.0, 1.4, 0.10, Bus::Aux);
            self.hiss_top = Some(5000.0);
            self.hiss(1.2, 1500.0, 900.0, 0.05, 0.7, 0.5, 0.09, 0.0, Bus::Aux);
            self.thump(2.2, 120.0, 60.0, 0.06, 0.0, 0.16, 0.09, true, Bus::Aux);
        }
    }

    // ---- one-shot voices ---------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn hiss(&mut self, delay: f32, f0: f32, f1: f32, attack: f32, dur: f32, hold: f32, level: f32, body: f32, bus: Bus) {
        let fs = self.fs;
        let top = self.hiss_top.take().unwrap_or(air::VENT_TOP);
        if let Some(h) = self.hiss.iter_mut().find(|h| !h.live) {
            *h = Hiss {
                live: true,
                t: 0.0,
                delay,
                dur,
                attack,
                hold,
                level,
                f0: safe_hz(f0),
                f1: safe_hz(f1),
                q: air::VENT_HP_Q,
                body,
                hp: Biquad::default(),
                top: Biquad::default(),
                blp: Biquad::default(),
                bus,
            };
            h.top.lowpass(fs, top, 0.55);
            h.blp.lowpass(fs, air::VENT_BODY_HZ, 0.8);
            h.hp.highpass(fs, h.f0, h.q);
        }
    }

    /// The sounds of the last moment of a stop, as measured on the S7: a harsh squeal
    /// chirp, a burst of air 0.25 s later, and valve ticks.
    fn stop_sounds(&mut self, airl: f32) {
        if !self.sq_modes.is_empty() {
            // One chirp only. The recording has a second chirp at one stop of three,
            // but alone in the silence it sounds like a fault.
            for i in 0..1 {
                let c = Chirp {
                    live: true,
                    t: 0.0,
                    delay: if i == 0 { 0.0 } else { self.rng.range(0.7, 2.6) },
                    dur: self.rng.range(0.14, 0.40),
                    f0: self.rng.range(1900.0, 2950.0),
                    glide: if self.rng.uni() < 0.4 { self.rng.range(0.03, 0.09) } else { 0.0 },
                    level: 0.105 * self.rng.range(0.8, 1.1),
                    ph: 0.0,
                    h2: self.rng.range(0.06, 0.25),
                    h3: self.rng.range(0.02, 0.10),
                    wander: Wander::default(),
                };
                self.stop_chirp[i] = c;
            }
        }
        if self.air_release.is_some() {
            // Measured: 0.2 s, most energy at 2 to 5 kHz.
            self.hiss_top = Some(3000.0);
            self.hiss(0.25, 2000.0, 1700.0, 0.006, 0.20, 0.8, 0.42 * airl, 0.0, Bus::Brake);
            // Valve ticks, most of them in pairs 25 ms apart.
            let mut t = 0.5;
            for _ in 0..5 {
                t += self.rng.range(0.03, 0.45);
                let g = 0.034 * self.rng.range(0.5, 1.2) * airl;
                self.click(t, 3.2, 6200.0, 1.4, g, Bus::Brake);
                if self.rng.uni() < 0.7 {
                    self.click(t + 0.025, 3.2, 6200.0, 1.4, g * 0.8, Bus::Brake);
                }
            }
        }
    }

    fn click(&mut self, delay: f32, rate: f32, hz: f32, q: f32, gain: f32, bus: Bus) {
        let fs = self.fs;
        if let Some(c) = self.click.iter_mut().find(|c| !c.live) {
            *c = Click { live: true, t: 0.0, delay, rate, gain, bp: Biquad::default(), bus };
            c.bp.bandpass(fs, safe_hz(hz), q);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn thump(&mut self, delay: f32, f0: f32, f1: f32, sweep: f32, attack: f32, dur: f32, gain: f32, tri: bool, bus: Bus) {
        if let Some(t) = self.thump.iter_mut().find(|t| !t.live) {
            *t = Thump { live: true, t: 0.0, delay, f0, f1, sweep, attack, dur, gain, tri, ph: 0.0, bus };
        }
    }

    /// Distributor or brake valve: a dull mechanical knock.
    fn clack(&mut self, strength: f32) {
        let a = 0.075 * strength;
        self.thump(0.0, 210.0, 78.0, 0.05, 0.0, 0.09, a, true, Bus::Brake);
        let r = self.rng.range(1.1, 1.4);
        self.click(0.0, r, 900.0, 1.4, a * 0.7, Bus::Brake);
    }

    /// Master controller relay.
    /// Starts the doors: the chime first, then the movement.
    pub fn door_cmd(&mut self, open: bool) {
        self.door.mode = if open { 1 } else { 2 };
        self.door.t = 0.0;
        self.door.thumped = false;
        if self.door_cfg.as_ref().is_some_and(|c| c.air) {
            let at = self.door_slide_start(open);
            self.hiss_top = Some(7000.0);
            self.hiss(at, 2600.0, 1500.0, 0.01, 0.45, 0.5, 0.12 * self.door_gain, 0.0, Bus::Aux);
        }
    }

    pub fn door_busy(&self) -> bool {
        self.door.mode != 0
    }

    /// Time from the door command to the start of the movement, s.
    fn door_slide_start(&self, open: bool) -> f32 {
        match (&self.door_cfg, open) {
            // The S7 chime starts 0.3 s after the doors (measured).
            (Some(c), true) if !c.harm.is_empty() && !c.open.is_empty() => 0.0,
            (_, true) => 0.25,
            (Some(c), false) => c.intro.iter().map(|n| n[2] as f32).sum::<f32>() + c.close[3] as f32 + 0.15,
            (None, false) => 0.3,
        }
    }

    /// One sample of the door sounds.
    fn door_tick(&mut self, inv_fs: f32) -> f32 {
        if self.door.mode == 0 {
            return 0.0;
        }
        let open = self.door.mode == 1;
        let start = self.door_slide_start(open);
        let w = self.rng.white();
        let d = &mut self.door;
        d.t += inv_fs;
        let t = d.t;
        // Chime.
        let (mut on, mut hz, mut hz2, mut decay) = (false, 0.0f32, 0.0f32, 1.0f32);
        let mut chime_len = 0.0f32;
        let mut harm: &[f64] = &[];
        let mut rich = false;
        if let Some(c) = &self.door_cfg {
            if open {
                let mut t0 = if c.harm.is_empty() { 0.0 } else { 0.3 };
                harm = &c.harm;
                rich = !harm.is_empty();
                chime_len = t0 + c.open.iter().map(|n| n[2] as f32).sum::<f32>();
                for n in &c.open {
                    let len = n[2] as f32;
                    if t >= t0 && t < t0 + len && n[0] > 0.0 {
                        on = true;
                        hz = n[0] as f32;
                        hz2 = n[1] as f32;
                        decay = (-(t - t0) * 2.2).exp();
                    }
                    t0 += len;
                }
            } else {
                // Intro notes (for example the two notes before the announcement).
                let mut t0 = 0.0;
                for n in &c.intro {
                    let len = n[2] as f32;
                    if t >= t0 && t < t0 + len && n[0] > 0.0 {
                        on = true;
                        rich = !c.harm.is_empty();
                        harm = &c.harm;
                        hz = n[0] as f32;
                        decay = (-(t - t0) * 1.5).exp();
                    }
                    t0 += len;
                }
                let tb = t - t0;
                if tb >= 0.0 && tb < c.close[3] as f32 && c.close[0] > 0.0 {
                on = (tb * 1000.0) % (c.close[1].max(1.0) as f32) < c.close[2] as f32;
                hz = c.close[0] as f32;
                hz2 = hz * 1.5;
                decay = 1.0;
                }
            }
        }
        // A chime with harmonics has a soft start and a soft end (about 20 and 60 ms).
        let gk = if rich { if on { 0.001 } else { 0.00035 } } else { 0.02 };
        d.gate += (if on { decay } else { 0.0 } - d.gate) * gk;
        let mut y = 0.0;
        if d.gate > 1e-4 {
            if rich {
                // A note with harmonics, as from the saloon loudspeakers.
                let ph = TAU * d.osc[0].advance(hz.max(50.0), inv_fs);
                let mut s = 0.0;
                for (i, a) in harm.iter().enumerate() {
                    s += (ph * (i + 1) as f32).sin() * *a as f32;
                }
                y += s * d.gate * 0.03;
            } else {
                let a = d.osc[0].sine(hz.max(50.0), inv_fs);
                let b = if hz2 > 0.0 { d.osc[1].sine(hz2, inv_fs) * if open { 0.6 } else { 0.18 } } else { 0.0 };
                y += (a + b) * d.gate * 0.06;
            }
        }
        // The door leaves: a low rumble with a slow rise and fall.
        let len = DOOR_SLIDE[if open { 0 } else { 1 }];
        let u = (t - start) / len;
        if (0.0..1.0).contains(&u) {
            let env = (u * 12.0).min(1.0) * ((1.0 - u) * 14.0).min(1.0) * (0.75 + 0.25 * (u * 9.0).sin());
            y += d.hp.tick(d.bp.tick(w)) * env * 0.2;
        } else if u >= 1.0 {
            if !d.thumped {
                d.thumped = true;
                d.thump_due = if open { 1 } else { 2 };
            }
            // A long chime continues after the doors have stopped.
            if t >= chime_len + 0.3 {
                d.mode = 0;
            }
        }
        y * self.door_gain
    }

    pub fn relay_click(&mut self) {
        let k = if self.listener == Listener::Cab { 1.8 } else { 1.0 };
        self.click(0.0, 1.6, 1400.0, 2.2, 0.10 * k, Bus::Aux);
        self.thump(0.0, 120.0, 120.0, 0.1, 0.0, 0.10, 0.09 * k, false, Bus::Aux);
    }

    /// Emergency: the brake pipe dumps to atmosphere.
    pub fn brake_pipe_dump(&mut self) {
        self.hiss(0.0, 1900.0, 1000.0, 0.012, 2.4, 0.35, 0.30, 0.30 * air::VENT_BODY_REL, Bus::Brake);
        self.clack(1.3);
    }

    /// The stutter at the start of a release: chuffs with gaps of 160, 100, 80 ms
    /// that close up into the continuous jet.
    fn release_stutter(&mut self, strength: f32) {
        let k = strength.clamp(0.0, 1.4);
        let n = ((air::STUTTER_COUNT * k.min(1.0)).round() as usize).max(2);
        let (mut t, mut gap) = (0.0, air::STUTTER_GAP0);
        for i in 0..n {
            let grow = 0.72 + 0.28 * (i as f32 / (n - 1).max(1) as f32);
            let dur = (gap * 0.85).clamp(0.045, air::STUTTER_DUR);
            self.hiss(t, 520.0, 1150.0, 0.004, dur, 0.55, 0.30 * k * grow, 0.30 * k * grow * 0.26, Bus::Brake);
            t += gap;
            gap *= air::STUTTER_RATIO;
        }
        self.clack(0.35 * k);
    }

    pub fn set_compressor(&mut self, on: bool) {
        if on == self.comp_running {
            return;
        }
        self.comp_running = on;
        self.comp.set(on);
        if !on {
            // The unloader lets go.
            self.hiss(0.0, 2400.0, 1500.0, 0.008, 0.5, 0.4, 0.17, 0.0, Bus::Aux);
        }
    }

    pub fn compressor_running(&self) -> bool {
        self.comp_running
    }

    fn joint(&mut self, bogie: u8, kmh: f32, weight: f32) {
        let amp = 0.16 * (kmh / 45.0).powf(0.7).min(1.0) * self.rng.range(0.7, 1.3) * weight;
        let hz = 90.0 + 260.0 * (kmh / 70.0).min(1.0) + self.rng.range(0.0, 60.0);
        let rate = self.rng.range(0.7, 1.3);
        self.click(0.0, rate, hz, 1.1, amp * 1.6, Bus::Joint(bogie));
        // The body answers on its suspension.
        let f = self.rng.range(62.0, 84.0);
        self.thump(0.004, f * 1.5, f, 0.03, 0.004, 0.16, amp * 0.9, false, Bus::Joint(bogie));
    }

    // ---- control rate -------------------------------------------------------

    /// Sets all targets from the drive state. Call one time for each block.
    #[allow(clippy::too_many_arguments)]
    pub fn control(&mut self, preset: &Preset, st: &State, dt: f32, sc: &Scenery, mix: &Mix) {
        let fs = self.fs;
        self.t += dt as f64;
        self.listener = sc.listener;
        let d = &preset.drive;
        let mech = &preset.mech;
        let kmh = st.kmh as f32;
        let outside = sc.listener == Listener::Platform;
        let mut tg = Targets::default();

        // Scene: tunnel or open air. "Mixed" changes by distance.
        let tun = match sc.scene {
            Scene::Open => 0.0,
            Scene::Tunnel => 1.0,
            Scene::Mixed => {
                let x = st.distance.rem_euclid(1500.0);
                if x < 850.0 { 1.0 } else { 0.0 }
            }
        };
        self.tunnel = tun;

        // ---- inverter ----
        let fade = if st.fc > 1.0 || st.mode == PulseMode::Off { st.inv_fade as f32 } else { 0.0 };
        let lvl = d.level as f32 * (0.30 * st.inv_flux as f32 + 0.70 * st.inv_level as f32);
        let f_base = traction::base_frequency(d) as f32;
        // Voltage boost at low speed (stator resistance), about 4 % under torque.
        let m = (st.mod_index as f32).max(0.035 + 0.02 * st.torque as f32);
        let hold = st.mode == PulseMode::Hold;
        let mode = if hold { PulseMode::Async } else { st.mode };
        tg.pin = Some(PwmIn {
            f1: st.f1 as f32,
            fc: st.fc as f32,
            mode,
            n: st.n,
            m: if hold { m.max(0.3) } else { m },
            depth: st.depth as f32,
            sweep: st.sweep as f32,
            duty: st.duty as f32,
            f_base,
            // Flux ripple (radial force), torque ripple, phase ripple, common mode.
            // The dither haze uses the steady sum of the three phases.
            mix: if mode == PulseMode::Rand && st.sweep <= 0.0 { [0.0, 0.0, 0.0, 0.015, 1.1] } else { [0.61, 0.61, 0.0, 0.015, 0.0] },
        });
        // Ripple is in proportion to the voltage at low modulation index, and a real
        // drive is not that quiet at a start: the motor current is at its largest
        // there. This law keeps the level about constant from 5 km/h up.
        let law = 1.0 / (0.10 + m).powf(0.75);
        let rand_lvl = if st.mode == PulseMode::Rand { d.rand.level as f32 * 0.5 } else { 1.0 };
        let chop = if st.mode == PulseMode::Chopper { 0.25 } else { 1.0 };
        tg.inv_gain = if st.mode == PulseMode::Off { 0.0 } else { fade * lvl * law * rand_lvl * chop * 3.2 };
        tg.f1 = st.f1 as f32;
        // Rotor slot tones: slots * rotor rev/s, with sidebands at 2 f1.
        let f_rot_el = (traction::stator_per_kmh(&preset.train) * st.kmh) as f32;
        tg.slot_hz = d.slots as f32 / preset.train.poles as f32 * f_rot_el;
        let lo = (tg.slot_hz / 150.0).min(1.0);
        tg.slot_gain = if d.chopper.is_some() {
            0.0
        } else {
            fade * lvl * d.slot_level as f32 * lo * 0.05 * (1.0 - (tg.slot_hz / 5000.0).min(1.0))
        };
        // Start chirp (S7): when power comes on at a stand.
        if st.active && !self.was_active && kmh < 3.0 && !st.braking {
            self.chirp_t = 0.0;
        }
        if !st.active {
            self.chirp_t = -1.0;
        }
        self.was_active = st.active;
        self.chirp = d.chirp.map(|c| [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32 * lvl]);

        // Carrier-group trim and tone filters.
        let top_hz = safe_hz(3800.0 * d.bright as f32 * if outside { 2.2 } else { 1.0 });
        let trims = d.groups_trim.unwrap_or([0.0; 4]);
        let tonal = matches!(st.mode, PulseMode::Async | PulseMode::Rand | PulseMode::Hold | PulseMode::Sync);
        for g in &mut self.groups {
            g.top.lowpass(fs, top_hz, 0.6);
            for k in 0..4 {
                let hz = st.fc as f32 * (k + 1) as f32;
                let db = if tonal && hz > 60.0 && hz < 0.4 * fs { trims[k] as f32 } else { 0.0 };
                g.eq[k].peaking(fs, safe_hz(hz), 2.2, db);
            }
        }

        // ---- gear mesh ----
        let revs = st.rpm as f32 / 60.0;
        tg.revs = revs;
        tg.axle_revs = revs / (preset.train.gear as f32).max(1e-6);
        tg.f_mesh = revs * mech.teeth as f32;
        // Whine needs torque through the box; braking counts as load.
        let load = (st.torque as f32).abs().min(1.0);
        let spd = (kmh / 12.0).min(1.0);
        let gl = mech.gear_level as f32 * spd * 0.16;
        const W: [f32; 4] = [1.00, 0.62, 0.34, 0.18];
        for i in 0..4 {
            let f = tg.f_mesh * (i + 1) as f32;
            let roll = if f > 5500.0 { 5500.0 / f } else { 1.0 };
            tg.mesh_gain[i] = gl * W[i] * roll * (0.30 + 0.70 * load);
        }
        let md = mech.gear_mod as f32;
        self.sq_mod = (mech.squeal_mod as f32).clamp(0.0, 1.0);
        tg.pinion_depth = md * 0.62 * spd;
        tg.axle_depth = md * 0.30 * spd;
        tg.rattle_gain = gl * 0.55 * spd * (1.0 - load * 1.35).max(0.0);
        // Motor fan: blade tone and air noise, rises fast with motor speed.
        tg.fan_hz = revs * mech.fan_blades as f32;
        tg.fan_gain = if mech.fan_blades > 0.0 { 0.05 * (revs / 60.0).min(1.5).powf(2.5) } else { 0.0 };
        for g in &mut self.groups {
            g.rattle_bp.bandpass(fs, safe_hz(tg.f_mesh * g.ratio), 2.2);
            g.fan_bp.bandpass(fs, safe_hz(tg.fan_hz * g.ratio * 1.8 + 300.0), 0.7);
        }

        // ---- rolling noise, wind ----
        let v = (kmh / preset.train.vmax as f32).clamp(0.0, 1.3);
        let v60 = kmh / 60.0;
        // Inside: structure-borne, level about 30 log10(v).
        tg.roll_in = mech.roll_level as f32 * 0.50 * v60.powf(1.5).min(2.2);
        tg.rumble = mech.rumble as f32 * 0.22 * v60.powf(1.2).min(2.0);
        tg.roll_out = mech.roll_level as f32 * 0.34 * v.powf(0.75);
        tg.ring = mech.roll_level as f32 * 0.05 * v60.powf(1.6).min(2.0);
        tg.wind = 0.16 * v.powf(2.4);
        for c in 0..2 {
            self.roll_lp1[c].set(fs, 350.0 + 900.0 * v60.min(1.6));
            self.out_bp[c].bandpass(fs, safe_hz(280.0 + 1500.0 * v.powf(0.8)), 0.55);
            self.wind_hp[c].highpass(fs, safe_hz(1500.0 + 2200.0 * v), 0.707);
        }
        self.rumble_lp.lowpass(fs, safe_hz(70.0 + 190.0 * v), 1.4);

        // Joints: one impact for each axle at each joint. Axle positions along the
        // car, m: two bogies of this car and the first bogie of the next car.
        const AXLES: [f64; 6] = [0.0, 2.1, 13.4, 15.5, 19.6, 21.7];
        let jl = mech.joint_len.max(3.0);
        for (i, off) in AXLES.iter().enumerate() {
            let k = ((st.distance - off) / jl).floor() as i64;
            if k != self.axle_seen[i] {
                self.axle_seen[i] = k;
                if kmh > 2.5 {
                    if sc.jointed {
                        self.joint((i / 2) as u8, kmh, 1.0);
                    } else if k % 6 == 0 {
                        // Welded rail: a weak mark at a weld, now and then.
                        self.joint((i / 2) as u8, kmh, 0.22);
                    }
                }
            }
            // Points and crossings: a heavier double knock.
            if st.distance - off >= self.next_points && st.distance - off - (kmh as f64 / 3.6) * dt as f64 <= self.next_points && kmh > 4.0 {
                self.joint((i / 2) as u8, kmh, 1.9);
                self.joint((i / 2) as u8, kmh, 1.2);
            }
        }
        if st.distance - AXLES[5] > self.next_points + 1.0 {
            self.next_points = st.distance + self.rng.range(350.0, 1100.0) as f64;
        }

        // Curves: flange squeal at low and middle speed.
        if sc.curves > 0.01 && st.distance > self.next_curve {
            if st.distance < self.curve_end {
                let w = ((kmh - 8.0) / 10.0).clamp(0.0, 1.0) * ((70.0 - kmh) / 20.0).clamp(0.0, 1.0);
                tg.flange = self.curve_amt * w;
            } else if self.curve_end > self.next_curve {
                self.next_curve = st.distance + (self.rng.range(250.0, 1400.0) / sc.curves.max(0.05) * 0.4) as f64;
                self.curve_end = 0.0;
            } else {
                self.curve_end = st.distance + self.rng.range(70.0, 260.0) as f64;
                self.curve_amt = self.rng.range(0.25, 1.0) * sc.curves.min(1.0);
                let base = self.rng.range(2500.0, 3400.0);
                for (i, r) in [1.0f32, 1.52, 2.17].iter().enumerate() {
                    self.flange_bp[i].bandpass(fs, base * r, 60.0);
                }
            }
        }

        // ---- pneumatics ----
        let airl = mech.air_level as f32;
        let (bc, rate) = (st.bc as f32, st.bc_rate as f32);
        let (charging, venting) = (rate.max(0.0), (-rate).max(0.0));
        self.charge_hp.highpass(fs, safe_hz(air::CHARGE_HP_LO + air::CHARGE_HP_SPAN * bc), 0.7);
        // The measured train (S7) applies its brakes almost without a hiss.
        let quiet = if self.air_release.is_some() { 0.3 } else { 1.0 };
        tg.charge = (charging * 0.36).min(0.26) * airl * quiet;
        self.door_gain = match sc.listener {
            Listener::Saloon => 1.0,
            Listener::Cab => 0.3,
            Listener::Platform => 0.55,
        };
        if self.door.thump_due != 0 {
            // The leaves hit their stops: louder when they close.
            let g = if self.door.thump_due == 2 { 1.0 } else { 0.45 } * self.door_gain;
            self.door.thump_due = 0;
            self.thump(0.0, 95.0, 55.0, 0.3, 0.002, 0.16, 0.24 * g, false, Bus::Aux);
            self.thump(0.11, 80.0, 50.0, 0.3, 0.002, 0.14, 0.15 * g, false, Bus::Aux);
            self.click(0.0, 1.4, 900.0, 1.5, 0.10 * g, Bus::Aux);
            self.click(0.11, 1.4, 1100.0, 1.5, 0.06 * g, Bus::Aux);
        }
        self.pulse_wait -= dt;
        if let Some(pu) = self.air_pulse {
            // Release in pulses: one short burst each time the pressure has fallen by one
            // step. The pressure falls more slowly near the end, so the pulses do also.
            self.vent_hp.highpass(fs, safe_hz(3000.0), 0.9);
            if bc > self.pulse_ref {
                self.pulse_ref = bc;
            } else if self.pulse_ref - bc >= pu[0] && self.pulse_wait <= 0.0 && bc > 0.02 {
                self.pulse_ref = bc;
                self.pulse_wait = 0.085;
                let dur = self.rng.range(0.055, 0.085);
                let lvl = pu[1] * airl * self.rng.range(0.8, 1.1) * (0.55 + 0.9 * bc).min(1.0);
                self.hiss_top = Some(9000.0);
                self.hiss(0.0, 3600.0, 2600.0, 0.003, dur, 0.55, lvl, 0.0, Bus::Brake);
                self.click(0.0, 3.0, 5200.0, 1.2, lvl * 0.25, Bus::Brake);
            }
        } else if let Some(r) = self.air_release {
            // Measured release (S7): one sharp burst of 0.2 s, then the jet falls
            // with the cylinder pressure. No stutter.
            self.vent_hp.highpass(fs, safe_hz(r[0]), 0.9);
            if venting > 0.04 && !self.vent_fired {
                // The brake also eases a little after the stop: a weaker burst.
                let k = if st.braking { 0.45 } else { 1.0 };
                self.hiss(0.0, r[0] * 1.15, r[0], 0.008, 0.22, 0.7, r[2] * airl * k, 0.0, Bus::Brake);
                self.clack(0.3);
            }
        } else {
            self.vent_hp.highpass(fs, safe_hz(air::VENT_HP_LO + air::VENT_HP_SPAN * bc.min(1.0)), air::VENT_HP_Q);
            if venting > 0.04 && !self.vent_fired {
                self.release_stutter((venting / 0.35).min(1.0) * airl);
                self.vent_duck = air::DUCK_FLOOR;
                self.vent_hold = air::DUCK_HOLD;
            }
        }
        // The last moment of a stop.
        if self.was_moving && kmh < 0.6 && st.braking {
            self.stop_sounds(airl);
        }
        self.was_moving = if kmh > 2.0 { true } else if kmh < 0.6 { false } else { self.was_moving };
        // Fire one time for each release: armed again when the jet has stopped.
        self.vent_fired = if venting > 0.04 { true } else if venting < 0.005 { false } else { self.vent_fired };
        if self.vent_hold > 0.0 {
            self.vent_hold -= dt;
        } else {
            self.vent_duck += (1.0 - self.vent_duck) * (air::DUCK_RATE * dt).min(1.0);
        }
        let jet = if self.air_pulse.is_some() { 0.0 } else if self.air_release.is_some() { 0.35 } else { 1.0 };
        tg.vent = (venting * 0.55).min(0.30) * airl * self.vent_duck * jet;
        if self.bc_prev < 0.05 && bc >= 0.05 {
            self.clack(0.9);
        }
        if self.bc_prev > 0.04 && bc <= 0.04 && rate < 0.0 {
            self.clack(0.6);
        }
        self.bc_prev = bc;

        // Pad rub: friction power. Squeal: from the friction gradient.
        let rub = st.pad_force as f32 * st.mu_frac as f32 * (kmh / 6.0).min(1.0);
        self.pad_bp.bandpass(fs, safe_hz(300.0 + 820.0 * (kmh / 30.0).min(1.0)), 0.8);
        tg.pad = rub * 0.26;
        self.sq_env += (st.squeal_tend as f32 - self.sq_env) * (3.2 * dt).min(1.0);
        let amt = if self.sq_modes.is_empty() { self.sq_env * 0.085 } else { 0.0 };
        // Modal squeal (measured on the S7): fixed tones of the disc and pads. Each
        // comes and goes, and in the last moment before the stop the pitch jumps.
        // Only while the train brakes and moves: the recording has no squeal at a start.
        // Measured: the first tone starts about 4 s before the stop, the others in the
        // next 1.5 s, and all stop at the stop.
        let on = st.braking && kmh > 0.05 && kmh < SQ_KMH && bc > 0.08;
        tg.sq_modal = if on { SQ_LEVEL } else { 0.0 };
        if on && !self.sq_on {
            let first = (self.rng.uni() * self.sq_modes.len() as f32) as usize;
            for (i, m) in self.sq_modes.iter_mut().enumerate() {
                m.delay = if i == first { 0.0 } else { self.rng.range(0.3, 1.9) };
                m.hook = if self.rng.uni() < 0.35 { self.rng.range(0.04, 0.2) } else { 0.0 };
                m.gain = 0.0;
                m.bend = 1.0;
            }
        }
        self.sq_on = on;
        let last = kmh < 1.6 && kmh > 0.0;
        for m in &mut self.sq_modes {
            if self.rng.uni() < dt / 0.9 {
                m.want = self.rng.range(0.35, 1.0).powi(2);
            }
            m.delay -= dt;
            if m.delay <= 0.0 {
                m.hook *= (-dt / 0.22).exp();
                m.gain += (m.want - m.gain) * (5.0 * dt).min(1.0);
            }
            // In the last moment before the stop the tones jump in pitch.
            if last && self.rng.uni() < dt / 0.09 {
                m.bend = 1.0 + self.rng.range(-1.0, 1.0) * 0.035;
            }
        }
        let now = self.t as f32;
        let sq_base = 2180.0 + 240.0 * (1.0 - (kmh / 9.0).min(1.0));
        tg.sq_base = sq_base + 150.0 * (now * 1.7).sin();
        self.sq_f[0].bandpass(fs, safe_hz(sq_base), 5.0);
        self.sq_f[1].bandpass(fs, safe_hz(sq_base * 1.47 + 90.0 * (now * 2.3).sin()), 42.0);
        self.sq_f[2].bandpass(fs, safe_hz(sq_base * 2.30 + 130.0 * (now * 1.1).sin()), 55.0);
        self.sq_hp.highpass(fs, safe_hz(sq_base * 1.70), 0.7);
        tg.sq = [amt * 0.08, amt * 18.0, amt * 12.0];
        tg.sq_jit = 4200.0 * self.sq_env;
        tg.sq_am = 17.0 * self.sq_env;

        // ---- auxiliaries ----
        tg.blow = 0.035 + 0.05 * st.torque as f32;
        tg.vent_fan = 0.10;
        tg.hum = (0.008 + 0.020 * st.torque as f32) * if st.active { 1.0 } else { 0.35 };
        tg.aux_tone = 0.004;
        // Compressor: the motor spins up, the pump makes one stroke at a time.
        tg.comp_bus = 0.9 * airl;

        // ---- listener and space ----
        // Train front relative to the platform listener. A train at a station stop
        // mark (a multiple of the station distance) has its middle at the listener.
        let l = sc.station_m.max(200.0) as f64;
        self.x_front = ((st.distance + 30.0 + l / 2.0).rem_euclid(l) - l / 2.0) as f32;
        let (size, rt, damp) = match sc.listener {
            Listener::Saloon => (1.0, 0.55 + 0.35 * tun, 3400.0 - 900.0 * tun),
            Listener::Cab => (0.6, 0.40 + 0.25 * tun, 3800.0),
            Listener::Platform => (3.0, 0.9 + 1.7 * tun, 4200.0),
        };
        self.reverb.size = size;
        self.reverb.set(rt, damp);
        self.reverb.tail = 0.7 + 0.25 * tun;
        let _ = mix;
        self.tg = tg;
    }

    // ---- audio rate ---------------------------------------------------------

    /// Renders stereo frames (interleaved) with the targets of the last `control`.
    pub fn render(&mut self, out: &mut [f32], mix: &Mix) {
        let fs = self.fs;
        let inv_fs = self.inv_fs;
        let tg = self.tg;
        let Some(pin) = tg.pin else {
            out.fill(0.0);
            return;
        };
        let lis = self.listener;
        // Listener factors for: traction, wind, brake air.
        let lis_t = match lis {
            Listener::Saloon => [1.0, 0.25, 1.0],
            Listener::Cab => [0.38, 2.6, 1.3],
            Listener::Platform => [1.0, 0.0, 1.5],
        };
        let mixv = [mix.master, mix.inverter, mix.gear, mix.roll, mix.brake, mix.aux, mix.reverb];
        const SLOT_K: [f32; 7] = [-8.0, -6.0, -4.0, -2.0, 0.0, 2.0, 4.0];
        // Measured on an S7 departure: the centre is the strong one.
        const SLOT_W: [f32; 7] = [0.32, 0.45, 0.22, 0.22, 1.0, 0.45, 0.20];

        for frame in out.as_chunks_mut::<2>().0 {
            let m_master = self.s_mix[0].tick(mixv[0]);
            let m_inv = self.s_mix[1].tick(mixv[1]);
            let m_gear = self.s_mix[2].tick(mixv[2]);
            let m_roll = self.s_mix[3].tick(mixv[3]);
            let m_brake = self.s_mix[4].tick(mixv[4]);
            let m_aux = self.s_mix[5].tick(mixv[5]);
            let m_rev = self.s_mix[6].tick(mixv[6]);
            let l_tr = self.s_lis[0].tick(lis_t[0]);
            let l_wind = self.s_lis[1].tick(lis_t[1]);
            let l_air = self.s_lis[2].tick(lis_t[2]);
            let tun = self.s_tun.tick(self.tunnel);

            // ---- traction: two groups ----
            let g_inv = self.s_inv.tick(tg.inv_gain);
            let g_slot = self.s_slot.tick(tg.slot_gain);
            let g_rattle = self.s_rattle.tick(tg.rattle_gain);
            let d_pin = self.s_pin.tick(tg.pinion_depth);
            let d_axl = self.s_axl.tick(tg.axle_depth);
            let g_fan = self.s_fan.tick(tg.fan_gain);
            let mut mg = [0.0f32; 4];
            for i in 0..4 {
                mg[i] = self.s_mesh[i].tick(tg.mesh_gain[i]);
            }
            // Start chirp, shared by the groups.
            let mut chirp = 0.0;
            if let Some(c) = self.chirp
                && self.chirp_t >= 0.0
                && self.chirp_t < c[2]
            {
                let u = self.chirp_t / c[2];
                let hz = c[0] + (c[1] - c[0]) * u;
                let env = (u * 12.0).min(1.0) * ((1.0 - u) * 6.0).min(1.0);
                chirp = self.chirp_osc.sine(hz, inv_fs) * env * c[3] * 0.05;
                self.chirp_t += inv_fs;
            }
            let mut tr = [0.0f32; 2];
            let nrat = self.rng.white();
            for (gi, g) in self.groups.iter_mut().enumerate() {
                let mut p = pin;
                p.f1 *= g.ratio;
                if matches!(p.mode, PulseMode::Sync | PulseMode::OnePulse) {
                    p.fc *= g.ratio;
                }
                let mut y = if g_inv > 1e-6 { g.pwm.tick(&p, g.detune) * g_inv } else { 0.0 };
                for k in 0..4 {
                    y = g.eq[k].tick(y);
                }
                if g_slot > 1e-6 {
                    let mut s = 0.0;
                    for k in 0..7 {
                        let hz = tg.slot_hz * g.ratio + SLOT_K[k] * p.f1;
                        if hz > 40.0 {
                            s += g.slot[k].sine(hz, inv_fs) * SLOT_W[k];
                        }
                    }
                    y += s * g_slot;
                }
                y += chirp;
                y = g.hp.tick(g.top.tick(g.res2.tick(g.res1.tick(y))));
                // Gear: mesh harmonics through one amplitude modulation at both
                // shaft rates. That makes the sidebands and keeps them on the shafts.
                let mut mesh = 0.0;
                for i in 0..4 {
                    let hz = tg.f_mesh * g.ratio * (i + 1) as f32;
                    if hz < 0.45 * fs {
                        mesh += g.mesh[i].sine(hz, inv_fs) * mg[i];
                    }
                }
                mesh += g.rattle_bp.tick(nrat * 0.55) * g_rattle;
                let saw = 2.0 * g.pinion.advance(tg.revs * g.ratio, inv_fs) - 1.0;
                let tri = 1.0 - 4.0 * (g.axle.advance(tg.axle_revs * g.ratio, inv_fs) - 0.5).abs();
                mesh *= 1.0 + saw * d_pin + tri * d_axl;
                let mut gear = g.gear_lp.tick(g.gear_res.tick(mesh));
                // Motor fan.
                if g_fan > 1e-5 {
                    gear += (g.fan.sine(tg.fan_hz * g.ratio, inv_fs) * 0.25 + g.fan_bp.tick(nrat) * 0.6) * g_fan;
                }
                tr[gi] = (y * m_inv + gear * m_gear) * l_tr;
            }

            // ---- rolling ----
            let g_rin = self.s_roll_in.tick(tg.roll_in);
            let g_rout = self.s_roll_out.tick(tg.roll_out);
            let g_rum = self.s_rumble.tick(tg.rumble);
            let g_wind = self.s_wind.tick(tg.wind);
            let g_ring = self.s_ring.tick(tg.ring);
            let g_fl = self.s_flange.tick(tg.flange);
            let mut rin = [0.0f32; 2];
            let mut rout = [0.0f32; 2];
            let mut wind = [0.0f32; 2];
            let mut wsum = 0.0;
            // The two ears share most of the low rumble (measured L/R correlation 0.8).
            let w0 = self.rng.white();
            for c in 0..2 {
                let w = 0.89 * w0 + 0.45 * self.rng.white();
                wsum += w;
                // Brown noise (about -6 dB per octave), as measured inside an S Stock
                // car: third-octave levels fall 3 dB per octave up to 1 kHz.
                self.brown[c] = self.brown[c] * 0.9985 + w * 0.05;
                let b = self.roll_hp[c].hp(self.brown[c]);
                rin[c] = self.roll_lp2[c].lp(self.roll_lp1[c].lp(b) * 0.8 + b * 0.2) * 3.2;
                self.pink[c] = 0.86 * self.pink[c] + 0.14 * w;
                let pk = self.pink[c] * 2.2;
                rout[c] = self.out_bp[c].tick(pk);
                wind[c] = self.wind_hp[c].tick(pk) * g_wind * l_wind;
            }
            let rumble = self.rumble_lp.tick((self.pink[0] + self.pink[1]) * 1.1) * g_rum;
            // Wheel and rail ring: fixed modes that the rolling noise excites.
            let mut ring = 0.0;
            let rsrc = rout[0] + rout[1];
            for r in &mut self.ring {
                ring += r.tick(rsrc);
            }
            ring *= g_ring;
            // Flange squeal: narrow modes with a slow random flutter.
            let mut flange = 0.0;
            if g_fl > 1e-5 {
                let am = 1.0 + 2.5 * self.flange_am.lp(wsum);
                for (i, b) in self.flange_bp.iter_mut().enumerate() {
                    flange += b.tick(wsum) * [1.0, 0.6, 0.35][i];
                }
                flange *= g_fl * am.clamp(0.0, 2.0) * 2.4;
            }

            // ---- brake ----
            let wa = self.rng.white() * 0.55;
            let g_ch = self.s_charge.tick(tg.charge);
            let g_v = self.s_vent.tick(tg.vent);
            let mut brake = self.charge_top.tick(self.charge_hp.tick(wa)) * g_ch;
            brake += self.vent_top.tick(self.vent_peak.tick(self.vent_hp.tick(wa))) * g_v;
            brake += self.vent_lp.tick(wa) * g_v * air::VENT_BODY_REL * self.vent_body;
            brake *= l_air;
            brake += self.pad_bp.tick(self.pink[0] * 2.2) * self.s_pad.tick(tg.pad);
            // Squeal: stick-slip. One mode from a sawtooth with random FM, two
            // inharmonic modes from noise, random AM over all.
            let g0 = self.s_sq[0].tick(tg.sq[0]);
            let g1 = self.s_sq[1].tick(tg.sq[1]);
            let g2 = self.s_sq[2].tick(tg.sq[2]);
            let jit = self.s_sqjit.tick(tg.sq_jit);
            let amd = self.s_sqam.tick(tg.sq_am);
            let mut squeal = 0.0;
            if g1 > 1e-7 {
                let n1 = self.rng.white() * 0.55;
                let fm = self.sq_jit_lp.tick(n1) * jit;
                let saw = 2.0 * self.sq_osc.advance(safe_hz(tg.sq_base + fm), inv_fs) - 1.0;
                let n2 = self.rng.white() * 0.55;
                let am = 1.0 + self.sq_am_lp.tick(wa) * amd;
                squeal = (self.sq_f[0].tick(saw) * g0 + self.sq_f[1].tick(n2) * g1 + self.sq_f[2].tick(n2) * g2) * am;
                squeal = self.sq_hp.tick(squeal);
            }
            let g_m = self.s_sqm.tick(tg.sq_modal);
            if g_m > 1e-6 {
                let mut y = 0.0;
                for m in &mut self.sq_modes {
                    // Not a pure tone. Measured on the S7: the level moves 4 to 10 dB and
                    // the pitch 0.5 to 0.9 %, at rates up to some tens of hertz.
                    // A real tone is clean, but its level and pitch drift slowly.
                    let (wi, wq) = m.wander.tick(&mut self.rng, std::f32::consts::TAU * SQ_DRIFT_HZ * inv_fs);
                    let hz = m.hz * m.bend * (1.0 + m.hook + 0.004 * wq);
                    // Roughness: a part of the tone is narrow-band noise, so the level
                    // and the pitch also move fast. `sq_mod` sets how much.
                    let k = self.sq_mod;
                    let (fi, fq) = m.rough.tick(&mut self.rng, (std::f32::consts::TAU * hz * SQ_ROUGH_BW * inv_fs).min(0.5));
                    let ph = std::f32::consts::TAU * m.osc.advance(hz, inv_fs);
                    let (s, c) = ph.sin_cos();
                    let steady = (1.0 - 0.6 * k) * (0.8 + 0.4 * wi).max(0.0);
                    let tone = (steady + 0.8 * k * fi) * s + 0.8 * k * fq * c;
                    // The pads do not move as a sine: weak harmonics 2 and 3.
                    let harm = (0.10 * (2.0 * ph).sin() + 0.04 * (3.0 * ph).sin()) * steady;
                    y += (tone + harm) * m.gain * m.level;
                }
                squeal += y * g_m;
            }

            // ---- auxiliaries ----
            let wx = self.rng.white();
            let mut aux = self.blow_bp.tick(self.pink[1] * 2.2) * self.s_blow.tick(tg.blow);
            aux += self.door_tick(inv_fs);
            // Ventilation: a low rumble that does not stop at a station.
            self.vent_brown = self.vent_brown * 0.9985 + wx * 0.05;
            aux += self.vent_lp2.lp(self.vent_lp1.hp(self.vent_brown)) * self.s_ventfan.tick(tg.vent_fan) * 2.0;
            let g_hum = self.s_hum.tick(tg.hum);
            for (i, o) in self.hum.iter_mut().enumerate() {
                aux += o.sine(100.0 * (i + 1) as f32, inv_fs) * [0.5, 0.26, 0.1][i] * g_hum;
            }
            for (o, hz) in self.aux_osc.iter_mut().zip(self.aux_hz) {
                if hz > 20.0 {
                    aux += o.sine(hz, inv_fs) * tg.aux_tone;
                }
            }
            // Line converter and transformer, with a soft start and stop.
            self.line_g += (if self.line_on { 1.0 } else { 0.0 } - self.line_g) * (6.0 * inv_fs);
            if self.line_g > 1e-4 {
                let (g, hum) = (self.line_g, self.line_hum);
                for (hz, lv, o) in self.line.iter_mut() {
                    aux += o.sine(*hz, inv_fs) * *lv * g * 0.012;
                }
                for (i, o) in self.line_hum_osc.iter_mut().enumerate() {
                    aux += o.sine(100.0 * (i + 1) as f32, inv_fs) * [0.5, 0.2, 0.3][i] * g * hum * 0.03;
                }
            }
            aux += self.comp.tick() * self.s_compb.tick(tg.comp_bus) * COMP_LEVEL;

            // ---- one-shot voices ----
            let mut joint = [0.0f32; 3];
            for h in self.hiss.iter_mut().filter(|h| h.live) {
                if h.delay > 0.0 {
                    h.delay -= inv_fs;
                    continue;
                }
                let t = h.t;
                h.t += inv_fs;
                if t >= h.dur + 0.02 {
                    h.live = false;
                    continue;
                }
                // Sweep the corner 750 times a second.
                if ((t * fs) as u32).is_multiple_of(64) {
                    let f = h.f0 * (h.f1 / h.f0).powf((t / h.dur).min(1.0));
                    h.hp.highpass(fs, f, h.q);
                }
                let hold_end = h.attack + h.hold * (h.dur - h.attack);
                let env = if t < h.attack {
                    1e-4 * (h.level / 1e-4).powf(t / h.attack)
                } else if t < hold_end {
                    h.level
                } else {
                    h.level * (1e-4 / h.level).powf(((t - hold_end) / (h.dur - hold_end).max(1e-3)).min(1.0))
                };
                let w = self.rng.white() * 0.55;
                let mut y = h.top.tick(h.hp.tick(w)) * env;
                if h.body > 0.0 {
                    y += h.blp.tick(w) * env * (h.body / h.level.max(1e-6));
                }
                match h.bus {
                    Bus::Brake => brake += y * l_air,
                    Bus::Aux => aux += y,
                    Bus::Joint(b) => joint[b as usize % 3] += y,
                }
            }
            for c in self.stop_chirp.iter_mut().filter(|c| c.live) {
                if c.delay > 0.0 {
                    c.delay -= inv_fs;
                    continue;
                }
                let u = c.t / c.dur;
                c.t += inv_fs;
                if u >= 1.0 {
                    c.live = false;
                    continue;
                }
                let (wi, wq) = c.wander.tick(&mut self.rng, 0.0008);
                c.ph += c.f0 * (1.0 + c.glide * u * u * u + 0.004 * wq) * inv_fs;
                c.ph -= c.ph.floor();
                let a = std::f32::consts::TAU * c.ph;
                let env = (c.t / 0.004).min(1.0) * ((c.dur - c.t) / 0.025).clamp(0.0, 1.0);
                brake += (a.sin() + c.h2 * (2.0 * a).sin() + c.h3 * (3.0 * a).sin()) * env * c.level * (0.8 + 0.42 * wi).max(0.0);
            }
            for c in self.click.iter_mut().filter(|c| c.live) {
                if c.delay > 0.0 {
                    c.delay -= inv_fs;
                    continue;
                }
                let u = c.t / 0.09;
                c.t += inv_fs * c.rate;
                if u >= 1.0 {
                    c.live = false;
                    continue;
                }
                let y = c.bp.tick(self.rng.white() * (-u * 26.0).exp() * (1.0 - u)) * c.gain;
                match c.bus {
                    Bus::Brake => brake += y,
                    Bus::Aux => aux += y,
                    Bus::Joint(b) => joint[b as usize % 3] += y,
                }
            }
            for t in self.thump.iter_mut().filter(|t| t.live) {
                if t.delay > 0.0 {
                    t.delay -= inv_fs;
                    continue;
                }
                let x = t.t;
                t.t += inv_fs;
                if x >= t.dur {
                    t.live = false;
                    continue;
                }
                let hz = t.f0 * (t.f1 / t.f0).powf((x / t.sweep).min(1.0));
                t.ph += hz * inv_fs;
                t.ph -= t.ph.floor();
                let w = if t.tri { 1.0 - 4.0 * (t.ph - 0.5).abs() } else { (t.ph * TAU).sin() };
                let env = if x < t.attack { x / t.attack } else { (1e-3f32).powf((x - t.attack) / (t.dur - t.attack)) };
                let y = w * env * t.gain;
                match t.bus {
                    Bus::Brake => brake += y,
                    Bus::Aux => aux += y,
                    Bus::Joint(b) => joint[b as usize % 3] += y,
                }
            }

            brake = (brake + squeal) * m_brake;
            aux *= m_aux;
            for j in &mut joint {
                *j *= m_roll;
            }

            // ---- listener ----
            let (mut l, mut r);
            if lis == Listener::Platform {
                // Four points along the train, each with distance, delay and direction.
                l = 0.0;
                r = 0.0;
                let n = self.emit.len();
                for (i, e) in self.emit.iter_mut().enumerate() {
                    let src = tr[i % 2] * 0.9
                        + (rout[i % 2] * g_rout * 1.6 + ring + flange) * m_roll
                        + joint[i.min(2)] * 1.4
                        + if i % 2 == 0 { brake * 0.8 } else { 0.0 }
                        + if i == 1 { aux * 0.6 } else { 0.0 };
                    e.delay.push(src);
                    let dx = self.x_front - e.off;
                    let dist = (dx * dx + 16.0).sqrt();
                    let d = e.d.tick(dist / 343.0 * fs);
                    let g = e.g.tick(4.0 / dist / (1.0 + dist / 250.0));
                    let (pl, pr) = pan(e.pan.tick(dx / dist * 0.9));
                    e.air.set(fs, 16000.0 / (1.0 + dist / 60.0));
                    let y = e.air.lp(e.delay.read(d)) * g * (4.0 / n as f32).sqrt() * 1.3;
                    l += y * pl;
                    r += y * pr;
                }
            } else {
                let (a0, a1) = (pan(-0.35), pan(0.35));
                l = tr[0] * a0.0 + tr[1] * a1.0;
                r = tr[0] * a0.1 + tr[1] * a1.1;
                // Structure-borne rolling noise, plus the airborne part (more in a
                // tunnel, where the walls send it back).
                // The inside level of all rolling noise is 13 dB lower than at first: it
                // hid all other sound at speed. The tunnel adds only a little.
                const IN: f32 = 0.22;
                let out_k = (0.22 + 0.25 * tun) * g_rout;
                let in_k = g_rin * (1.0 + 0.15 * tun);
                l += ((rin[0] * in_k + rout[0] * out_k + rumble + (ring + flange) * 0.5) + wind[0]) * m_roll * IN;
                r += ((rin[1] * in_k + rout[1] * out_k + rumble + (ring + flange) * 0.5) + wind[1]) * m_roll * IN;
                for (j, (p, g)) in joint.iter().zip([(-0.5, 1.0), (0.5, 0.8), (0.8, 0.45)]) {
                    let (pl, pr) = pan(p);
                    l += j * pl * g;
                    r += j * pr * g;
                }
                let (bl, br) = pan(0.1);
                l += brake * bl;
                r += brake * br;
                let (xl, xr) = pan(-0.2);
                l += aux * xl;
                r += aux * xr;
            }

            // ---- space, dynamics ----
            let (wl, wr) = self.reverb.tick((l + r) * 0.5 * m_rev);
            l = (l + wl) * m_master;
            r = (r + wr) * m_master;
            let (l, r) = self.dynamics.tick(l, r);
            frame[0] = l;
            frame[1] = r;
        }
    }
}
