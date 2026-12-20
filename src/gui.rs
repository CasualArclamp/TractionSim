//! Stub, replaced by the real window.
use crate::presets::Preset;
#[derive(Default)]
pub struct Options { pub preset: Option<String>, pub mute: bool, pub auto: bool, pub shot: Option<std::path::PathBuf>, pub after: f32 }
pub fn run(_l: Vec<Preset>, _s: String, _o: Options) -> eframe::Result { Ok(()) }
