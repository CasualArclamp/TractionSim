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

## Check of the pulse mode change points and the timing (2026-12-20)

Method: track the fundamental f1 in each inductor recording, and read the strongest lines as multiples of f1.
An N-pulse mode has lines at N ± 2, N ± 4 and 2N ± 1 times f1. A fixed carrier has lines at fc ± 2 f1 and 2 fc ± f1.

### Change points (f1, Hz)

| Train | Recording | Model before | Model now |
| --- | --- | --- | --- |
| S7 | random to 48-50, 15-pulse to 67.5, 9-pulse to 83-85, one-pulse from 86 | 48, 67, 79, 86 | 48, 67, 83, 86 |
| IMU 100 | 400 Hz to 33, 800 Hz to 63.5, then 15-pulse to 148 (top of the recording) | 400 Hz to 25, then 15, 9, 3, one-pulse by 31.8 | as the recording |
| IMU 120 | 551 Hz to 27, 21-pulse to 38.2, 15-pulse to 54.5, short step, one-pulse from 58 | 25, 27.5, 29.5, 31.8 | 27, 38.2, 54.5, 58 |
| NGR 700 | 500 Hz to 49-50, changes at 53.5, 58-60, 64-65 and 70 | 50, 53, 58.5, 64.5, 69 | no change |
| Toronto Rocket | 970 Hz to 47, changes at 58.5-59.5 and 69.5-70 | 46, 50, 59, 70 | 47, 50, 59, 70 |

- The IMU 100 brakes with the same plan in the opposite sequence (15-pulse to about 60 Hz, 800 Hz to about 27 to 33 Hz, then 400 Hz).
- The IMU 120 uses a 9-pulse pattern for a short time in braking at 72 Hz and at 58 Hz. The model does not have this.
- The Toronto Rocket has no clear change at 50 Hz. The strongest lines only change their order there.

### Timing

The rate of f1 at a start gives the product of acceleration and gearing.

| Train | Recording, Hz/s | Model before | Change |
| --- | --- | --- | --- |
| S7 | 7.4 to f1 = 45, then 5.5, 3.4 and 2.8 | 10.7 to 80 Hz | 2 pole pairs (was 3), constant power from 29 km/h |
| IMU 100 | 5.2 to f1 = 88 | 2.75 | 3 pole pairs, gear 5.5, 0.85 m/s2, constant power from 52 km/h |
| IMU 120 | 2.9 to f1 = 72 | 2.9, less above 40 Hz | gear 6.2, 0.65 m/s2, constant power from 57 km/h |
| NGR 700 | 3.3 to f1 = 80 | 2.9, less above 40 Hz | gear 6.3, 0.7 m/s2, constant power from 61 km/h |
| Toronto Rocket | 5.5 to 5.9, then 3.8 to 4.5 | 5.8, then 4.2 | no change |

Time from f1 = 10 Hz, recording against the model now:

| Train | Point | Recording | Model |
| --- | --- | --- | --- |
| S7 | 40, 62, 86, 100 Hz | 4.0, 8, 15, 20 s | 4.2, 7.7, 13.2, 17.5 s |
| IMU 100 | 33, 63.5, 88 Hz | 4.5, 10.5, 15.5 s | 4.5, 10.5, 15.4 s |
| IMU 120 | 27, 54.5, 72.5 Hz | 5.7, 14.8, 22 s | 5.8, 15.4, 21.7 s |
| NGR 700 | 47, 70, 100 Hz | 11.2, 18.1, 30.2 s | 11.6, 19.0, 29.5 s |
| Toronto Rocket | 47, 70 Hz | 6.3, 11.4 s | 6.4, 11.5 s |

- S7: with 2 pole pairs, the cruise values in the recording (100, 108 and 114 Hz) are 64, 69 and 73 km/h. With 3 pole pairs they were only 43 to 49 km/h.
- Queensland trains: the old gearing gave an acceleration of 1 m/s2 to about 90 km/h, which is not possible. The pole pairs and gear ratios are estimates that agree with the recordings; each recording is one start, and it is possibly not a start at full power.
- New preset items: `train.baseKmh` (start of the constant-power region) and `drive.baseF1` (f1 where the modulation index is 1, for a plan with no one-pulse mode).
- No check was possible for the 1992, 1995 and 1996 Tube Stock, the generic trains and the chopper: no inductor recording.

## Brake blend of the Generic IGBT train

The Generic IGBT train keeps the electric brake to 5 km/h.
The friction brake replaces it from 5 km/h to 2 km/h (`train.blendHi` = 5, `train.blendLo` = 2).
This is a choice of the user. The other trains keep their values.

The two IMU and SMU trains (`qrimu`, `qrsmu`) have the same values from 2026-12-24, also a choice of the user. Before, their change was from 13 km/h to 5 km/h.

## 1992 Tube Stock: chopper drive (2026-12-24)

Source: `central_1992_inside.flac` (saloon, two starts and one stop).

- The train has a GTO chopper and DC motors. The preset had a three-phase inverter plan, which was wrong.
- The recording shows no carrier sidebands and no steps.
- Fixed tones that are present only with power: 340 Hz and 1020 Hz (harmonic 3), 12 dB and 10 dB above the noise. They stop at about 40 km/h.
- Fixed tone in braking: 283 Hz, 9 dB above the noise.
- Tones that are also there at a standstill (auxiliaries, not the drive): 245, 617, 719, 1198 to 1211 and 2062 Hz.
- The loud drive sound is one smooth line, the gear whine. It rises at 105 Hz/s at the start. Times from the start: 600 Hz at 5 s, 930 Hz at 9 s, 1200 Hz at 14 s, 1400 Hz at 19.5 s.

Model: chopper at 340 Hz (283 Hz in braking, new item `chopper.fcBrake`), bypass at 40 km/h, pinion 28 teeth, constant power from 30 km/h.
The model whine is at 600 Hz at 6.5 s, 900 Hz at 10 s, 1200 Hz at 14.5 s and 1400 Hz at 19 s.

- The pinion tooth count is a fit to the whine with an acceleration of 1.3 m/s2. It is not a known value.
- The model has a second harmonic of the chopper (680 Hz) that the recording does not have.
- The model whine has harmonics 2 to 4 that the recording does not show.

Fault found in the model: the chopper duty was 100 % at full power, so the chopper tone of the two chopper trains stopped 2 s after a start. The duty now follows the speed.

## London Overground: Class 378 and Class 710 (2026-12-24)

Sources in `samples\`: two inductor recordings of the Class 378, one inductor recording of the Class 345, one microphone recording of the Class 710, three door recordings.

### Class 378 (`lo378`)

- Fixed carrier of 1000 Hz. The strongest lines are 2000 Hz +/- f1 and 1000 Hz +/- 2 f1.
- The carrier stops at f1 = 45 to 46 Hz, in power and in braking.
- Then a pattern with lines at 11, 13, 17, 19, 29 and 35 times f1: the model uses 15-pulse.
- This step ends at f1 = 50 Hz in one start and at 57 Hz in a second start. The model uses 55 Hz.
- Above it the lines are 5, 7, 11, 13, 17 and 19 times f1: the model uses 3-pulse, then one-pulse from 75 Hz. The 75 Hz point is an estimate.
- Timing: f1 goes from 10 Hz to 46 Hz in 11.3 s. The model gives 11 s.
- Doors: open has 5 beeps of 2888 Hz (0.27 s on, period 0.5 s). Close has a steady tone of 1898 Hz for 5 s.

### Class 710 (`lo710`)

- The microphone recording of the Class 710 shows only the gear whine and a weak band at 1420 Hz. It does not show the pulse plan.
- The pulse plan is from the Class 345 inductor recording (same Aventra family). This is an assumption.
- Class 345: dithered carrier, a noise band from 1035 to 1180 Hz and a second band near 2250 Hz, to f1 = 62 Hz.
- Then lines at 11, 13, 17 and 19 times f1 to 78 Hz (15-pulse), lines at 5, 13 and 17 to 86 Hz (9-pulse in the model), lines at 5, 7 and 11 to 109 Hz (3-pulse), then one-pulse.
- Timing of the Class 345, recording and model: start to 62 Hz 14.5 s and 15.7 s; 62 to 88.6 Hz 9.3 s and 9 s; 88.6 to 108.8 Hz 12 s and 11 s.
- Doors: close has fast pulses of 1910 Hz, period 83 ms, for 5.4 s. No recording of the open sound.

Estimates for the two trains: gear ratio, pole pairs, base speed, pinion teeth. The brake, air and wheel sounds are the S7 sounds.

### Class 345, Elizabeth line (`el345`)

- The drive data is the Class 345 data in the Class 710 section above.
- The train runs at a steady f1 of 113 to 115 Hz three times in the recording. The model puts this at 100 km/h (gear ratio 5.4, an estimate).
- Doors, from `c345_doors_dp79OB83m3s.webm`: open has two notes, 2208 Hz then 1769 Hz, 0.25 s each, six times (3 s). Close has the fast pulses of 1910 Hz, as the Class 710.
- The length of the close sound (5.4 s) is from the Class 710 recording.

## Class 377 and Class 387 Electrostar (2026-12-24)

Sources in `samples\`: one inductor recording of each train (`c377_inductor_BRwYK2Qv9kM.webm`, `c387_inductor_lm3RdMm5pzc.webm`), three door recordings, two microphone recordings (not used yet).

### Class 377 (`c377`)

- Fixed carrier of 1000 Hz with a strong pair at 2000 Hz. At the end of the carrier, the sidebands give f1 = 45 to 46 Hz.
- Then lines at 13 and 17 times f1 (15-pulse) for about 4 s, then lines at 5 and 7 times f1 (3-pulse) from about 55 Hz.
- The change to one-pulse at 75 Hz is an estimate, as for the Class 378.
- In the recording f1 goes from 0 to 46 Hz in 29 s. The model does it in 22 s at full power.
- Doors: close has fast pulses of 2320 Hz, period 170 ms, for 6 s. Open has two beeps of 2100 Hz, 0.4 s each.

### Class 387 (`c387`)

- Fixed carrier of 1000 Hz to f1 = 47.5 Hz.
- Then lines at 11, 13, 17 and 19 times f1 (15-pulse) to 58 Hz, then lines at 5, 7, 11 and 13 times f1.
- New lines start near f1 = 90 Hz. The model changes from 3-pulse to one-pulse there. This is an estimate.
- The train runs at a steady f1 of 107 Hz. The model puts this at 130 km/h (gear ratio 3.9, an estimate).
- Timing, recording and model: start to 47.5 Hz 25 s and 24 s; 47.5 to 58 Hz 6.5 s and 5.5 s; 58 to 107 Hz 48.5 s and 48 s.
- Doors: close has beeps of 2100 Hz with a tone at 3164 Hz, period 520 ms, for 4 s. Open has two beeps of 2100 Hz.

Estimates for the two trains: gear ratio, pole pairs, base speed, pinion teeth. The brake, air and wheel sounds are the S7 sounds. The model does not have the 3164 Hz tone of the Class 387 doors.

## Class 700 Desiro City, Thameslink (`c700`, 2026-12-24)

Recordings: an inductor recording (YouTube `Lhv1WYDZtWs`), a saloon recording on the AC
section (`ZPfCPQik8_M`), a platform recording at a station where the supply changes
(`Otwi5h7JLPU`), a short AC and DC comparison (`dNdaCkw9KTk`) and three door recordings.

### Which sound is AC

The saloon recording on the AC section starts with clean tones at 1350 and 2700 Hz. The
inductor recording has the same tones, so it is an AC recording. At the changeover station a
train arrives with the clean tones, lowers its pantograph and departs with a rough band.
Thus the rough band is the DC sound.

### AC drive (inductor recording)

| f1 | Carrier |
| --- | --- |
| 0 to 27.5 Hz | 675 Hz. The strong lines are 1350 Hz +/- f1 |
| 27.5 to 44.5 Hz | It goes up in a line from 675 to 721 Hz (687 Hz at 32 Hz, 709 Hz at 40 Hz) |
| 44.5 to 100 Hz | 1000 Hz. The strong lines are 2000 Hz +/- f1 |
| above 100 Hz | 15-pulse: the strong harmonics are 13 and 17. There is no one-pulse mode |

- The same change points occur in braking: 100 Hz and about 44 Hz.
- The largest f1 in the recording is 113 Hz.
- Timing, recording and model: start to 46 Hz 22 s and 23 s; start to 100 Hz 58 s and 59 s.

### Line converter (AC)

- Inductor recording: fixed lines 100 Hz apart from 2950 to 3550 Hz, and near 3850 and 4100 Hz.
- Platform recording, pantograph up: lines 100 Hz apart from 2700 to 3300 Hz, strongest at
  3100 and 3200 Hz, and a second group from 5600 to 6000 Hz.
- Saloon recording: a steady band at 1600 to 1640 Hz.

The model has these tones: 1600, 1650, 2700 to 3300 and 5700 to 6000 Hz.

### DC drive (platform recordings)

- The carrier is swept. The band of the second carrier group goes from 2250 to 2625 Hz as a
  rising sawtooth, with a period of 0.15 s (6.7 sweeps each second).
- Thus the carrier goes from about 1125 to 1310 Hz.
- The band moves up with speed: its centre is about 2385 Hz at a start and 2900 Hz at speed.
- Model: carrier centre 1190 Hz at 0 Hz to 1390 Hz at 46 Hz, depth 7.5 %, 6.7 sweeps each second.

### Doors

- Close: a tone of 1898 Hz with harmonics at 3797 and 5695 Hz for about 5 s. Its level goes
  up and down 6.7 times each second.
- Open: three beeps of 1500 Hz and 3000 Hz, each about 0.6 s long, one each second.

### Estimates and limits

- Gear ratio 3.3, pole pairs, base speed and acceleration are estimates from the timing.
- No recording shows the DC drive above f1 = 46 Hz. The model uses the AC plan there.
- The times of the pantograph and breaker sounds are estimates.
- The band at 1600 Hz can be the auxiliary converter and not the line converter. The model
  plays it on AC only.
- The brake, air and wheel sounds are the S7 sounds.

## Compressor (2026-12-24)

The saloon recordings have no clear compressor section. Two recordings of trains at a stand
gave the data.

### Class 321 (YouTube `r9NK1xrPA5A`): the fast machine

- Run time 31.5 s. The speed reaches its steady value in about 2 s and goes a little past it.
- Lines 20 Hz apart (40, 60, 80, 100 Hz). In the range 100 to 2500 Hz the strong lines are 60 Hz apart.
- Third-octave levels: the strongest bands are 80 to 100 Hz, 200 Hz and 500 to 630 Hz.
- The machine stops in less than 1 s.

### Class 315 (YouTube `Pa5DU804PwQ`): the slow machine

- Run time 45 s.
- 3.69 bursts each second. The level change is deep (0.77 of the mean level).
- Each burst is about 0.1 s long. The bands at 200 and 250 Hz have most of the energy.
- A motor tone goes up to 840 Hz at the start and stays at 800 Hz.

### Use in the model

- Slow machine: 1992, 1996 and 1995 Tube Stock, IMU and SMU trains, Generic GTO and the
  thyristor chopper train.
- Fast machine: all other trains.
- The level of the new compressor is equal to the old level within 2 dB.
- The recordings of the Class 345, the 1992 Stock and the 1960 Stock (`Ut8GkuTz-JI`,
  `AX_b9qLwqqw`, `u_pWOHGuYVc`) show no clear compressor pattern, and I did not use them.

## Acceleration: second check against the inductor recordings (2026-12-24)

Method: a tracker follows f1 through each inductor recording and finds each run from a low
speed. A fit of the vehicle model to the times at each 5 Hz step gives the acceleration and
the base speed of the run.

### Results

- A third region (effort in proportion to 1/speed squared) does not make the fit better on
  one train. The recordings give no sign of it, and the model does not have it.
- S7, 12 runs: the acceleration is 0.70 to 1.47 m/s2, but acceleration times base speed is
  almost constant (28 to 38). The Class 378 shows the same on 2 runs (29.2 and 29.4).
- Thus a lower notch or a heavy train decreases the effort and not the power. The model
  multiplied the two by the notch before. Now the notch limits only the effort.
- The old taper decreased the effort by 40 % at 90 % of the line speed. The S7 runs to
  89 km/h show no decrease, so the taper now acts only in the last few km/h.

### Values

| Train | Before (m/s2, km/h) | Now | Fit error, rms |
| --- | --- | --- | --- |
| S7 | 1.30, 29 | 1.30, 24 | 0.1 s (2 runs at full power) |
| Class 378 | 0.90, 38 | 0.95, 31 | 0.5 s |
| Class 387 | 0.75, 58 | 0.75, 54 | 0.4 s |
| Class 700 | 0.85, 90 | 0.85, 85 | time to 98.5 Hz: 56 s and 54 s |
| IMU 100 | 0.85, 52 | 0.88, 52 | 0.2 s |
| IMU 120 | 0.65, 57 | 0.69, 57 | 0.35 s |
| NGR 700 | 0.70, 61 | 0.76, 61 | 0.15 s |
| Toronto Rocket | 1.10, 30 | 1.10, 28 | 0.1 s |

Time from f1 = 15 Hz for the S7, recording and model:

| Run | 40 Hz | 60 Hz | 80 Hz | 100 Hz | 120 Hz | 140 Hz |
| --- | --- | --- | --- | --- | --- | --- |
| Full power (P4) | 3.5, 3.5 s | 7.0, 7.2 s | 12.2, 12.5 s | 20.2, 19.5 s | | |
| Less effort (P3) | 5.2, 4.7 s | 9.2, 8.6 s | 13.8, 14.0 s | 19.8, 21.0 s | 27.0, 29.9 s | 35.5, 41.4 s |

### Limits

- The Class 378 value of 0.95 m/s2 is an estimate. The one full-power run starts at 30 Hz,
  above the base speed, so it gives the power only.
- The tracker found no clean run in the Class 345 and Class 377 recordings. Their values did not change.
- The gradient and the load of each run are not known. The S7 runs at less effort have
  about 20 % more power than the model.
- The trains without an inductor recording have no check.

