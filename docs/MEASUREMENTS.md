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
- A fixed tone at 232 Hz at standstill.

### Friction brake (three stops in the same recording)

The squeal is a set of fixed tones. They do not change with speed, and they are the same at
each stop to 1 %.

| Tone | Level |
| --- | --- |
| 1815 Hz | The strongest |
| 3045 Hz | Strong |
| 3560 Hz | Strong |
| 1565 Hz | Middle |
| 2260 Hz, 2740 Hz | Weak; 2740 Hz falls from 2780 Hz to 2680 Hz |
| 4520 Hz, 5000 Hz | Weak |

- The squeal starts 3 to 4 s before the stop and stops at the stop.
- In the last 0.8 s the tones jump in pitch by some percent.
- The squeal level (1.4 to 4 kHz) is 2.6 dB below the dither haze of a start.
- No squeal occurs at a start.
- An earlier version used 1560, 1850 and 3010 Hz as fixed tones at standstill. That was not
  correct: they are squeal tones of other trains in the station.

The tones are clean. Their level and pitch drift slowly (pitch about 0.5 %). The tones do not
start together: the first starts about 4 s before the stop, the others in the next 1.5 s. Some
tones start high and fall to their pitch in 0.3 s.

The inverter haze stops 3 to 5 s before the stop, when the friction brake replaces the electric
brake. The S7 data now has a brake blend from 15 to 10 km/h for this.

With clean tones only, the squeal sounded like moving carriers. The model now adds a part of
narrow-band noise to each tone. At the default setting the model has a pitch motion of 0.42 to
0.58 % and a level motion of 5 to 7 dB. The recording has 0.44 to 0.95 % and 4 to 10 dB.

### Air (same recording)

| Event | Measured |
| --- | --- |
| Brake apply | Almost no hiss: less than -24 dB relative to the haze at 5 to 9 kHz |
| Brake release, burst | 0.2 s, energy at 4 to 6.3 kHz (+20 to +24 dB above the background), -13.9 dB relative to the haze |
| Brake release, jet | A dip after the burst, then a jet that rises in 0.5 s and falls slowly for 1.5 s or more, -16.6 dB |

### The last moment of a stop (same recording)

Two stops gave the same values.

| Event | Measured |
| --- | --- |
| Squeal chirp | 0.15 to 0.4 s, one clean tone at 1.9 to 2.95 kHz with harmonics 2 and 3; sometimes the pitch rises 8 % at the end. Level +1.5 dB relative to the haze |
| Second chirp | At one stop of three, 0.6 to 2.5 s later. Not in the model |
| Burst of air | Starts 0.25 s after the chirp, 0.2 s, energy at 2 to 5 kHz. -9.8 dB relative to the haze, the same at the two stops |
| Valve ticks | 10 to 14 ticks in the next 2 s, most in pairs 25 ms apart |

The release has no stutter. The release occurs 2.8 s before the train moves.

A noise of 2.5 s occurs 3 to 5 s after each stop, from 300 Hz to 5 kHz. It is probably the
doors. Doors are not in the model.

The other 10 trains use the S7 brake and air data. Their squeal tones have a pitch change of
-15 % to +8 %, so that the trains are not the same. No recording supports those values.

![A stop of the S7: recording (top) and model (bottom)](s7-stop.png)

### Door chimes

| Train | Before the doors close | When the doors open |
| --- | --- | --- |
| 1992 Tube Stock | 2790 Hz, beeps each 52 ms, 2.3 s | No recording |
| 1995 Tube Stock | 2230 Hz, beeps each 100 ms, 2.9 s | 1944 + 3242 Hz for 0.5 s, then 2722 + 554 Hz for 0.5 s |
| 1996 Tube Stock | 2290 Hz, beeps each 140 ms, 1.8 s | 1994 + 699 Hz for 0.55 s, then 3996 Hz for 0.6 s |
| S7 Stock | 3016 Hz with 4520 Hz, 1.8 s | No chime found |

The beep rhythm of the S7 and the beep lengths are not exact: the recordings have much other
sound at those times. The other trains have no recording of the doors, so they have no chime.

On the S7, the doors open 5 s after the stop (2.5 s of noise) and close in about 2 s, with a
thump at the end.

### Level beats

The inductor recordings have level beats on the haze and on the tones. A coil hears one place of
the motor, and the poles go past it. A person does not hear these beats.

The model had a beat at f1 on all trains with tones. The cause was a sum of two views of the
ripple: the view of one phase, and the view that turns with the motor field. Their tones are f1
apart. The model now uses only the view that turns with the field.

| Train (inverter only, power step 2) | Old beat depth | New beat depth |
| --- | --- | --- |
| 1992 Tube Stock | 0.04 | 0.02 |
| IMU 100 | 0.69 | 0.04 |
| NGR 700 | 0.97 | 0.01 |
| Generic GTO | 0.99 | 0.01 |
| 1992 Tube Stock, 0 to 25 Hz f1 only | 0.6 | 0.01 |

The depth is the median of the 2 to 30 Hz level change in windows of 2 s.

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

## Queensland Rail NGR700 (YouTube `WHIkpnqQOsw`)

| f1 | Mode | Evidence |
| --- | --- | --- |
| 0 to 50 Hz | Asynchronous, 500 Hz | Groups at each 500 Hz; the 1000 Hz group is the strongest |
| 50 to 53 Hz | 21-pulse (not sure) | A short step; lines at 41 and 43 times f1 |
| 53 to 58.5 Hz | 15-pulse | Lines at 11, 13, 17, 19, 29, 31, 41, 43, 47 |
| 58.5 to 64.5 Hz | 9-pulse | Lines at 5, 7, 11, 13, 17, 19, 23, 25, 29, 31 |
| 64.5 to 69 Hz | A low-pulse step, 3-pulse in the model | Lines at 11, 13 and 17 are the strongest |
| above 69 Hz | One-pulse | The line at 5 times f1 is the strongest |

The web simulator had all these steps at half the measured f1 (25 to 31.8 Hz).

The drive possibly uses optimised pulse patterns in the short steps. The model uses
sine-triangle patterns, so the line levels in these steps are not exact.

## Toronto Rocket (YouTube `LE-qm1HE2go` and `KOgRgYGdis4`)

The two recordings agree.

| f1 | Mode | Evidence |
| --- | --- | --- |
| 0 to 46 Hz | Asynchronous, 970 Hz | Groups at 970, 1940, 2910, 3880 Hz and up |
| 46 to 50 Hz | 15-pulse | Lines at 11, 13, 17, 19, 29, 31 |
| 50 to 59 Hz | 9-pulse (not sure) | Lines at 13 and 19 are the strongest |
| 59 to 70 Hz | A low-pulse step, 5-pulse in the model | Lines at 5, 13, 19, 25 |
| above 70 Hz | One-pulse | Lines at 5, 7, 11, 13, 17, 19 only |

The web simulator had a 2909 Hz carrier. That value is the third carrier group. The carrier is
970 Hz. The drive goes back to 970 Hz at about the same f1 when the train brakes.

Fixed tones at 180, 360, 1800 and 2160 Hz are in the inductor recordings. The model does not
use them, because no sound recording of this train was available.

## Not measured again

The 1992, 1995 and 1996 Tube Stock and the three generic trains keep the values of the web
simulator.

## Sources

- No S Stock recording with a free licence exists. The Soundsnap S Stock files need a paid account.
- Wikimedia Commons has 1995 and 1996 Stock files (CC BY 4.0).
- The Internet Archive has a Central Line 1992 Stock recording (public domain).

## S7 door chime: ding dong, ding dong

Source: the binaural saloon recording, doors open at 506 s.

- The chime has two pairs of notes. Each pair is a high note, then a low note.
- High note: 656 Hz. Low note: 548 Hz. The interval is a minor third.
- Each note has many harmonics. A second recording (`s_stock_doors_opening`, from a platform, about 40 notes) gives the levels.
- Median levels of harmonics 1 to 8: 0, -4, -7, -8, -5, -7, -13 and -15 dB. The fundamental is the strongest.
- In the saloon recording, harmonic 5 was the strongest, but low noise hid the fundamental there.
- A note starts in about 40 ms. The model uses a soft start of 20 ms and a soft end of 60 ms.
- Times from the start of the door noise: 0.3 s, 0.75 s, 1.8 s and 2.3 s.
- Note lengths: about 0.4 s, 0.8 s, 0.5 s and 0.95 s.

The preset item `doors.harm` holds the levels of harmonics 1 to 8.
A note of 0 Hz in `doors.open` is a pause.

## Saloon noise at speed

Source: the binaural saloon recording at 250 s and 300 s. Model: S7, 97 km/h.
The levels are relative to the band 100 to 400 Hz.

| Band Hz | Recording dB | Model, open air dB | Model, tunnel dB |
| --- | --- | --- | --- |
| 400 to 1000 | -5.2 to -5.8 | -7.9 | -7.8 |
| 1000 to 2000 | -13.2 to -14.7 | -12.3 | -13.0 |
| 2000 to 4000 | -17.4 | -18.5 | -17.8 |
| 4000 to 8000 | -28.8 to -29.3 | -26.8 | -25.5 |
| 8000 to 11000 | -34.4 to -35.7 | -38.8 | -36.5 |

The wind part in the saloon is 12 dB lower than before.
The top of the rolling noise in the saloon is at 2000 Hz, not 4000 Hz.

### Saloon level at speed

The rolling noise in the saloon and in the cab is 13 dB lower at the mixer input than at first.
The output compressor (ratio 3.4) decreases this difference to about 4 dB at the output.
The tunnel adds about 1 dB in the saloon.
This level is a choice by ear. In the recording, the noise at speed is about 21 dB above the haze of a start.

## Queensland Rail door sounds

Sources: five YouTube recordings in `samples\qr_doors_*` (a compilation with 15 train types, NGR 738, SMU 220 inside, SMU 222 outside, EMU).

| Train | Notes before the announcement | Close beeps |
| --- | --- | --- |
| IMU 100 | 680 Hz, 0.6 s | 2924 Hz, period 500 ms, about 5 s |
| SMU 200 | 891 Hz, then 750 Hz | 2889 Hz, period 510 ms |
| IMU 120 / SMU 220 | 797 Hz for 0.15 s, then 668 Hz for 0.65 s | 2924 to 2990 Hz, period 500 to 515 ms, about 5 s |
| NGR 700 | 809 Hz for 0.17 s, then 668 Hz for 0.63 s | 3709 Hz, period about 200 ms, 4.4 s |

- The beep length is not exact: 90 to 250 ms for the older trains, about 100 ms for the NGR.
- The older trains have air-operated doors: a hiss starts with the door motion (SMU 220).
- The model has no voice. The real trains say "Doors closing, please stand clear" between the notes and the beeps; the model has a pause of 0.5 s there.
- The harmonics of the notes are an estimate. No recording gave a door open chime for these trains.

The preset item `doors.intro` holds the notes before the beeps.
