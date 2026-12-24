# TractionSim on Android

The Android app has the same sound engine and the same window code as the desktop program.
It runs in a native activity. There is no Java code.

![The Android app](android.png)

## Install

1. Copy `TractionSim-<version>-<stamp>.apk` to the phone.
2. Open the file on the phone.
3. Permit the installation from this source, if Android asks.

The app needs Android 8 or later and an arm64 phone. The APK has the debug signature of the build PC.

## The screen

The app uses the landscape direction only.

- Left: the master controller, from `P4` at the top to `EB` at the bottom.
- Top: the train list, the pulse mode, `Auto run`, the door control and `MENU`.
- Centre: the speed dial, the pulse oscilloscope, the spectrum and the waterfall.
- Bottom: the position line.

`MENU` opens a sheet at the right. The sheet has the effort bars, `POWER`, `Regen`, `Compressor`, the mixer, the listener controls and the drive editor.

`Record WAV` writes to `Android/data/com.casualarclamp.tractionsim/files/recordings`.

The sound and the simulation stop when the app is not on the screen.

## Build

Run `scripts\build-android.ps1`. The script writes the APK to `exe\`.

The script needs these tools:

- A JDK 17, the Android SDK (platform 35, build-tools, NDK 27) and Gradle 8.9. The script looks in `JAVA_HOME`, `ANDROID_HOME`, `PATH` and `C:\Android`.
- The Rust targets: `rustup target add aarch64-linux-android x86_64-linux-android`.
- `cargo-ndk`: `cargo install cargo-ndk`.

`scripts\build-android.ps1 -Emulator` adds the x86_64 library for the emulator on a PC.

## Tests

I tested the app in the Android emulator (Android 15, x86_64): the layout, the lever, the train list, the menu sheet, and the stop in the background. It is not tested on a real phone, and the sound is not checked on Android.

One fault is known. If Android destroys the activity while the app runs, the app can stop with a "not responding" message. It occurred one time, when the app started in the same second as its installation. The manifest now tells Android not to restart the activity for configuration changes.

## Check on a desktop

`tractionsim --touch` opens the phone layout in a window of phone size.

## Structure

- `src/lib.rs`: the library with the sound model and the window.
- `apps/tractionsim-android/src/lib.rs`: the start function for Android.
- `apps/tractionsim-android/android/`: the Gradle project.
