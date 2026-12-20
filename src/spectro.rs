//! Live spectrum and waterfall of the output sound.
//!
//! The waterfall picture has one texel for one physical pixel. Where several FFT bins
//! fall in one pixel column the strongest bin wins, so narrow tones do not alias away.

use eframe::egui::Color32;
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::collections::VecDeque;
use std::sync::Arc;

pub const NFFT: usize = 8192;
/// Waterfall rows in one second.
pub const ROWS_PER_S: f32 = 30.0;
const HISTORY: usize = 720;

/// The DecSAT waterfall colours (inferno). (From DecSAT `waterfall.rs`.)
pub fn palette() -> Vec<Color32> {
    const STOPS: [(f32, [u8; 3]); 6] =
        [(0.0, [0, 0, 4]), (0.2, [40, 11, 84]), (0.4, [101, 21, 110]), (0.6, [159, 42, 99]), (0.8, [237, 105, 37]), (1.0, [252, 255, 164])];
    (0..256)
        .map(|i| {
            let t = i as f32 / 255.0;
            let k = STOPS.windows(2).position(|w| t <= w[1].0).unwrap_or(STOPS.len() - 2);
            let ((t0, c0), (t1, c1)) = (STOPS[k], STOPS[k + 1]);
            let f = (t - t0) / (t1 - t0);
            let mix = |a: u8, b: u8| (f32::from(a) + f * (f32::from(b) - f32::from(a))).round() as u8;
            Color32::from_rgb(mix(c0[0], c1[0]), mix(c0[1], c1[1]), mix(c0[2], c1[2]))
        })
        .collect()
}

pub struct Analyser {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    ring: VecDeque<f32>,
    pending: f32,
    buf: Vec<Complex32>,
    /// Newest spectrum, dB, bins 0..NFFT/2.
    pub now: Vec<f32>,
    /// Older rows first.
    pub rows: VecDeque<Vec<f32>>,
    /// Counts rows since the start, so the window knows when to draw again.
    pub serial: u64,
    pub rate: f32,
}

impl Analyser {
    pub fn new(rate: f32) -> Self {
        let window = (0..NFFT).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / NFFT as f32).cos()).collect();
        Self {
            fft: FftPlanner::new().plan_fft_forward(NFFT),
            window,
            ring: VecDeque::from(vec![0.0; NFFT]),
            pending: 0.0,
            buf: vec![Complex32::default(); NFFT],
            now: vec![-140.0; NFFT / 2],
            rows: VecDeque::new(),
            serial: 0,
            rate,
        }
    }

    /// Takes new output samples and makes the rows that are due.
    pub fn feed(&mut self, samples: impl Iterator<Item = f32>) {
        let hop = self.rate / ROWS_PER_S;
        for s in samples {
            self.ring.pop_front();
            self.ring.push_back(s);
            self.pending += 1.0;
            if self.pending >= hop {
                self.pending -= hop;
                self.row();
            }
        }
    }

    fn row(&mut self) {
        for ((b, s), w) in self.buf.iter_mut().zip(self.ring.iter()).zip(&self.window) {
            *b = Complex32::new(s * w, 0.0);
        }
        self.fft.process(&mut self.buf);
        // 0 dB = a full-scale sine.
        let k = 4.0 / NFFT as f32;
        let row: Vec<f32> = self.buf[..NFFT / 2].iter().map(|c| 20.0 * (c.norm() * k + 1e-9).log10()).collect();
        for (a, b) in self.now.iter_mut().zip(&row) {
            *a += (b - *a) * 0.45;
        }
        self.rows.push_back(row);
        if self.rows.len() > HISTORY {
            self.rows.pop_front();
        }
        self.serial += 1;
    }

    pub fn bin_hz(&self) -> f32 {
        self.rate / NFFT as f32
    }

    /// One value for each of `cols` pixel columns from 0 Hz to `max_hz`.
    pub fn columns(&self, row: &[f32], cols: usize, max_hz: f32, out: &mut Vec<f32>) {
        out.clear();
        let per = max_hz / self.bin_hz() / cols.max(1) as f32;
        let top = row.len() - 1;
        for c in 0..cols {
            let (a, b) = (c as f32 * per, (c + 1) as f32 * per);
            let v = if per >= 1.0 {
                let (i0, i1) = ((a as usize).min(top), (b.ceil() as usize).clamp(1, top + 1));
                row[i0..i1.max(i0 + 1)].iter().copied().fold(-200.0, f32::max)
            } else {
                let x = (a + b) * 0.5;
                let i = (x as usize).min(top - 1);
                row[i] + (row[i + 1] - row[i]) * (x - i as f32)
            };
            out.push(v);
        }
    }
}
