//! The simulator core: train state, automatic driver, compressor cycle and sound
//! engine in one object. The sound card callback and the offline render both drive it,
//! so the two give the same sound.

use crate::dsp::Rng;
use crate::engine::{BLOCK, Engine, Mix, Scenery};
use crate::presets::Preset;
use crate::traction::{self, NOTCH_N, NOTCHES, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompMode {
    Auto,
    On,
    Off,
}

/// Settings that the GUI changes at any time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub mix: Mix,
    pub scenery: Scenery,
    pub regen_off: bool,
    pub comp: CompMode,
    pub power: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self { mix: Mix::default(), scenery: Scenery::default(), regen_off: false, comp: CompMode::Auto, power: true }
    }
}

/// Time from the stop to the door close command in Auto run, s.
const DWELL_S: f64 = 11.0;
/// Time of a change of supply, s.
const SUPPLY_S: f64 = 3.3;

pub enum Cmd {
    Notch(usize),
    NotchStep(i32),
    Auto(bool),
    /// Open (true) or close the doors. Only at a standstill.
    Doors(bool),
    /// To the AC overhead line (true) or to the DC third rail. Only at a standstill,
    /// and only on a train with two supplies.
    Supply(bool),
    /// A different train: the state starts again.
    Select(Box<Preset>),
    /// The same train with edited parameters.
    Edit(Box<Preset>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoPhase {
    Idle,
    Dwell,
    Accel,
    Coast,
    Brake,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub st: State,
    pub auto: AutoPhase,
    pub comp_running: bool,
    pub tunnel: f32,
    /// Distance to the stop mark of the automatic driver, m.
    pub to_stop: f64,
    pub doors_open: bool,
    pub door_busy: bool,
    /// The supply in use: true = AC. None = a train with one supply.
    pub supply_ac: Option<bool>,
    /// A change of supply is in progress.
    pub supply_busy: bool,
}

pub struct Core {
    fs: f32,
    pub preset: Preset,
    /// The preset on the present supply.
    eff: Preset,
    ac: bool,
    supply_to: bool,
    supply_t: f64,
    pub st: State,
    pub engine: Engine,
    pub controls: Controls,
    auto: AutoPhase,
    auto_t: f64,
    stop_at: f64,
    doors_open: bool,
    /// A power step that waits for the doors to close.
    pending_notch: Option<usize>,
    /// The automatic driver came to this station with a stop (not the first start).
    arrived: bool,
    opened: bool,
    comp_timer: f64,
    comp_pumping: bool,
    rng: Rng,
    buf: [f32; BLOCK * 2],
    at: usize,
}

impl Core {
    pub fn new(fs: f32, preset: Preset) -> Self {
        let mut engine = Engine::new(fs);
        engine.apply_preset(&preset);
        Self {
            fs,
            eff: preset.clone(),
            ac: false,
            supply_to: false,
            supply_t: 0.0,
            preset,
            st: State::new(),
            engine,
            controls: Controls::default(),
            auto: AutoPhase::Idle,
            auto_t: 0.0,
            stop_at: 0.0,
            doors_open: false,
            pending_notch: None,
            arrived: false,
            opened: false,
            comp_timer: 24.0,
            comp_pumping: false,
            rng: Rng::new(0xc0ffee),
            buf: [0.0; BLOCK * 2],
            at: BLOCK,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            st: self.st.clone(),
            auto: self.auto,
            comp_running: self.engine.compressor_running(),
            tunnel: self.engine.tunnel,
            to_stop: self.stop_at - self.st.distance,
            doors_open: self.doors_open,
            door_busy: self.engine.door_busy(),
            supply_ac: self.preset.ac.as_ref().map(|_| if self.supply_t > 0.0 { self.supply_to } else { self.ac }),
            supply_busy: self.supply_t > 0.0,
        }
    }

    pub fn set_notch(&mut self, i: usize) {
        let i = i.min(NOTCHES.len() - 1);
        // Interlock: no power with open doors. The doors close first.
        if i > NOTCH_N && (self.doors_open || self.engine.door_busy()) {
            self.set_doors(false);
            self.pending_notch = Some(i);
            return;
        }
        // No power in a change of supply.
        if i > NOTCH_N && self.supply_t > 0.0 {
            self.pending_notch = Some(i);
            return;
        }
        self.pending_notch = None;
        if i == self.st.notch {
            return;
        }
        let was_emergency = self.st.notch == 0;
        self.st.notch = i;
        self.engine.relay_click();
        // The cylinders vent from the pressure model. Emergency is the exception: it
        // dumps the brake pipe.
        if i == 0 && !was_emergency {
            self.engine.brake_pipe_dump();
        }
    }

    fn set_doors(&mut self, open: bool) {
        if open != self.doors_open && self.st.kmh < 0.3 && !self.engine.door_busy() {
            self.doors_open = open;
            self.engine.door_cmd(open);
        }
    }

    pub fn command(&mut self, c: Cmd) {
        match c {
            Cmd::Doors(open) => self.set_doors(open),
            Cmd::Supply(ac) => self.set_supply(ac, false),
            Cmd::Notch(i) => self.set_notch(i),
            Cmd::NotchStep(d) => self.set_notch((self.st.notch as i32 + d).max(0) as usize),
            Cmd::Auto(on) => {
                self.auto = if on { AutoPhase::Dwell } else { AutoPhase::Idle };
                self.auto_t = 0.0;
                self.arrived = false;
                self.opened = false;
                if !on {
                    self.set_notch(NOTCH_N);
                }
            }
            Cmd::Select(p) => {
                self.preset = *p;
                self.eff = self.preset.clone();
                (self.ac, self.supply_t) = (false, 0.0);
                self.engine.set_line(false);
                let distance = self.st.distance;
                self.st = State::new();
                // Keep the place on the line, so the platform listener stays valid.
                self.st.distance = distance;
                self.auto = AutoPhase::Idle;
                self.doors_open = false;
                self.pending_notch = None;
                self.engine.apply_preset(&self.preset);
            }
            Cmd::Edit(p) => {
                self.preset = *p;
                self.eff = self.preset.on_supply(self.ac);
                self.engine.apply_preset(&self.eff);
            }
        }
    }

    /// Changes the supply. `now` = with no changeover time and no sounds (for renders).
    pub fn set_supply(&mut self, ac: bool, now: bool) {
        if self.preset.ac.is_none() || ac == self.ac || self.supply_t > 0.0 {
            return;
        }
        if now {
            self.ac = ac;
            self.eff = self.preset.on_supply(ac);
            self.engine.apply_preset(&self.eff);
            self.engine.set_line(ac);
        } else if self.st.kmh < 0.3 && self.st.notch <= NOTCH_N {
            self.supply_to = ac;
            self.supply_t = SUPPLY_S;
            self.engine.supply_change(ac);
        }
    }

    /// The automatic driver: station to station, with a stop at each station mark.
    fn auto_step(&mut self, dt: f64) {
        if self.auto == AutoPhase::Idle {
            return;
        }
        self.auto_t += dt;
        let t = &self.preset.train;
        let (kmh, v) = (self.st.kmh, self.st.kmh / 3.6);
        let target = t.vmax * 0.9;
        let to_stop = self.stop_at - self.st.distance;
        // Service braking at about B3, with the time that the brake needs to build.
        let a_plan = 0.62 * t.brake;
        let brake_dist = v * v / (2.0 * a_plan) + v * 1.6 + 2.0;
        match self.auto {
            AutoPhase::Dwell => {
                if self.st.notch != NOTCH_N {
                    self.set_notch(NOTCH_N);
                }
                // A station stop: open the doors, wait, close them, then go.
                let busy = self.engine.door_busy();
                if self.arrived {
                    if !self.opened && self.auto_t > 1.5 {
                        self.set_doors(true);
                        self.opened = self.doors_open;
                    } else if self.opened && self.doors_open && self.auto_t > DWELL_S {
                        self.set_doors(false);
                    }
                } else if self.doors_open {
                    self.set_doors(false);
                }
                let ready = !self.doors_open
                    && !busy
                    && if self.arrived { self.opened && self.auto_t > DWELL_S } else { self.auto_t > 2.0 };
                if ready {
                    self.arrived = false;
                    self.opened = false;
                    // The next mark that is at least a third of a station distance away.
                    let l = self.controls.scenery.station_m.max(200.0) as f64;
                    let mut k = (self.st.distance / l).ceil() * l;
                    if k - self.st.distance < l * 0.35 {
                        k += l;
                    }
                    self.stop_at = k;
                    self.auto = AutoPhase::Accel;
                    self.auto_t = 0.0;
                    self.set_notch(NOTCHES.len() - 1);
                }
            }
            AutoPhase::Accel => {
                if to_stop <= brake_dist {
                    self.auto = AutoPhase::Brake;
                    self.auto_t = 0.0;
                } else if kmh >= target || self.auto_t > 120.0 {
                    self.auto = AutoPhase::Coast;
                    self.auto_t = 0.0;
                    self.set_notch(NOTCH_N);
                }
            }
            AutoPhase::Coast => {
                if to_stop <= brake_dist {
                    self.auto = AutoPhase::Brake;
                    self.auto_t = 0.0;
                } else if kmh < target * 0.8 {
                    // Lost too much speed: take power again.
                    self.auto = AutoPhase::Accel;
                    self.set_notch(NOTCHES.len() - 1);
                }
            }
            AutoPhase::Brake => {
                // Deceleration needed to stop at the mark, as a brake step.
                let need = if to_stop > 0.5 { v * v / (2.0 * to_stop) } else { t.brake };
                let step = ((need / t.brake * 4.0 + 0.35).round() as i32).clamp(1, 4);
                let want = if kmh < 5.0 { 1.max(step.min(2)) } else { step } as usize;
                let notch = NOTCH_N - want;
                // Change one step at a time, not more often than each 0.7 s.
                if notch != self.st.notch && self.auto_t > 0.7 {
                    let next = if notch < self.st.notch { self.st.notch - 1 } else { self.st.notch + 1 };
                    self.set_notch(next.min(NOTCH_N - 1));
                    self.auto_t = 0.0;
                }
                if kmh < 0.4 {
                    self.auto = AutoPhase::Dwell;
                    self.arrived = true;
                    self.opened = false;
                    self.auto_t = 0.0;
                    self.set_notch(NOTCH_N);
                }
            }
            AutoPhase::Idle => {}
        }
    }

    /// The compressor cycles as on a real unit: about 35 s of pumping every two
    /// minutes.
    fn compressor_step(&mut self, dt: f64) {
        let want = match self.controls.comp {
            CompMode::On => true,
            CompMode::Off => false,
            CompMode::Auto => {
                self.comp_timer -= dt;
                if self.comp_timer <= 0.0 {
                    self.comp_pumping = !self.comp_pumping;
                    self.comp_timer = if self.comp_pumping {
                        self.rng.range(28.0, 44.0) as f64
                    } else {
                        self.rng.range(95.0, 180.0) as f64
                    };
                }
                self.comp_pumping
            }
        };
        self.engine.set_compressor(want);
    }

    fn block(&mut self) {
        let dt = BLOCK as f64 / self.fs as f64;
        self.auto_step(dt);
        if let Some(n) = self.pending_notch
            && !self.doors_open
            && !self.engine.door_busy()
        {
            self.set_notch(n);
        }
        if self.supply_t > 0.0 {
            self.supply_t -= dt;
            if self.supply_t <= 0.0 {
                self.ac = self.supply_to;
                self.eff = self.preset.on_supply(self.ac);
                self.engine.apply_preset(&self.eff);
                self.engine.set_line(self.ac);
            }
        }
        self.compressor_step(dt);
        self.st.regen_off = self.controls.regen_off;
        traction::step(&self.eff, &mut self.st, dt);
        self.engine.control(&self.eff, &self.st, dt as f32, &self.controls.scenery, &self.controls.mix);
        self.engine.render(&mut self.buf, &self.controls.mix);
        if !self.controls.power {
            self.buf.fill(0.0);
        }
        self.at = 0;
    }

    /// Fills `out` with stereo frames (interleaved).
    pub fn process(&mut self, out: &mut [f32]) {
        for frame in out.as_chunks_mut::<2>().0 {
            if self.at >= BLOCK {
                self.block();
            }
            frame[0] = self.buf[self.at * 2];
            frame[1] = self.buf[self.at * 2 + 1];
            self.at += 1;
        }
    }
}
