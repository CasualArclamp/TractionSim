# Recordings and measured values

The recordings are not in the repository. They are in `samples\`, which git ignores.

## London Underground S7 Stock

Three recordings gave the values of the `lus7` train.

### Inductor recording (YouTube `QcT0AQnXwJM`)

An inductor near the drive hears the motor current. This recording shows the pulse plan.

| f1 | Mode | Evidence |
| --- | --- | --- |
| 0 to 48 Hz | Randomised PWM near 1008 Hz | Haze at 900 to 1100 Hz (weak) and 1700 to 2300 Hz (strong) |
| 48 to 67 Hz | 15-pulse | Lines at 11, 13, 17, 19 times f1; a bright pair at 29 and 31 |
| 67 to 79 Hz | 9-pulse | Lines at 5, 7, 11, 13, 17, 19; a bright line at 37 |
| 79 to about 86 Hz | A short low-pulse step | The line at 11 goes away |
| above 86 Hz | One-pulse | Only 5, 7, 11, 13, 17, 19 |

The web simulator had 21-pulse at the lock. That was not correct. The measured lines at 29 and
31 times f1 are the second carrier group of 15-pulse.

The 2 kHz haze is stronger than the 1 kHz haze because `M` is small at the start. The waveform
model gives this balance with no trim.

Fixed tones at 600, 1200, 1800 and 2400 Hz are in the inductor recording only.

### Sound near the motor

- A chirp from 400 Hz to 1900 Hz in 2.3 s at each start.
- The brightest tone is at 21 times f1 (416 Hz to 1012 Hz in 4 s). The model uses 63 rotor slots
  with 3 pole pairs for this tone.
- Sidebands at 2 * f1 distance: -7 dB (+2), -14 dB (-4), -4 to -10 dB (-6), -9 dB (-8).
- Fixed tones at 232, 1560, 1850 and 3010 Hz at standstill.

### Binaural recording in the saloon

- Third-octave levels at cruise fall 3 dB for each octave to 1 kHz, then faster.
- The level at 1 kHz is 14 dB below the level at 63 Hz. At 4 kHz it is 24 dB below.
- At a stop, the ventilation is only 7 dB below the cruise level at low frequencies.
- The left to right correlation is 0.76 to 0.89. The model gives 0.80.
- Speed-related tones at 1200 to 1350 Hz at cruise, about 20 Hz for each km/h. The model uses a
  26-tooth pinion for this tone.

## Queensland Rail

| Train | Recording | Measured carrier | Preset |
| --- | --- | --- | --- |
| IMU100 / SMU200 | `WMaqreDDyoI` | 400 Hz, flat, groups at 800, 1200, 1600 Hz | 400 Hz |
| IMU120-160 / SMU220-260 | `IKj_sotr9FE` | 550 Hz | 551 Hz |

## Not measured again

The other trains keep the values of the web simulator. The NGR700 and Toronto Rocket inductor
recordings are in `samples\`, but this work did not analyse them.

## Sources

- No S Stock recording with a free licence exists. The Soundsnap S Stock files need a paid account.
- Wikimedia Commons has 1995 and 1996 Stock files (CC BY 4.0).
- The Internet Archive has a Central Line 1992 Stock recording (public domain).
