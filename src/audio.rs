//! Sound card output. The callback owns the simulator core and runs it; the window
//! sends commands and reads a snapshot. (Stream set-up as in QSB's `player.rs`.)

use crate::presets::Preset;
use crate::sim::{Cmd, Controls, Core, Snapshot};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};

pub struct Shared {
    pub cmds: Mutex<Vec<Cmd>>,
    pub controls: Mutex<Controls>,
    pub snap: Mutex<Option<Snapshot>>,
    /// Output samples (mono) for the spectrum and the waterfall.
    pub scope: Mutex<VecDeque<f32>>,
    /// Where recorded frames go while a recording runs.
    pub rec: Mutex<Option<SyncSender<Vec<f32>>>>,
    pub rate: AtomicU32,
    /// Silence at the sound card only. The scope and the recorder still get the sound.
    pub mute: AtomicBool,
    /// The window adds one for each frame that it draws.
    pub frames: AtomicU32,
    /// Stop the simulator and the sound when the window does not draw (a phone app in
    /// the background).
    pub follow_window: AtomicBool,
}

impl Shared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            cmds: Mutex::new(Vec::new()),
            controls: Mutex::new(Controls::default()),
            snap: Mutex::new(None),
            scope: Mutex::new(VecDeque::new()),
            rec: Mutex::new(None),
            rate: AtomicU32::new(48_000),
            mute: AtomicBool::new(false),
            frames: AtomicU32::new(0),
            follow_window: AtomicBool::new(false),
        })
    }
    pub fn send(&self, c: Cmd) {
        self.cmds.lock().unwrap().push(c);
    }
}

pub struct Output {
    /// Kept alive: dropping the stream stops the sound.
    _stream: cpal::Stream,
}

impl Output {
    pub fn start(shared: Arc<Shared>, preset: Preset) -> Result<Self, String> {
        let device = cpal::default_host().default_output_device().ok_or("no sound output device")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let (rate, channels, format) = (config.sample_rate(), config.channels() as usize, config.sample_format());
        shared.rate.store(rate, Ordering::Relaxed);
        let config: cpal::StreamConfig = config.into();
        let err = |e| eprintln!("audio output: {e}");
        let core = Core::new(rate as f32, preset);
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_output_stream(config, callback::<f32>(shared, core, channels), err, None),
            cpal::SampleFormat::I16 => device.build_output_stream(config, callback::<i16>(shared, core, channels), err, None),
            cpal::SampleFormat::U16 => device.build_output_stream(config, callback::<u16>(shared, core, channels), err, None),
            f => return Err(format!("sound device format {f} is not handled")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self { _stream: stream })
    }
}

fn callback<T>(shared: Arc<Shared>, mut core: Core, channels: usize) -> impl FnMut(&mut [T], &cpal::OutputCallbackInfo) + Send + 'static
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let mut buf: Vec<f32> = Vec::new();
    let (mut seen, mut idle) = (0u32, 0usize);
    move |data: &mut [T], _| {
        // No clock here: count the sound frames since the window last drew.
        let now = shared.frames.load(Ordering::Relaxed);
        if now != seen {
            seen = now;
            idle = 0;
        } else {
            idle = idle.saturating_add(data.len() / channels.max(1));
        }
        if shared.follow_window.load(Ordering::Relaxed) && idle > shared.rate.load(Ordering::Relaxed) as usize / 2 {
            for o in data.iter_mut() {
                *o = T::from_sample(0.0f32);
            }
            return;
        }
        // Never wait in the callback: take what is free, leave the rest for the next call.
        if let Ok(mut q) = shared.cmds.try_lock() {
            for c in q.drain(..) {
                core.command(c);
            }
        }
        if let Ok(c) = shared.controls.try_lock() {
            core.controls = *c;
        }
        let frames = data.len() / channels.max(1);
        buf.resize(frames * 2, 0.0);
        core.process(&mut buf);
        let g = if shared.mute.load(Ordering::Relaxed) { 0.0 } else { 1.0 };
        for (out, f) in data.chunks_mut(channels.max(1)).zip(buf.chunks_exact(2)) {
            let f = [f[0] * g, f[1] * g];
            match out.len() {
                1 => out[0] = T::from_sample((f[0] + f[1]) * 0.5),
                _ => {
                    out[0] = T::from_sample(f[0]);
                    out[1] = T::from_sample(f[1]);
                    for o in &mut out[2..] {
                        *o = T::from_sample(0.0);
                    }
                }
            }
        }
        if let Ok(mut s) = shared.snap.try_lock() {
            *s = Some(core.snapshot());
        }
        if let Ok(mut sc) = shared.scope.try_lock() {
            sc.extend(buf.as_chunks::<2>().0.iter().map(|f| (f[0] + f[1]) * 0.5));
            let extra = sc.len().saturating_sub(1 << 16);
            sc.drain(..extra);
        }
        if let Ok(r) = shared.rec.try_lock()
            && let Some(tx) = r.as_ref()
        {
            let _ = tx.try_send(buf.clone());
        }
    }
}
