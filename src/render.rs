//! Offline render to a WAV file, for tests and for comparison with recordings.
//!
//!   tractionsim --render out.wav --preset lus7 --secs 60 --auto
//!   tractionsim --render out.wav --preset qrimu --script "1:P4,25:N,30:B3" --only inverter

use crate::engine::{Listener, Mix, Scene};
use crate::presets::Preset;
use crate::sim::{Cmd, CompMode, Core};
use crate::traction::NOTCHES;

pub struct Job {
    pub out: String,
    pub preset: String,
    pub secs: f32,
    pub auto: bool,
    pub script: Vec<(f32, usize)>,
    pub listener: Listener,
    pub scene: Scene,
    pub welded: bool,
    pub curves: f32,
    pub only: Option<String>,
    pub dry: bool,
    pub comp: CompMode,
    pub trace: bool,
    /// Start on the AC supply (a train with two supplies).
    pub ac: bool,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            out: String::new(),
            preset: "lus7".into(),
            secs: 60.0,
            auto: false,
            script: Vec::new(),
            listener: Listener::Saloon,
            scene: Scene::Open,
            welded: false,
            curves: 0.0,
            only: None,
            dry: false,
            comp: CompMode::Off,
            trace: false,
            ac: false,
        }
    }
}

pub fn parse_script(s: &str) -> Result<Vec<(f32, usize)>, String> {
    s.split(',')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let (t, n) = p.split_once(':').ok_or(format!("script step '{p}' is not time:notch"))?;
            let t: f32 = t.trim().parse().map_err(|_| format!("bad time in '{p}'"))?;
            let n = match n.trim().to_ascii_uppercase().as_str() {
                "DO" => 100,
                "DC" => 101,
                "SAC" => 102,
                "SDC" => 103,
                _ => NOTCHES
                    .iter()
                    .position(|x| x.eq_ignore_ascii_case(n.trim()))
                    .ok_or(format!("unknown step in '{p}' (EB B4 B3 B2 B1 N P1 P2 P3 P4, DO, DC, SAC, SDC)"))?,
            };
            Ok((t, n))
        })
        .collect()
}

pub fn run(job: &Job, presets: &[Preset]) -> Result<String, String> {
    let preset = presets
        .iter()
        .find(|p| p.id == job.preset)
        .ok_or_else(|| format!("no preset '{}': {}", job.preset, presets.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(" ")))?
        .clone();
    let fs = 48_000.0;
    let mut core = Core::new(fs, preset);
    core.controls.scenery.listener = job.listener;
    core.controls.scenery.scene = job.scene;
    core.controls.scenery.jointed = !job.welded;
    core.controls.scenery.curves = job.curves;
    core.controls.comp = job.comp;
    core.set_supply(job.ac, true);
    if job.dry {
        core.controls.mix.reverb = 0.0;
    }
    if let Some(only) = &job.only {
        let m = &mut core.controls.mix;
        let keep = |name: &str, v: &mut f32| {
            if name != only {
                *v = 0.0;
            }
        };
        keep("inverter", &mut m.inverter);
        keep("gear", &mut m.gear);
        keep("roll", &mut m.roll);
        keep("brake", &mut m.brake);
        keep("aux", &mut m.aux);
    }
    let _: &Mix = &core.controls.mix;
    if job.auto {
        core.command(Cmd::Auto(true));
    }
    let spec = hound::WavSpec { channels: 2, sample_rate: fs as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut wav = hound::WavWriter::create(&job.out, spec).map_err(|e| e.to_string())?;
    let mut script = job.script.clone();
    script.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next = 0;
    let frames = (job.secs * fs) as usize;
    let mut buf = [0.0f32; 480 * 2];
    let (mut peak, mut done, mut last_trace) = (0.0f32, 0usize, -1.0f32);
    while done < frames {
        let t = done as f32 / fs;
        while next < script.len() && script[next].0 <= t {
            core.command(match script[next].1 {
                100 => Cmd::Doors(true),
                101 => Cmd::Doors(false),
                102 => Cmd::Supply(true),
                103 => Cmd::Supply(false),
                n => Cmd::Notch(n),
            });
            next += 1;
        }
        if job.trace && t - last_trace >= 1.0 {
            last_trace = t;
            let s = &core.st;
            eprintln!(
                "{t:6.1}s {:>2} {:6.1} km/h f1 {:6.1} fc {:7.1} {:?}/{} m {:.2} bc {:.2} tq {:.2}",
                NOTCHES[s.notch], s.kmh, s.f1, s.fc, s.mode, s.n, s.mod_index, s.bc, s.torque
            );
        }
        core.process(&mut buf);
        for s in buf {
            peak = peak.max(s.abs());
            wav.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).map_err(|e| e.to_string())?;
        }
        done += buf.len() / 2;
    }
    wav.finalize().map_err(|e| e.to_string())?;
    Ok(format!("wrote {} ({:.1} s, peak {:.2}, end speed {:.1} km/h)", job.out, job.secs, peak, core.st.kmh))
}
