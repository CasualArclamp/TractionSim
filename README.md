# TractionSim

[![release](https://img.shields.io/github/v/release/CasualArclamp/TractionSim?logo=github&label=release)](https://github.com/CasualArclamp/TractionSim/releases/latest) [![downloads](https://img.shields.io/github/downloads/CasualArclamp/TractionSim/total?logo=github&label=downloads)](https://github.com/CasualArclamp/TractionSim/releases)

TractionSim is a sound simulator for electric train traction drives. You drive a train with a
master controller and you hear the inverter, the motors, the gears, the wheels and the brakes.

It is a stand-alone Windows program, written in Rust. It also has an Android app. It replaces the web "GTO Traction Sound
Simulator" and has a more physical sound model.

![The TractionSim window](docs/window.png)

## What it does

- It calculates the three-phase PWM waveform of the inverter for each sample.
- It has 17 trains, for example the London Underground S7 Stock and the Class 345.
- The Class 700 has two supplies: 25 kV AC and 750 V DC, with a different sound on each.
- It has three listener positions: saloon, cab and platform.
- It has open-air and tunnel sections, rail joints, points and curves.
- It shows the carrier plan, the inverter pulses, a live spectrum and a waterfall.
- It has a full drive editor and a WAV recorder.

## Use

1. Download `tractionsim.exe` from the [latest release](https://github.com/CasualArclamp/TractionSim/releases/latest).
2. Start `tractionsim.exe`.
3. Select a train in the top row.
4. Push `Up` and `Down` to move the master controller, or select `Auto run`.

To build the program from the source, run `scripts\build-portable.ps1`. The script writes `exe\tractionsim.exe`.

## More information

- [docs/USAGE.md](docs/USAGE.md): the window, the keys and the command line.
- [docs/MODEL.md](docs/MODEL.md): the sound model.
- [docs/ANDROID.md](docs/ANDROID.md): the Android app.
- [docs/MEASUREMENTS.md](docs/MEASUREMENTS.md): the recordings and the measured values.

## Licence

GPL-3.0-or-later. The vehicle model and the train data come from the web simulator.
