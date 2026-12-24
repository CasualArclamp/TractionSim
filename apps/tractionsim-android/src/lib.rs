//! TractionSim as an Android app: the window code of the desktop program in its
//! phone layout, started from a `NativeActivity`. There is no Java code.
//!
//! Recordings go to the folder of the app on shared storage
//! (`Android/data/com.casualarclamp.tractionsim/files/recordings`).
//! Built by `scripts/build-android.ps1`. (Method from DecAero's Android app.)
#![cfg(target_os = "android")]

use tractionsim::gui::{self, AndroidApp};
use tractionsim::presets;

/// Send what the program prints (`eprintln!`) to the Android log, where
/// `adb logcat -s TractionSim` shows it. The stderr of a native program goes nowhere.
fn log_to_logcat() {
    use std::io::{BufRead, BufReader};
    use std::os::fd::FromRawFd;
    unsafe extern "C" {
        fn __android_log_write(prio: i32, tag: *const u8, text: *const u8) -> i32;
    }
    let mut ends = [0i32; 2];
    // SAFETY: plain POSIX calls on descriptors that this function owns. A pipe is
    // made and put in the place of stdout and stderr.
    unsafe {
        if libc::pipe(ends.as_mut_ptr()) != 0 {
            return;
        }
        libc::dup2(ends[1], libc::STDOUT_FILENO);
        libc::dup2(ends[1], libc::STDERR_FILENO);
        libc::close(ends[1]);
    }
    // SAFETY: `ends[0]` is the open read end of the pipe, and nothing else has it.
    let pipe = unsafe { std::fs::File::from_raw_fd(ends[0]) };
    let _ = std::thread::Builder::new().name("log".into()).spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            let mut text = line.into_bytes();
            text.retain(|b| *b != 0);
            text.push(0);
            // SAFETY: the two strings end in a zero byte. 4 is ANDROID_LOG_INFO.
            unsafe { __android_log_write(4, c"TractionSim".as_ptr().cast(), text.as_ptr()) };
        }
    });
}

/// Where android-activity starts a native program.
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    log_to_logcat();
    let data_dir = app.external_data_path().or_else(|| app.internal_data_path());
    eprintln!("TractionSim {} data {data_dir:?}", env!("CARGO_PKG_VERSION"));
    let (list, source) = presets::load();
    let options = gui::Options { touch: true, data_dir, android_app: Some(app), ..Default::default() };
    if let Err(e) = gui::run(list, source, options) {
        eprintln!("TractionSim stopped: {e}");
    }
}
