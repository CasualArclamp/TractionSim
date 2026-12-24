//! The window. Three columns: master controller, instruments, mixer and drive editor.
//! Colours and layout rules are those of DecSAT.

use crate::audio::{Output, Shared};
use crate::engine::{Listener, Scene};
use crate::presets::{Preset, Seg, Step};
use crate::sim::{AutoPhase, Cmd, CompMode, Controls, Snapshot};
use crate::spectro::{self, Analyser};
use crate::traction::{self, Mode, NOTCH_N, NOTCHES, State, SweepPoint};
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Frame, Key, Layout, Margin, Rect, RichText, Sense, Stroke,
    TextStyle, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::sync_channel;
use std::time::Instant;

const BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
const BAR: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
const SCOPE_BG: Color32 = Color32::from_rgb(0x10, 0x14, 0x18);
const LINE: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
const BORDER: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
const TEXT: Color32 = Color32::from_rgb(0xd6, 0xd6, 0xd6);
const MUTED: Color32 = Color32::from_rgb(0x9a, 0x9a, 0x9a);
const AMBER: Color32 = Color32::from_rgb(0xff, 0xb0, 0x28);
const SALMON: Color32 = Color32::from_rgb(0xff, 0x8a, 0x80);
const SELECT: Color32 = Color32::from_rgb(0x3b, 0x5f, 0x8a);
const TRACE: Color32 = Color32::from_rgb(0x6f, 0xb6, 0xff);
const OK: Color32 = Color32::from_rgb(0x6e, 0xdc, 0x82);
const OK_BG: Color32 = Color32::from_rgb(0x2f, 0x4a, 0x33);
const FAULT: Color32 = Color32::from_rgb(0xff, 0x52, 0x52);
const TRACK: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);

const NOTCH_DESC: [&str; 10] = [
    "Emergency, friction only",
    "Full service brake",
    "Brake step 3",
    "Brake step 2",
    "Brake step 1",
    "Coast, inverter off",
    "Power step 1",
    "Power step 2",
    "Power step 3",
    "Full power",
];
const PULSE_OPTIONS: [u32; 11] = [1, 3, 5, 7, 9, 11, 13, 15, 17, 21, 27];

/// One colour for each pulse mode, as in the web simulator.
fn mode_colour(m: Mode) -> Color32 {
    match m {
        Mode::Async => Color32::from_rgb(0x39, 0xd2, 0xe0),
        Mode::Sync => Color32::from_rgb(0xff, 0xb4, 0x3d),
        Mode::OnePulse => Color32::from_rgb(0xff, 0x5f, 0x56),
        Mode::Chopper => Color32::from_rgb(0x5c, 0xe0, 0x8a),
        Mode::Hold => Color32::from_rgb(0xff, 0x8f, 0xc7),
        Mode::Off => Color32::from_rgb(0x4a, 0x57, 0x68),
        Mode::Rand => Color32::from_rgb(0x8f, 0xe3, 0x6b),
    }
}

#[derive(Default)]
pub struct Options {
    pub preset: Option<String>,
    pub mute: bool,
    pub auto: bool,
    /// Start on the AC supply (a train with two supplies).
    pub ac: bool,
    pub shot: Option<PathBuf>,
    pub after: f32,
    /// The phone layout: large controls, one screen, a menu for the settings.
    pub touch: bool,
    /// Where recordings go. `None`: a folder next to the program.
    pub data_dir: Option<PathBuf>,
    #[cfg(target_os = "android")]
    pub android_app: Option<AndroidApp>,
}

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

struct Shot {
    path: PathBuf,
    after: f32,
    requested: Option<Instant>,
}

struct Recorder {
    path: PathBuf,
    started: Instant,
    writer: std::thread::JoinHandle<Result<(), String>>,
}

struct App {
    shared: Arc<Shared>,
    _output: Option<Output>,
    presets: Vec<Preset>,
    sel: usize,
    /// The selected train with the edits of the drive editor.
    edit: Preset,
    controls: Controls,
    snap: Snapshot,
    sweep: [Vec<SweepPoint>; 2],
    analyser: Analyser,
    palette: Vec<Color32>,
    max_hz: f32,
    wf_rows: VecDeque<Vec<Color32>>,
    wf_cols: usize,
    wf_serial: u64,
    wf_tex: Option<TextureHandle>,
    cols: Vec<f32>,
    rec: Option<Recorder>,
    status: String,
    status_bad: bool,
    shot: Option<Shot>,
    started: Instant,
    /// Pulse oscilloscope: angle of the fundamental at the left edge, and the dither seed.
    osc_theta: f64,
    osc_seed: u32,
    osc_frame: u32,
    touch: bool,
    data_dir: Option<PathBuf>,
    /// Phone layout: the settings sheet is open.
    sheet: bool,
    /// The carrier chart shows the AC plan.
    chart_ac: bool,
}

pub fn run(list: Vec<Preset>, source: String, #[allow(unused_mut)] mut o: Options) -> eframe::Result {
    let mut viewport = if o.touch {
        // A phone screen, for a check of the phone layout on a desktop.
        egui::ViewportBuilder::default().with_inner_size([900.0, 405.0]).with_title("TractionSim")
    } else {
        egui::ViewportBuilder::default().with_inner_size([1500.0, 900.0]).with_min_inner_size([1180.0, 640.0]).with_title("TractionSim")
    };
    if let Ok(icon) = image::load_from_memory(include_bytes!("../assets/icon.png")) {
        let icon = icon.to_rgba8();
        viewport = viewport.with_icon(egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() });
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "android")]
    {
        options.android_app = o.android_app.take();
    }
    eframe::run_native(
        "TractionSim",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            style(&cc.egui_ctx, o.touch);
            let sel = o
                .preset
                .as_ref()
                .and_then(|n| {
                    let n = n.to_lowercase();
                    list.iter().position(|p| p.id == n || p.name.to_lowercase().contains(&n))
                })
                .or_else(|| list.iter().position(|p| p.id == "lus7"))
                .unwrap_or(0);
            let shared = Shared::new();
            shared.follow_window.store(cfg!(target_os = "android"), Ordering::Relaxed);
            shared.mute.store(o.mute, Ordering::Relaxed);
            let (output, status, status_bad) = match Output::start(shared.clone(), list[sel].clone()) {
                Ok(out) => (Some(out), format!("Presets: {source}"), false),
                Err(e) => (None, format!("No sound: {e}"), true),
            };
            if o.ac {
                shared.send(Cmd::Supply(true));
            }
            if o.auto {
                shared.send(Cmd::Auto(true));
            }
            let rate = shared.rate.load(Ordering::Relaxed) as f32;
            let edit = list[sel].clone();
            Ok(Box::new(App {
                shared,
                _output: output,
                sweep: sweeps(&edit),
                edit,
                presets: list,
                sel,
                controls: Controls::default(),
                snap: Snapshot { st: State::new(), auto: AutoPhase::Idle, comp_running: false, tunnel: 0.0, to_stop: 0.0, doors_open: false, door_busy: false, supply_ac: None, supply_busy: false },
                analyser: Analyser::new(rate),
                palette: spectro::palette(),
                max_hz: 5000.0,
                wf_rows: VecDeque::new(),
                wf_cols: 0,
                wf_serial: 0,
                wf_tex: None,
                cols: Vec::new(),
                rec: None,
                status,
                status_bad,
                shot: o.shot.map(|path| Shot { path, after: o.after, requested: None }),
                started: Instant::now(),
                osc_theta: 0.0,
                osc_seed: 1,
                osc_frame: 0,
                touch: o.touch,
                data_dir: o.data_dir.clone(),
                sheet: false,
                chart_ac: false,
            }))
        }),
    )
}

fn sweeps(p: &Preset) -> [Vec<SweepPoint>; 2] {
    [traction::sweep_carrier(p, 400, false), traction::sweep_carrier(p, 400, true)]
}

/// The DecSAT theme: one dark grey, monospace text, almost square corners.
fn style(ctx: &egui::Context, touch: bool) {
    ctx.all_styles_mut(|s| {
        let k = if touch { 1.1 } else { 1.0 };
        for (ts, size) in [(TextStyle::Body, 12.0), (TextStyle::Button, 12.0), (TextStyle::Small, 10.5), (TextStyle::Monospace, 12.0), (TextStyle::Heading, 14.0)] {
            s.text_styles.insert(ts, FontId::new(size * k, FontFamily::Monospace));
        }
        s.spacing.item_spacing = vec2(6.0, 4.0);
        s.spacing.slider_width = 150.0;
        if touch {
            // Controls a finger can hit.
            s.spacing.interact_size = vec2(44.0, 30.0);
            s.spacing.button_padding = vec2(8.0, 7.0);
            s.spacing.item_spacing = vec2(8.0, 7.0);
            s.spacing.scroll.bar_width = 12.0;
        }
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = BG;
        v.extreme_bg_color = SCOPE_BG;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = SELECT;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let r = CornerRadius::same(2);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = r;
            w.bg_stroke = Stroke::new(1.0, BORDER);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.inactive.bg_fill = BAR;
        v.widgets.inactive.weak_bg_fill = BAR;
        v.widgets.hovered.weak_bg_fill = Color32::from_gray(0x36);
        v.widgets.hovered.bg_fill = Color32::from_gray(0x36);
        v.widgets.active.weak_bg_fill = SELECT;
        v.widgets.active.bg_fill = SELECT;
        v.window_corner_radius = r;
        v.menu_corner_radius = r;
    });
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).color(AMBER).strong());
}

fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}

fn chip(ui: &mut Ui, text: &str, on: bool) -> bool {
    let t = if on { RichText::new(text).color(Color32::WHITE) } else { RichText::new(text) };
    ui.add(egui::Button::new(t).selected(on)).clicked()
}

/// A labelled number in a two-column grid. True when the value changed.
fn num(ui: &mut Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, speed: f64) -> bool {
    ui.label(RichText::new(label).color(MUTED));
    let r = ui.add(egui::DragValue::new(v).range(range).speed(speed).max_decimals(3));
    ui.end_row();
    r.changed()
}

fn level_bar(ui: &mut Ui, frac: f32, colour: Color32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    let p = ui.painter();
    let bar = Rect::from_min_max(pos2(rect.left(), rect.center().y - 4.0), pos2(rect.right() - 70.0, rect.center().y + 4.0));
    p.rect_filled(bar, 2.0, TRACK);
    let mut fill = bar;
    fill.set_width(bar.width() * frac.clamp(0.0, 1.0));
    p.rect_filled(fill, 2.0, colour);
    p.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, text, FontId::monospace(11.0), MUTED);
}

impl App {
    fn select(&mut self, i: usize) {
        if i >= self.presets.len() {
            return;
        }
        self.sel = i;
        self.edit = self.presets[i].clone();
        self.chart_ac = false;
        self.sweep = sweeps(&self.edit);
        self.shared.send(Cmd::Select(Box::new(self.edit.clone())));
    }

    fn edited(&mut self) {
        self.sweep = sweeps(&self.edit.on_supply(self.chart_ac));
        self.shared.send(Cmd::Edit(Box::new(self.edit.clone())));
    }

    fn set_supply(&mut self, ac: bool) {
        if self.snap.st.kmh > 0.3 || self.snap.st.notch > NOTCH_N {
            self.say("Stop the train before a change of supply".into(), true);
        } else {
            self.shared.send(Cmd::Supply(ac));
        }
    }

    /// The supply section. It shows only on a train with two supplies.
    fn supply(&mut self, ui: &mut Ui) {
        let Some(ac) = self.snap.supply_ac else { return };
        rule(ui);
        heading(ui, "SUPPLY");
        ui.horizontal_wrapped(|ui| {
            if chip(ui, "DC 750 V third rail", !ac) && ac {
                self.set_supply(false);
            }
            if chip(ui, "AC 25 kV overhead", ac) && !ac {
                self.set_supply(true);
            }
        });
        let (text, colour) = match (self.snap.supply_busy, ac) {
            (true, true) => ("Pantograph up · breaker closes", AMBER),
            (true, false) => ("Breaker open · pantograph down", AMBER),
            (false, true) => ("Pantograph up · breaker closed · line converter on", MUTED),
            (false, false) => ("Pantograph down · shoes on the third rail", MUTED),
        };
        ui.label(RichText::new(text).color(colour));
    }

    fn say(&mut self, s: String, bad: bool) {
        self.status = s;
        self.status_bad = bad;
    }

    fn toggle_recording(&mut self) {
        if let Some(r) = self.rec.take() {
            *self.shared.rec.lock().unwrap() = None;
            let secs = r.started.elapsed().as_secs_f32();
            match r.writer.join() {
                Ok(Ok(())) => self.say(format!("Recorded {secs:.1} s to {}", r.path.display()), false),
                Ok(Err(e)) => self.say(format!("Recording failed: {e}"), true),
                Err(_) => self.say("Recording failed".into(), true),
            }
            return;
        }
        let dir = match &self.data_dir {
            Some(d) => d.join("recordings"),
            None => std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("recordings"))).unwrap_or_else(|| "recordings".into()),
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return self.say(format!("Cannot make {}: {e}", dir.display()), true);
        }
        let path = (1..10_000).map(|n| dir.join(format!("{}-{n:03}.wav", self.edit.id))).find(|p| !p.exists()).unwrap_or_else(|| dir.join("take.wav"));
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: self.shared.rate.load(Ordering::Relaxed),
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let (tx, rx) = sync_channel::<Vec<f32>>(512);
        let file = path.clone();
        let writer = std::thread::spawn(move || {
            let mut w = hound::WavWriter::create(&file, spec).map_err(|e| e.to_string())?;
            for block in rx {
                for s in block {
                    w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).map_err(|e| e.to_string())?;
                }
            }
            w.finalize().map_err(|e| e.to_string())
        });
        *self.shared.rec.lock().unwrap() = Some(tx);
        self.say(format!("Recording to {}", path.display()), false);
        self.rec = Some(Recorder { path, started: Instant::now(), writer });
    }

    fn keys(&mut self, ui: &Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let pressed = |k: Key| ui.input(|i| i.key_pressed(k));
        if pressed(Key::ArrowUp) {
            self.shared.send(Cmd::NotchStep(1));
        }
        if pressed(Key::ArrowDown) {
            self.shared.send(Cmd::NotchStep(-1));
        }
        if pressed(Key::Space) {
            self.shared.send(Cmd::Notch(NOTCH_N));
        }
        if pressed(Key::B) {
            self.shared.send(Cmd::Notch(0));
        }
        if pressed(Key::D) {
            self.shared.send(Cmd::Doors(!self.snap.doors_open));
        }
        if pressed(Key::R) {
            self.shared.send(Cmd::Auto(self.snap.auto == AutoPhase::Idle));
        }
        if pressed(Key::V)
            && let Some(ac) = self.snap.supply_ac
        {
            self.set_supply(!ac);
        }
        if pressed(Key::G) {
            self.controls.regen_off = !self.controls.regen_off;
        }
        const DIGITS: [Key; 10] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0];
        for (i, k) in DIGITS.into_iter().enumerate() {
            if pressed(k) {
                self.select(i);
            }
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("TractionSim").color(SALMON).strong().size(14.0));
            ui.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).color(MUTED));
            ui.add_space(12.0);
            ui.label(RichText::new(&self.status).color(if self.status_bad { FAULT } else { MUTED }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let on = self.controls.power;
                if chip(ui, if on { "POWER ON" } else { "POWER OFF" }, on) {
                    self.controls.power = !on;
                }
                let st = &self.snap.st;
                let (colour, tint) = if st.active { (OK, OK_BG) } else { (MUTED, BAR) };
                let label = traction::Carrier { fc: st.fc, mode: st.mode, n: st.n, depth: st.depth, sweep: st.sweep }.label(self.edit.drive.brake_hold.both);
                let text = if st.active {
                    format!("{label} · f1 {:.1} Hz · {:.0} km/h", st.f1, st.kmh)
                } else {
                    format!("INVERTER OFF · {:.0} km/h", st.kmh)
                };
                Frame::new().fill(tint).corner_radius(3).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
                    ui.label(RichText::new(text).color(colour));
                });
            });
        });
    }

    fn trains(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("TRAIN").color(AMBER).strong());
            for i in 0..self.presets.len() {
                let key = if i < 10 { format!("{} ", (i + 1) % 10) } else { String::new() };
                if chip(ui, &format!("{key}{}", self.presets[i].name), i == self.sel) {
                    self.select(i);
                }
            }
        });
    }

    fn controller(&mut self, ui: &mut Ui) {
        let st = self.snap.st.clone();
        heading(ui, "MASTER CONTROLLER");
        let w = ui.available_width();
        for i in (0..NOTCHES.len()).rev() {
            let on = st.notch == i;
            let colour = if on {
                Color32::WHITE
            } else if i < NOTCH_N {
                Color32::from_rgb(0xe8, 0xa0, 0x9a)
            } else if i > NOTCH_N {
                Color32::from_rgb(0xa8, 0xd8, 0xb0)
            } else {
                TEXT
            };
            let text = RichText::new(format!("{:<3}{}", NOTCHES[i], NOTCH_DESC[i])).color(colour);
            let b = egui::Button::new(text).selected(on).min_size(vec2(w, 24.0));
            if ui.add(b).clicked() {
                if self.snap.auto != AutoPhase::Idle {
                    self.shared.send(Cmd::Auto(false));
                }
                self.shared.send(Cmd::Notch(i));
            }
        }
        ui.add_space(4.0);
        ui.label(RichText::new(if st.braking { "Brake effort" } else { "Tractive effort" }).color(MUTED));
        level_bar(ui, st.torque as f32, if st.braking { FAULT } else { OK }, &format!("{:.0} %", st.torque * 100.0));
        ui.label(RichText::new("Brake cylinder").color(MUTED));
        level_bar(ui, st.bc as f32, TRACE, &format!("{:.0} %", st.bc * 100.0));
        rule(ui);
        let auto = self.snap.auto != AutoPhase::Idle;
        ui.horizontal_wrapped(|ui| {
            if chip(ui, "Auto run", auto) {
                self.shared.send(Cmd::Auto(!auto));
            }
            let doors = match (self.snap.doors_open, self.snap.door_busy) {
                (true, true) => "Doors OPENING",
                (true, false) => "Doors OPEN",
                (false, true) => "Doors CLOSING",
                (false, false) => "Doors CLOSED",
            };
            if chip(ui, doors, self.snap.doors_open) {
                self.shared.send(Cmd::Doors(!self.snap.doors_open));
            }
            if chip(ui, "Emergency", st.notch == 0) {
                self.shared.send(Cmd::Auto(false));
                self.shared.send(Cmd::Notch(0));
            }
            if chip(ui, if self.controls.regen_off { "Regen OFF" } else { "Regen ON" }, !self.controls.regen_off) {
                self.controls.regen_off = !self.controls.regen_off;
            }
            let (label, next) = match self.controls.comp {
                CompMode::Auto => ("Compressor AUTO", CompMode::On),
                CompMode::On => ("Compressor ON", CompMode::Off),
                CompMode::Off => ("Compressor OFF", CompMode::Auto),
            };
            if chip(ui, label, self.snap.comp_running) {
                self.controls.comp = next;
            }
        });
        if auto {
            let phase = match self.snap.auto {
                AutoPhase::Dwell => "station stop",
                AutoPhase::Accel => "power",
                AutoPhase::Coast => "coast",
                AutoPhase::Brake => "brake",
                AutoPhase::Idle => "",
            };
            ui.label(RichText::new(format!("Auto: {phase} · stop in {:.0} m", self.snap.to_stop.max(0.0))).color(MUTED));
        }
        self.supply(ui);
        rule(ui);
        ui.label(RichText::new("Keys: Up/Down notch · Space coast · B emergency · R auto run · D doors · G regen · V supply · 1-9, 0 train").color(MUTED).small());
        rule(ui);
        ui.label(RichText::new(&self.edit.name).strong());
        ui.label(RichText::new(format!("{} · {}", self.edit.operator, self.edit.device)).color(MUTED));
        ui.add_space(2.0);
        ui.label(RichText::new(&self.edit.blurb).color(MUTED).small());
    }

    fn dial(&self, ui: &mut Ui, size: egui::Vec2) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter_at(rect);
        let st = &self.snap.st;
        let vmax = (self.edit.train.vmax / 20.0).ceil() * 20.0;
        let c = pos2(rect.center().x, rect.bottom() - 34.0);
        let r = (rect.width() * 0.5 - 30.0).min(rect.height() - 62.0);
        let at = |t: f32, rad: f32| {
            let a = (180.0 - 180.0 * t.clamp(0.0, 1.0)).to_radians();
            pos2(c.x + rad * a.cos(), c.y - rad * a.sin())
        };
        let arc = |t0: f32, t1: f32| (0..=48).map(|i| at(t0 + (t1 - t0) * i as f32 / 48.0, r)).collect::<Vec<_>>();
        p.add(egui::Shape::line(arc(0.0, 1.0), Stroke::new(5.0, TRACK)));
        let t = (st.kmh / vmax) as f32;
        let colour = if st.active { mode_colour(st.mode) } else { MUTED };
        p.add(egui::Shape::line(arc(0.0, t), Stroke::new(5.0, colour)));
        let mut v = 0.0;
        while v <= vmax + 0.1 {
            let tt = (v / vmax) as f32;
            p.line_segment([at(tt, r + 5.0), at(tt, r + 10.0)], Stroke::new(1.0, MUTED));
            p.text(at(tt, r + 19.0), Align2::CENTER_CENTER, format!("{v:.0}"), FontId::monospace(10.0), MUTED);
            v += 20.0;
        }
        p.line_segment([c, at(t, r - 8.0)], Stroke::new(2.0, Color32::WHITE));
        p.circle_filled(c, 4.0, Color32::WHITE);
        p.text(pos2(c.x, c.y + 20.0), Align2::CENTER_CENTER, format!("{:.1}", st.kmh), FontId::monospace(22.0), Color32::WHITE);
        p.text(pos2(c.x + 50.0, c.y + 23.0), Align2::LEFT_CENTER, "km/h", FontId::monospace(11.0), MUTED);
    }

    /// The line between two stations, with the train on it.
    fn line_strip(&self, ui: &mut Ui) {
        let (resp, p) = ui.allocate_painter(vec2(ui.available_width(), 30.0), Sense::hover());
        let r = resp.rect;
        let l = self.controls.scenery.station_m.max(200.0) as f64;
        let d = self.snap.st.distance;
        let from = (d / l).floor() * l;
        // At a stop mark the train is in the station: show it at the left end.
        let frac = ((d - from) / l) as f32;
        let (x0, x1, y) = (r.left() + 40.0, r.right() - 12.0, r.center().y + 6.0);
        let x = |f: f32| x0 + (x1 - x0) * f.clamp(0.0, 1.0);
        p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(2.0, BORDER));
        let font = FontId::monospace(11.0);
        for (f, km, align) in [(0.0, from, Align2::LEFT_CENTER), (1.0, from + l, Align2::RIGHT_CENTER)] {
            p.rect_filled(Rect::from_center_size(pos2(x(f), y), vec2(5.0, 13.0)), 0.0, AMBER);
            p.text(pos2(x(f), r.top() + 5.0), align, format!("station {:.2} km", km / 1000.0), font.clone(), MUTED);
        }
        // The stop mark of the automatic driver.
        if self.snap.auto != AutoPhase::Idle && self.snap.to_stop > 0.0 && self.snap.to_stop < l {
            let f = frac + (self.snap.to_stop / l) as f32;
            if f <= 1.0 {
                p.line_segment([pos2(x(f), y - 8.0), pos2(x(f), y + 8.0)], Stroke::new(1.0, OK));
            }
        }
        // The train: 130 m long, the front at its position.
        let len = ((130.0 / l) as f32 * (x1 - x0)).max(8.0);
        let front = x(frac);
        let body = Rect::from_min_max(pos2((front - len).max(r.left() + 2.0), y - 4.0), pos2(front, y + 4.0));
        p.rect_filled(body, 1.0, if self.snap.doors_open { OK } else { TRACE });
        let to_next = from + l - d;
        let label = if self.snap.st.kmh < 0.3 && (frac < 0.01 || frac > 0.99) {
            "at the station".to_string()
        } else {
            format!("{:.0} m to the next station · {:.0} km/h", to_next, self.snap.st.kmh)
        };
        p.text(pos2(r.center().x, r.top() + 5.0), Align2::CENTER_CENTER, label, font, TEXT);
    }

    fn readouts(&self, ui: &mut Ui) {
        let st = &self.snap.st;
        let label = traction::Carrier { fc: st.fc, mode: st.mode, n: st.n, depth: st.depth, sweep: st.sweep }.label(self.edit.drive.brake_hold.both);
        let ratio = if st.f1 > 0.5 && st.active { format!("{:.1}", st.fc / st.f1) } else { "-".into() };
        let rows: [(&str, String, Color32); 10] = [
            ("Pulse mode", if st.active { label } else { "OFF".into() }, if st.active { mode_colour(st.mode) } else { MUTED }),
            ("Output f1", format!("{:.1} Hz", st.f1), Color32::WHITE),
            ("Carrier fc", format!("{:.0} Hz", st.fc), Color32::WHITE),
            ("fc / f1", ratio, TEXT),
            ("Motor", format!("{:.0} rpm", st.rpm), TEXT),
            ("Slip", format!("{:+.2} Hz", st.slip), TEXT),
            ("Mod index", format!("{:.2}", st.mod_index), TEXT),
            ("Accel", format!("{:+.2} m/s2", st.accel), TEXT),
            ("Regen", format!("{:.0} %", st.regen_frac * 100.0), if st.regen { OK } else { MUTED }),
            ("Scene", format!("{} · {:.2} km", if self.snap.tunnel > 0.5 { "tunnel" } else { "open air" }, st.distance / 1000.0), TEXT),
        ];
        egui::Grid::new("readouts").num_columns(4).spacing(vec2(14.0, 5.0)).show(ui, |ui| {
            for pair in rows.chunks(2) {
                for (name, value, colour) in pair {
                    ui.label(RichText::new(*name).color(MUTED));
                    ui.label(RichText::new(value).color(*colour).strong());
                }
                ui.end_row();
            }
        });
    }

    /// Oscilloscope of the inverter pulses, from the same comparator rule as `pwm.rs`.
    /// Lanes: reference and carrier, the switch state of phase A, the voltage A to B.
    /// Locked modes trigger on the fundamental. Free-running modes trigger on the
    /// carrier, and the reference moves slowly through the picture.
    fn pulse_scope(&mut self, ui: &mut Ui, height: f32) {
        let width = ui.available_width().max(60.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, SCOPE_BG);
        let font = FontId::monospace(10.0);
        let st = self.snap.st.clone();
        let dt = ui.input(|i| i.stable_dt).min(0.1) as f64;
        let chopper = st.mode == Mode::Chopper;
        let on = st.active && st.mode != Mode::Off && (st.f1 > 0.05 || chopper);
        let locked = matches!(st.mode, Mode::Sync | Mode::OnePulse);
        let (f1, fc) = (st.f1.max(0.05), st.fc.max(1.0));
        // Time across the picture.
        let span = if chopper {
            6.0 / fc
        } else if st.mode == Mode::OnePulse {
            2.0 / f1
        } else if locked {
            1.0 / f1
        } else {
            (1.0 / f1).min(14.0 / fc)
        };
        if locked {
            self.osc_theta = 0.0;
        } else {
            self.osc_theta = (self.osc_theta + f1.min(0.12) * dt).fract();
        }
        self.osc_frame = self.osc_frame.wrapping_add(1);
        if self.osc_frame.is_multiple_of(8) {
            self.osc_seed = self.osc_seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        }
        p.text(pos2(rect.left() + 6.0, rect.top() + 3.0), Align2::LEFT_TOP, "PULSES", font.clone(), AMBER);
        let note = if !on {
            "inverter off".to_string()
        } else if span >= 0.001 {
            format!("{:.1} ms", span * 1000.0)
        } else {
            format!("{:.0} us", span * 1e6)
        };
        p.text(pos2(rect.right() - 6.0, rect.top() + 3.0), Align2::RIGHT_TOP, note, font.clone(), MUTED);
        let plot = Rect::from_min_max(pos2(rect.left() + 30.0, rect.top() + 18.0), pos2(rect.right() - 6.0, rect.bottom() - 5.0));
        let lane_h = plot.height() / 3.0;
        let lane = |i: usize| {
            let top = plot.top() + lane_h * i as f32;
            (top + lane_h * 0.5, lane_h * 0.5 - 4.0)
        };
        let names = if chopper { ["saw", "sw", "i"] } else { ["ref", "A", "A-B"] };
        for (i, name) in names.iter().enumerate() {
            let (mid, _) = lane(i);
            p.hline(plot.x_range(), mid, Stroke::new(1.0, Color32::from_gray(0x26)));
            p.text(pos2(plot.left() - 4.0, mid), Align2::RIGHT_CENTER, *name, font.clone(), MUTED);
        }
        if !on {
            return;
        }
        let n = ((plot.width() * ui.ctx().pixels_per_point()) as usize * 4).clamp(64, 8192);
        let x = |i: usize| plot.left() + plot.width() * i as f32 / (n - 1) as f32;
        let colour = mode_colour(st.mode);
        let mut l0: Vec<egui::Pos2> = Vec::with_capacity(n);
        let mut l0b: Vec<egui::Pos2> = Vec::with_capacity(n);
        let mut l1: Vec<egui::Pos2> = Vec::with_capacity(n);
        let mut l2: Vec<egui::Pos2> = Vec::with_capacity(n);
        let (m0, h0) = lane(0);
        let (m1, h1) = lane(1);
        let (m2, h2) = lane(2);
        let step = span / (n - 1) as f64;
        if chopper {
            let duty = st.duty.clamp(0.0, 1.0) as f32;
            let mut cur = 0.0f32;
            let mut ripple = Vec::with_capacity(n);
            for i in 0..n {
                let saw = (fc * step * i as f64).fract() as f32;
                let s = if saw < duty { 1.0 } else { -1.0 };
                l0.push(pos2(x(i), m0 - h0 * (2.0 * saw - 1.0)));
                l0b.push(pos2(x(i), m0 - h0 * (2.0 * duty - 1.0)));
                l1.push(pos2(x(i), m1 - h1 * s));
                cur += (s - (2.0 * duty - 1.0)) * (fc * step) as f32;
                ripple.push(cur);
            }
            let (lo, hi) = ripple.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
            let (c, k) = ((lo + hi) * 0.5, (hi - lo).max(1e-6) * 0.5);
            for (i, v) in ripple.iter().enumerate() {
                l2.push(pos2(x(i), m2 - h2 * (v - c) / k));
            }
        } else {
            let one = st.mode == Mode::OnePulse;
            let m = (st.mod_index * 1.2732) as f32;
            let mut rng = self.osc_seed | 1;
            let mut uni = move || {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (rng >> 8) as f64 / 16_777_216.0
            };
            let (mut car, mut jitter) = (0.0f64, 1.0f64);
            for i in 0..n {
                let theta = self.osc_theta + f1 * step * i as f64;
                match st.mode {
                    Mode::Sync => car = st.n as f64 * theta,
                    Mode::Rand => {
                        let before = (car * 2.0).floor();
                        car += fc * jitter * step;
                        if (car * 2.0).floor() != before {
                            jitter = 1.0 + 1.6 * st.depth * (uni() + uni() - 1.0);
                        }
                    }
                    _ => car = fc * step * i as f64,
                }
                let c = if one { 0.0 } else { (4.0 * (car.fract() - 0.5).abs() - 1.0) as f32 };
                let th = (theta * std::f64::consts::TAU) as f32;
                let ra = th.sin();
                let rb = (th - 2.094_395).sin();
                let (sa, sb) = if one {
                    (ra.signum(), rb.signum())
                } else {
                    ((m * ra - c).signum(), (m * rb - c).signum())
                };
                let shown = if one { ra } else { m * ra };
                l0.push(pos2(x(i), m0 - h0 * c.clamp(-1.0, 1.0)));
                l0b.push(pos2(x(i), m0 - h0 * shown.clamp(-1.0, 1.0)));
                l1.push(pos2(x(i), m1 - h1 * sa));
                l2.push(pos2(x(i), m2 - h2 * (sa - sb) * 0.5));
            }
        }
        if !(st.mode == Mode::OnePulse) {
            p.add(egui::Shape::line(l0, Stroke::new(1.0, Color32::from_gray(0x55))));
        }
        p.add(egui::Shape::line(l0b, Stroke::new(1.0, TEXT)));
        p.add(egui::Shape::line(l1, Stroke::new(1.0, colour)));
        p.add(egui::Shape::line(l2, Stroke::new(1.0, TRACE)));
    }

    /// The phone layout ("Cab"): the lever at the left thumb, then the dial, the
    /// pulses, the spectrum and the waterfall. The settings are in a sheet at the right.
    fn ui_touch(&mut self, ui: &mut Ui) {
        let plain = |fill: Color32, m: i8| Frame::new().fill(fill).inner_margin(Margin::same(m));
        let st = self.snap.st.clone();
        let auto = self.snap.auto != AutoPhase::Idle;
        egui::Panel::top("t_top").frame(plain(BAR, 5)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut pick = None;
                egui::ComboBox::from_id_salt("t_train").selected_text(RichText::new(&self.edit.name).color(AMBER).strong()).width(210.0).height(280.0).show_ui(ui, |ui| {
                    for (i, p) in self.presets.iter().enumerate() {
                        if ui.selectable_label(i == self.sel, &p.name).clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some(i) = pick {
                    self.select(i);
                }
                let (colour, tint) = if st.active { (OK, OK_BG) } else { (MUTED, BG) };
                let label = traction::Carrier { fc: st.fc, mode: st.mode, n: st.n, depth: st.depth, sweep: st.sweep }.label(self.edit.drive.brake_hold.both);
                let text = if st.active { format!("{label} · f1 {:.1} Hz", st.f1) } else { "INVERTER OFF".to_string() };
                Frame::new().fill(tint).corner_radius(3).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
                    ui.label(RichText::new(text).color(colour));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if chip(ui, "MENU", self.sheet) {
                        self.sheet = !self.sheet;
                    }
                    let doors = match (self.snap.doors_open, self.snap.door_busy) {
                        (true, true) => "Doors OPENING",
                        (true, false) => "Doors OPEN",
                        (false, true) => "Doors CLOSING",
                        (false, false) => "Doors CLOSED",
                    };
                    if chip(ui, doors, self.snap.doors_open) {
                        self.shared.send(Cmd::Doors(!self.snap.doors_open));
                    }
                    if chip(ui, "Auto run", auto) {
                        self.shared.send(Cmd::Auto(!auto));
                    }
                });
            });
        });
        egui::Panel::bottom("t_line").frame(plain(BG, 4)).show(ui, |ui| self.line_strip(ui));
        egui::Panel::left("t_lever").frame(plain(BG, 5)).resizable(false).default_size(92.0).show(ui, |ui| {
            let gap = 3.0;
            ui.spacing_mut().item_spacing.y = gap;
            ui.spacing_mut().button_padding.y = 0.0;
            ui.spacing_mut().interact_size.y = 16.0;
            let n = NOTCHES.len();
            let h = ((ui.available_height() - gap * (n - 1) as f32) / n as f32).max(20.0);
            let w = ui.available_width();
            for i in (0..n).rev() {
                let on = st.notch == i;
                let colour = if on {
                    Color32::WHITE
                } else if i < NOTCH_N {
                    Color32::from_rgb(0xe8, 0xa0, 0x9a)
                } else if i > NOTCH_N {
                    Color32::from_rgb(0xa8, 0xd8, 0xb0)
                } else {
                    TEXT
                };
                let b = egui::Button::new(RichText::new(NOTCHES[i]).color(colour).strong().size(15.0)).selected(on).min_size(vec2(w, h));
                if ui.add_sized(vec2(w, h), b).clicked() {
                    if auto {
                        self.shared.send(Cmd::Auto(false));
                    }
                    self.shared.send(Cmd::Notch(i));
                }
            }
        });
        if self.sheet {
            egui::Panel::right("t_sheet").frame(plain(BG, 8)).resizable(false).default_size(340.0).show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    heading(ui, "TRAIN");
                    ui.label(RichText::new(format!("{} · {}", self.edit.operator, self.edit.device)).color(MUTED));
                    ui.label(RichText::new(if st.braking { "Brake effort" } else { "Tractive effort" }).color(MUTED));
                    level_bar(ui, st.torque as f32, if st.braking { FAULT } else { OK }, &format!("{:.0} %", st.torque * 100.0));
                    ui.label(RichText::new("Brake cylinder").color(MUTED));
                    level_bar(ui, st.bc as f32, TRACE, &format!("{:.0} %", st.bc * 100.0));
                    ui.horizontal_wrapped(|ui| {
                        let on = self.controls.power;
                        if chip(ui, if on { "POWER ON" } else { "POWER OFF" }, on) {
                            self.controls.power = !on;
                        }
                        if chip(ui, if self.controls.regen_off { "Regen OFF" } else { "Regen ON" }, !self.controls.regen_off) {
                            self.controls.regen_off = !self.controls.regen_off;
                        }
                        let (label, next) = match self.controls.comp {
                            CompMode::Auto => ("Compressor AUTO", CompMode::On),
                            CompMode::On => ("Compressor ON", CompMode::Off),
                            CompMode::Off => ("Compressor OFF", CompMode::Auto),
                        };
                        if chip(ui, label, self.snap.comp_running) {
                            self.controls.comp = next;
                        }
                    });
                    self.supply(ui);
                    if !self.status.is_empty() {
                        ui.label(RichText::new(&self.status).color(if self.status_bad { FAULT } else { MUTED }).small());
                    }
                    rule(ui);
                    self.mixer(ui);
                    rule(ui);
                    self.editor(ui);
                });
            });
        }
        egui::CentralPanel::default().frame(plain(BG, 5)).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            let top = (ui.available_height() * 0.36).clamp(96.0, 150.0);
            ui.horizontal(|ui| {
                self.dial(ui, vec2((top * 1.6).min(ui.available_width() * 0.45), top));
                self.pulse_scope(ui, top);
            });
            self.scope(ui);
        });
    }

    /// Carrier frequency against speed, with one colour for each pulse mode.
    fn carrier_chart(&self, ui: &mut Ui, height: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, SCOPE_BG);
        let plot = Rect::from_min_max(pos2(rect.left() + 44.0, rect.top() + 18.0), pos2(rect.right() - 8.0, rect.bottom() - 16.0));
        let vmax = self.edit.train.vmax;
        let top = self.sweep.iter().flatten().map(|s| s.fc * (1.0 + s.depth)).fold(300.0, f64::max) * 1.12;
        let xy = |kmh: f64, hz: f64| pos2(plot.left() + plot.width() * (kmh / vmax) as f32, plot.bottom() - plot.height() * (hz / top).min(1.0) as f32);
        let font = FontId::monospace(10.0);
        let step = [100.0, 200.0, 500.0, 1000.0, 2000.0].into_iter().find(|s| top / s <= 5.0).unwrap_or(5000.0);
        let mut hz = 0.0;
        while hz < top {
            let y = xy(0.0, hz).y;
            p.hline(plot.x_range(), y, Stroke::new(1.0, Color32::from_gray(0x26)));
            p.text(pos2(plot.left() - 4.0, y), Align2::RIGHT_CENTER, format!("{hz:.0}"), font.clone(), MUTED);
            hz += step;
        }
        let mut v = 0.0;
        while v <= vmax {
            p.text(pos2(xy(v, 0.0).x, plot.bottom() + 8.0), Align2::CENTER_CENTER, format!("{v:.0}"), font.clone(), MUTED);
            v += 20.0;
        }
        p.text(pos2(rect.left() + 4.0, rect.top() + 9.0), Align2::LEFT_CENTER, "CARRIER Hz / km/h", font.clone(), AMBER);
        let mut x = rect.right() - 8.0;
        for (m, name) in
            [(Mode::Chopper, "chop"), (Mode::Hold, "hold"), (Mode::OnePulse, "1-pulse"), (Mode::Sync, "sync"), (Mode::Rand, "random"), (Mode::Async, "async")]
        {
            let r = p.text(pos2(x, rect.top() + 9.0), Align2::RIGHT_CENTER, name, font.clone(), mode_colour(m));
            x = r.left() - 10.0;
        }
        // The output frequency itself.
        if let (Some(a), Some(b)) = (self.sweep[0].first(), self.sweep[0].last()) {
            p.line_segment([xy(a.kmh, a.f1), xy(b.kmh, b.f1)], Stroke::new(1.0, Color32::from_gray(0x50)));
        }
        for (k, sweep) in self.sweep.iter().enumerate().rev() {
            let dim = if k == 1 { 0.4 } else { 1.0 };
            for w in sweep.windows(2) {
                let (a, b) = (w[0], w[1]);
                if a.mode == Mode::Off {
                    continue;
                }
                let colour = mode_colour(a.mode).gamma_multiply(dim);
                if a.mode == Mode::Rand && k == 0 {
                    let band = [xy(a.kmh, a.fc * (1.0 - a.depth)), xy(a.kmh, a.fc * (1.0 + a.depth))];
                    p.line_segment(band, Stroke::new(1.5, colour.gamma_multiply(0.3)));
                }
                if a.mode == b.mode && a.n == b.n {
                    p.line_segment([xy(a.kmh, a.fc), xy(b.kmh, b.fc)], Stroke::new(1.5, colour));
                } else {
                    p.circle_filled(xy(a.kmh, a.fc), 1.0, colour);
                }
            }
        }
        let st = &self.snap.st;
        let x = xy(st.kmh.min(vmax), 0.0).x;
        p.vline(x, plot.y_range(), Stroke::new(1.0, Color32::from_white_alpha(60)));
        if st.active {
            p.circle_filled(xy(st.kmh.min(vmax), st.fc), 4.0, Color32::WHITE);
        }
    }

    /// Spectrum on top, waterfall below, on one frequency axis.
    fn scope(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("SPECTRUM").color(AMBER).strong());
            for hz in [2500.0, 5000.0, 10000.0] {
                if chip(ui, &format!("{:.1} kHz", hz / 1000.0), self.max_hz == hz) {
                    self.max_hz = hz;
                    self.wf_cols = 0;
                }
            }
        });
        let ppp = ui.ctx().pixels_per_point();
        let snap_px = |v: f32| (v * ppp).round() / ppp;
        let avail = ui.available_rect_before_wrap();
        let left = snap_px(avail.left());
        let cols = (((avail.width() - 2.0) * ppp).floor() as usize).max(16);
        let width = cols as f32 / ppp;
        let spec_h = snap_px((avail.height() * 0.38).clamp(90.0, 190.0));
        let top = snap_px(avail.top());
        let spec = Rect::from_min_size(pos2(left, top), vec2(width, spec_h));
        let wf_rows = (((avail.height() - spec_h - 2.0) * ppp).floor() as usize).max(8);
        let wf = Rect::from_min_size(pos2(left, spec.bottom()), vec2(width, wf_rows as f32 / ppp));
        ui.allocate_rect(avail, Sense::hover());
        let p = ui.painter_at(avail);
        p.rect_filled(spec, 0.0, SCOPE_BG);

        // Spectrum trace.
        let (lo, hi) = (-110.0f32, -15.0f32);
        let mut cols_buf = std::mem::take(&mut self.cols);
        self.analyser.columns(&self.analyser.now, cols, self.max_hz, &mut cols_buf);
        let font = FontId::monospace(10.0);
        let grid = if self.max_hz > 6000.0 { 1000.0 } else { 500.0 };
        let mut f = grid;
        while f < self.max_hz {
            let x = spec.left() + width * f / self.max_hz;
            p.vline(x, spec.y_range(), Stroke::new(1.0, Color32::from_gray(0x24)));
            p.text(pos2(x, spec.bottom() - 7.0), Align2::CENTER_CENTER, format!("{f:.0}"), font.clone(), MUTED);
            f += grid;
        }
        let pts: Vec<_> = cols_buf
            .iter()
            .enumerate()
            .map(|(i, v)| pos2(spec.left() + (i as f32 + 0.5) / ppp, spec.bottom() - spec.height() * ((v - lo) / (hi - lo)).clamp(0.0, 1.0)))
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.0, TRACE)));
        let st = &self.snap.st;
        if st.active {
            let c = mode_colour(st.mode);
            for (hz, name, colour) in [(st.f1, "f1", OK), (st.fc, "fc", c), (2.0 * st.fc, "2fc", c)] {
                if hz > 1.0 && (hz as f32) < self.max_hz {
                    let x = spec.left() + width * hz as f32 / self.max_hz;
                    p.vline(x, spec.y_range(), Stroke::new(1.0, colour.gamma_multiply(0.45)));
                    p.text(pos2(x + 3.0, spec.top() + 7.0), Align2::LEFT_CENTER, name, font.clone(), colour);
                }
            }
        }

        // Waterfall: one texel for one physical pixel, newest row on top.
        if self.wf_cols != cols {
            self.wf_cols = cols;
            self.wf_rows.clear();
            self.wf_serial = self.analyser.serial.saturating_sub(self.analyser.rows.len() as u64);
        }
        let fresh = (self.analyser.serial - self.wf_serial) as usize;
        let have = self.analyser.rows.len();
        for row in self.analyser.rows.iter().skip(have.saturating_sub(fresh)) {
            self.analyser.columns(row, cols, self.max_hz, &mut cols_buf);
            let line = cols_buf.iter().map(|v| self.palette[(((v + 92.0) / 70.0).clamp(0.0, 1.0) * 255.0) as usize]).collect();
            self.wf_rows.push_back(line);
        }
        self.wf_serial = self.analyser.serial;
        while self.wf_rows.len() > 1200 {
            self.wf_rows.pop_front();
        }
        self.cols = cols_buf;
        let mut px = Vec::with_capacity(cols * wf_rows);
        for row in self.wf_rows.iter().rev().take(wf_rows) {
            px.extend_from_slice(row);
        }
        px.resize(cols * wf_rows, self.palette[0]);
        let img = ColorImage::new([cols, wf_rows], px);
        match &mut self.wf_tex {
            Some(t) => t.set(img, TextureOptions::NEAREST),
            None => self.wf_tex = Some(ui.ctx().load_texture("waterfall", img, TextureOptions::NEAREST)),
        }
        if let Some(t) = &self.wf_tex {
            p.image(t.id(), wf, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
    }

    fn mixer(&mut self, ui: &mut Ui) {
        heading(ui, "MIXER");
        let m = &mut self.controls.mix;
        egui::Grid::new("mixer").num_columns(2).show(ui, |ui| {
            for (name, v, max) in [
                ("Master", &mut m.master, 1.0),
                ("Inverter", &mut m.inverter, 2.0),
                ("Gear", &mut m.gear, 2.0),
                ("Wheel / rail", &mut m.roll, 2.0),
                ("Brakes / air", &mut m.brake, 2.0),
                ("Auxiliaries", &mut m.aux, 2.0),
                ("Reverb", &mut m.reverb, 1.0),
            ] {
                ui.label(RichText::new(name).color(MUTED));
                ui.add(egui::Slider::new(v, 0.0..=max).fixed_decimals(2));
                ui.end_row();
            }
        });
        heading(ui, "LISTENER");
        let s = &mut self.controls.scenery;
        ui.horizontal(|ui| {
            for (l, name) in [(Listener::Saloon, "Saloon"), (Listener::Cab, "Cab"), (Listener::Platform, "Platform")] {
                if chip(ui, name, s.listener == l) {
                    s.listener = l;
                }
            }
        });
        ui.horizontal(|ui| {
            for (sc, name) in [(Scene::Open, "Open air"), (Scene::Tunnel, "Tunnel"), (Scene::Mixed, "Mixed")] {
                if chip(ui, name, s.scene == sc) {
                    s.scene = sc;
                }
            }
            if chip(ui, if s.jointed { "Jointed rail" } else { "Welded rail" }, s.jointed) {
                s.jointed = !s.jointed;
            }
        });
        egui::Grid::new("scene").num_columns(2).show(ui, |ui| {
            ui.label(RichText::new("Curves").color(MUTED));
            ui.add(egui::Slider::new(&mut s.curves, 0.0..=1.0).fixed_decimals(2));
            ui.end_row();
            ui.label(RichText::new("Station distance").color(MUTED));
            ui.add(egui::Slider::new(&mut s.station_m, 300.0..=4000.0).fixed_decimals(0).suffix(" m"));
            ui.end_row();
        });
    }

    fn editor(&mut self, ui: &mut Ui) {
        heading(ui, "DRIVE EDITOR");
        ui.horizontal_wrapped(|ui| {
            let recording = self.rec.is_some();
            if chip(ui, if recording { "Stop recording" } else { "Record WAV" }, recording) {
                self.toggle_recording();
            }
            if ui.button("Reset train").clicked() {
                self.edit = self.presets[self.sel].clone();
                self.edited();
            }
            if ui.button("Copy JSON").clicked() {
                match serde_json::to_string_pretty(&self.edit) {
                    Ok(s) => {
                        ui.ctx().copy_text(s);
                        self.say("Preset JSON is on the clipboard".into(), false);
                    }
                    Err(e) => self.say(e.to_string(), true),
                }
            }
        });
        let mut ch = false;
        let e = &mut self.edit;
        ui.label(RichText::new("Vehicle").strong());
        egui::Grid::new("ed-train").num_columns(2).show(ui, |ui| {
            ch |= num(ui, "Wheel diameter m", &mut e.train.wheel, 0.5..=1.2, 0.005);
            ch |= num(ui, "Gear ratio", &mut e.train.gear, 2.0..=12.0, 0.02);
            ch |= num(ui, "Pole pairs", &mut e.train.poles, 1.0..=4.0, 0.03);
            ch |= num(ui, "Top speed km/h", &mut e.train.vmax, 40.0..=200.0, 1.0);
            ch |= num(ui, "Accel m/s2", &mut e.train.accel, 0.3..=1.6, 0.01);
            ch |= num(ui, "Brake m/s2", &mut e.train.brake, 0.4..=1.6, 0.01);
        });
        ui.label(RichText::new("Inverter and motor").strong());
        egui::Grid::new("ed-drive").num_columns(2).show(ui, |ui| {
            ch |= num(ui, "Slip Hz", &mut e.drive.slip, 0.0..=6.0, 0.02);
            ch |= num(ui, "Level", &mut e.drive.level, 0.0..=2.0, 0.01);
            ch |= num(ui, "Brightness", &mut e.drive.bright, 0.3..=3.0, 0.01);
            ch |= num(ui, "Resonance Hz", &mut e.drive.res.f, 200.0..=5000.0, 5.0);
            ch |= num(ui, "Resonance Q", &mut e.drive.res.q, 0.3..=12.0, 0.02);
            ch |= num(ui, "Resonance gain dB", &mut e.drive.res.g, 0.0..=18.0, 0.1);
            ch |= num(ui, "Rotor slots", &mut e.drive.slots, 0.0..=120.0, 0.2);
            ch |= num(ui, "Slot tone level", &mut e.drive.slot_level, 0.0..=2.0, 0.01);
            ch |= num(ui, "Random PWM to f1 Hz", &mut e.drive.rand.up_to, 0.0..=120.0, 0.2);
            ch |= num(ui, "Random fc start Hz", &mut e.drive.rand.fc[0], 100.0..=4000.0, 2.0);
            ch |= num(ui, "Random fc end Hz", &mut e.drive.rand.fc[1], 100.0..=4000.0, 2.0);
            ch |= num(ui, "Random depth", &mut e.drive.rand.depth, 0.0..=0.4, 0.002);
            ch |= num(ui, "Random level", &mut e.drive.rand.level, 0.0..=4.0, 0.02);
            ch |= num(ui, "Brake hold fc Hz", &mut e.drive.brake_hold.fc, 0.0..=2000.0, 2.0);
            ch |= num(ui, "Hold below f1 Hz", &mut e.drive.brake_hold.below_f1, 0.0..=120.0, 0.2);
            ch |= num(ui, "Regen cut km/h", &mut e.drive.brake_hold.cut_kmh, 0.0..=20.0, 0.05);
            if let Some(c) = &mut e.drive.chopper {
                ch |= num(ui, "Chopper fc low Hz", &mut c.fc_low, 50.0..=1500.0, 1.0);
                ch |= num(ui, "Chopper fc high Hz", &mut c.fc_high, 50.0..=1500.0, 1.0);
                ch |= num(ui, "Chopper bypass km/h", &mut c.bypass_kmh, 5.0..=120.0, 0.2);
                ch |= num(ui, "Chopper ripple", &mut c.ripple, 0.0..=2.0, 0.01);
            }
        });
        ui.label(RichText::new("Asynchronous segments (to f1, fc from, fc to)").strong());
        let mut remove = None;
        for (i, s) in e.drive.asynch.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ch |= ui.add(egui::DragValue::new(&mut s.up_to).range(0.0..=400.0).speed(0.2).suffix(" Hz")).changed();
                ch |= ui.add(egui::DragValue::new(&mut s.fc[0]).range(50.0..=5000.0).speed(2.0)).changed();
                ch |= ui.add(egui::DragValue::new(&mut s.fc[1]).range(50.0..=5000.0).speed(2.0)).changed();
                if ui.small_button("x").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            e.drive.asynch.remove(i);
            ch = true;
        }
        if ui.small_button("+ segment").clicked() {
            let last = e.drive.asynch.last().cloned().unwrap_or(Seg { up_to: 10.0, fc: [500.0, 500.0] });
            e.drive.asynch.push(Seg { up_to: last.up_to + 10.0, fc: [last.fc[1], last.fc[1]] });
            ch = true;
        }
        ui.label(RichText::new("Synchronous steps (pulses, to f1)").strong());
        let mut remove = None;
        for (i, s) in e.drive.sync.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("pulse", i)).width(70.0).selected_text(format!("{}-pulse", s.n)).show_ui(ui, |ui| {
                    for n in PULSE_OPTIONS {
                        ch |= ui.selectable_value(&mut s.n, n, format!("{n}-pulse")).changed();
                    }
                });
                if s.up_to > 1e6 {
                    ui.label(RichText::new("to top speed").color(MUTED));
                } else {
                    ch |= ui.add(egui::DragValue::new(&mut s.up_to).range(0.0..=400.0).speed(0.2).suffix(" Hz")).changed();
                }
                if ui.small_button("x").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove
            && e.drive.sync.len() > 1
        {
            e.drive.sync.remove(i);
            if let Some(l) = e.drive.sync.last_mut() {
                l.up_to = 1e9;
            }
            ch = true;
        }
        if ui.small_button("+ step").clicked() {
            let at = e.drive.sync.len().saturating_sub(1);
            let before = if at > 0 { e.drive.sync[at - 1].up_to } else { e.drive.rand.up_to.max(20.0) };
            e.drive.sync.insert(at, Step { n: 9, up_to: before + 10.0 });
            ch = true;
        }
        ui.label(RichText::new("Mechanical").strong());
        egui::Grid::new("ed-mech").num_columns(2).show(ui, |ui| {
            ch |= num(ui, "Pinion teeth", &mut e.mech.teeth, 10.0..=40.0, 0.1);
            ch |= num(ui, "Gear level", &mut e.mech.gear_level, 0.0..=2.0, 0.01);
            ch |= num(ui, "Gear resonance Hz", &mut e.mech.gear_res, 300.0..=5000.0, 5.0);
            ch |= num(ui, "Gear modulation", &mut e.mech.gear_mod, 0.0..=1.0, 0.01);
            ch |= num(ui, "Squeal modulation", &mut e.mech.squeal_mod, 0.0..=1.0, 0.01);
            ch |= num(ui, "Rolling level", &mut e.mech.roll_level, 0.0..=3.0, 0.01);
            ch |= num(ui, "Rail length m", &mut e.mech.joint_len, 6.0..=40.0, 0.1);
            ch |= num(ui, "Rumble", &mut e.mech.rumble, 0.0..=3.0, 0.01);
            ch |= num(ui, "Air level", &mut e.mech.air_level, 0.0..=2.0, 0.01);
            ch |= num(ui, "Motor fan blades", &mut e.mech.fan_blades, 0.0..=20.0, 0.1);
        });
        if ch {
            self.edited();
        }
    }

    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            match image::save_buffer(&shot.path, &rgba, image.size[0] as u32, image.size[1] as u32, image::ColorType::Rgba8) {
                Ok(()) => eprintln!("screenshot saved to {}", shot.path.display()),
                Err(e) => eprintln!("cannot save {}: {e}", shot.path.display()),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if shot.requested.is_none() && self.started.elapsed().as_secs_f32() >= shot.after {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            shot.requested = Some(Instant::now());
        } else if shot.requested.is_some_and(|t| t.elapsed().as_secs() > 3) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(s) = self.shared.snap.lock().unwrap().clone() {
            self.snap = s;
            // The carrier chart follows the supply.
            if let Some(ac) = self.snap.supply_ac
                && !self.snap.supply_busy
                && ac != self.chart_ac
            {
                self.chart_ac = ac;
                self.sweep = sweeps(&self.edit.on_supply(ac));
            }
        }
        self.shared.frames.fetch_add(1, Ordering::Relaxed);
        let fresh: Vec<f32> = self.shared.scope.lock().unwrap().drain(..).collect();
        self.analyser.feed(fresh.into_iter());
        self.screenshot(ctx);
        ctx.request_repaint();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.keys(ui);
        let plain = |fill: Color32, m: i8| Frame::new().fill(fill).inner_margin(Margin::same(m));
        if self.touch {
            self.ui_touch(ui);
            let mut shared = self.shared.controls.lock().unwrap();
            if *shared != self.controls {
                *shared = self.controls;
            }
            return;
        }
        egui::Panel::top("top").frame(plain(BAR, 6)).show(ui, |ui| self.top_bar(ui));
        egui::Panel::top("trains").frame(plain(BG, 6)).show(ui, |ui| self.trains(ui));
        egui::Panel::bottom("line").frame(plain(BG, 6)).show(ui, |ui| self.line_strip(ui));
        egui::Panel::left("controller").frame(plain(BG, 8)).resizable(false).default_size(250.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.controller(ui));
        });
        egui::Panel::right("editor").frame(plain(BG, 8)).resizable(false).default_size(330.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.mixer(ui);
                rule(ui);
                self.editor(ui);
            });
        });
        egui::CentralPanel::default().frame(plain(BG, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                self.dial(ui, vec2(250.0, 150.0));
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    self.readouts(ui);
                });
                ui.add_space(10.0);
                self.pulse_scope(ui, 150.0);
            });
            self.carrier_chart(ui, 170.0);
            ui.add_space(2.0);
            self.scope(ui);
        });
        let mut shared = self.shared.controls.lock().unwrap();
        if *shared != self.controls {
            *shared = self.controls;
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.rec.is_some() {
            self.toggle_recording();
        }
    }
}
