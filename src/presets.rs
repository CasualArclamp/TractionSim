//! Train definitions: gearing, inverter pulse-mode plan and mechanical data.
//!
//! The list is in `assets/presets.json` (converted from the web simulator's
//! `presets.js`). A `presets.json` file next to the exe replaces the built-in list.
//!
//! Key quantities: `f1` is the inverter output (stator) frequency, `fc` is the PWM
//! carrier frequency and `N` is the pulse number in a synchronous mode (`fc = N * f1`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub operator: String,
    pub device: String,
    pub blurb: String,
    pub train: Train,
    pub drive: Drive,
    pub mech: Mech,
    /// A second supply: 25 kV AC from the overhead line. `drive` is then the plan on
    /// the DC third rail. None = a train with one supply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ac: Option<Ac>,
}

/// The train on the AC overhead line: its own pulse plan, and the sounds of the
/// transformer and the line converter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ac {
    pub drive: Drive,
    /// Tones of the line converter, each `[Hz, level]`. They do not change with speed.
    #[serde(default)]
    pub line: Vec<[f64; 2]>,
    /// Level of the transformer hum (100 Hz and its harmonics).
    #[serde(default)]
    pub hum: f64,
}

impl Preset {
    /// The train as it is on one supply: on AC, `drive` is the AC plan.
    pub fn on_supply(&self, ac: bool) -> Preset {
        let mut p = self.clone();
        if let (true, Some(a)) = (ac, &self.ac) {
            p.drive = a.drive.clone();
        }
        p
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Train {
    /// Wheel diameter, m.
    pub wheel: f64,
    pub gear: f64,
    /// Pole pairs.
    pub poles: f64,
    /// km/h.
    pub vmax: f64,
    /// m/s^2 at full power.
    pub accel: f64,
    /// m/s^2 at a full service application.
    pub brake: f64,
    #[serde(default = "one")]
    pub ramp: f64,
    #[serde(default = "d4")]
    pub blend_lo: f64,
    #[serde(default = "d11")]
    pub blend_hi: f64,
    #[serde(default = "d07")]
    pub mu_comp: f64,
    /// Speed where the constant-power region starts, km/h. Default: 34 % of `vmax`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_kmh: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrakeHold {
    pub fc: f64,
    #[serde(rename = "belowF1")]
    pub below_f1: f64,
    pub cut_kmh: f64,
    #[serde(default)]
    pub both: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rand {
    pub up_to: f64,
    pub fc: [f64; 2],
    pub depth: f64,
    #[serde(default = "one")]
    pub level: f64,
    /// Swept carrier: the carrier goes from `fc * (1 - depth)` to `fc * (1 + depth)` as
    /// a sawtooth, this many times each second. 0 = a random carrier.
    #[serde(default)]
    pub sweep: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chopper {
    pub fc_low: f64,
    pub fc_high: f64,
    pub bypass_kmh: f64,
    pub ripple: f64,
    /// Chopper frequency in braking, Hz. Default: the same as in power.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fc_brake: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seg {
    pub up_to: f64,
    pub fc: [f64; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    #[serde(rename = "N")]
    pub n: u32,
    pub up_to: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Res {
    pub f: f64,
    pub q: f64,
    pub g: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    /// Slip frequency at full torque, Hz.
    pub slip: f64,
    /// Output frequency where the modulation index is 1, Hz. Necessary when the plan has
    /// no one-pulse mode. Default: the start of one-pulse mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_f1: Option<f64>,
    pub level: f64,
    pub brake_hold: BrakeHold,
    pub rand: Rand,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chopper: Option<Chopper>,
    #[serde(rename = "async")]
    pub asynch: Vec<Seg>,
    pub sync: Vec<Step>,
    /// Trim of carrier groups 1 to 4, dB, on top of the balance that the waveform
    /// model gives. Set from a measurement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups_trim: Option<[f64; 4]>,
    /// Start chirp: from Hz, to Hz, seconds, level. Heard on the S7 at each start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chirp: Option<[f64; 4]>,
    /// Motor and body resonance.
    pub res: Res,
    pub bright: f64,
    /// Rotor slot count. Slot noise is at `slots * rotor rev/s +/- 2k * f1`.
    #[serde(default = "d44")]
    pub slots: f64,
    #[serde(default = "d05")]
    pub slot_level: f64,
}

/// Door chimes of a train, from recordings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Doors {
    /// Chime before the doors close: tone Hz, beep period ms, beep length ms, seconds.
    #[serde(default)]
    pub close: [f64; 4],
    /// Notes before the close beeps: a list of `[Hz, 0, seconds]`. 0 Hz is a pause.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intro: Vec<[f64; 3]>,
    /// Chime when the doors open: a list of notes, each `[Hz, second Hz or 0, seconds]`.
    #[serde(default)]
    pub open: Vec<[f64; 3]>,
    /// Levels of harmonics 1 to 8 of the open notes and of the intro notes. Empty = two sine tones for each note.
    /// With harmonics, a note with 0 Hz is a pause.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harm: Vec<f64>,
    /// Air-operated doors: a hiss when the doors start to move.
    #[serde(default)]
    pub air: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mech {
    pub teeth: f64,
    pub gear_level: f64,
    pub roll_level: f64,
    /// Rail length between joints, m.
    pub joint_len: f64,
    pub rumble: f64,
    #[serde(default = "one")]
    pub air_level: f64,
    #[serde(default = "d1500")]
    pub gear_res: f64,
    #[serde(default = "d045")]
    pub gear_mod: f64,
    /// Strokes each second of a slow piston compressor (3.7 on a Class 315).
    /// 0 = a fast machine with a 20 Hz shaft.
    #[serde(default)]
    pub comp_stroke: f64,
    /// Fixed tones of the auxiliary converter, Hz.
    #[serde(default)]
    pub aux_tones: Vec<f64>,
    /// Brake squeal modes of the disc and pads, each `[Hz, level]`. They do not
    /// change with speed. Empty = the generic squeal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub squeal: Vec<[f64; 2]>,
    /// Air release in short pulses, as on Tube stock: `[pressure step, level]`. The valve lets
    /// the cylinder pressure fall in steps, and each step is one short burst of air.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_pulse: Option<[f64; 2]>,
    /// Door chimes. None = doors with no chime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doors: Option<Doors>,
    /// Roughness of the squeal tones, 0 (clean tones) to 1 (narrow-band noise).
    #[serde(default = "d05")]
    pub squeal_mod: f64,
    /// Brake release, from a measurement: `[highpass Hz, top Hz, level of the first
    /// burst]`. None = the generic release with its stutter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_release: Option<[f64; 3]>,
    /// Blades of the motor fan. 0 = a motor with no fan of its own.
    #[serde(default = "d9")]
    pub fan_blades: f64,
}

fn one() -> f64 {
    1.0
}
fn d4() -> f64 {
    4.0
}
fn d11() -> f64 {
    11.0
}
fn d07() -> f64 {
    0.7
}
fn d44() -> f64 {
    44.0
}
fn d05() -> f64 {
    0.5
}
fn d1500() -> f64 {
    1500.0
}
fn d045() -> f64 {
    0.45
}
fn d9() -> f64 {
    9.0
}

const BUILT_IN: &str = include_str!("../assets/presets.json");

/// The preset list: `presets.json` next to the exe when there is a good one, else the
/// built-in list. The second value says where the list came from, or why the file was
/// refused.
pub fn load() -> (Vec<Preset>, String) {
    let built_in = || serde_json::from_str::<Vec<Preset>>(BUILT_IN).expect("built-in presets");
    let file = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("presets.json")));
    if let Some(path) = file
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        return match serde_json::from_str::<Vec<Preset>>(&text) {
            Ok(list) if !list.is_empty() => (list, format!("presets from {}", path.display())),
            Ok(_) => (built_in(), "presets.json is empty: built-in presets".into()),
            Err(e) => (built_in(), format!("presets.json refused ({e}): built-in presets")),
        };
    }
    (built_in(), "built-in presets".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn built_in_list_parses() {
        let list: Vec<super::Preset> = serde_json::from_str(super::BUILT_IN).unwrap();
        assert_eq!(list.len(), 17);
        assert!(list.iter().any(|p| p.drive.chopper.is_some()));
    }
}
