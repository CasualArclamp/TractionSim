//! TractionSim as a library: the sound model, the simulator core and the window.
//!
//! The desktop program (`main.rs`) and the Android app (`apps/tractionsim-android`)
//! both start the window from here.

pub mod audio;
pub mod comp;
pub mod dsp;
pub mod engine;
pub mod gui;
pub mod presets;
pub mod pwm;
pub mod render;
pub mod sim;
pub mod spectro;
pub mod traction;
