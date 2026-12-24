# The sound model

`f1` is the inverter output frequency. `fc` is the PWM carrier frequency. `N` is the pulse number
of a synchronous mode (`fc = N * f1`). `M` is the modulation index.

## Vehicle (`traction.rs`)

The vehicle model is a port of `traction.js` from the web simulator. It has:

- A notch ramp with a jerk limit.
- Tractive effort with a constant-torque range and a constant-power range.
- Regenerative brake, blended with the friction brake at low speed.
- Brake cylinder pressure with a time lag, and pad friction from UIC 541-3.
- A hysteresis of 0.25 Hz on each pulse-mode step. This is new.

## Inverter and motor (`pwm.rs`)

The web simulator used a bank of 24 sine tones. TractionSim calculates the waveform.

1. The model runs at 4 times the sample rate.
2. It compares three phase references with a triangle carrier. It finds each switch edge between samples.
3. The three phase voltages give a voltage space vector. A leaky integrator gives the stator flux.
4. The model turns the flux into the frame of the fundamental. A high-pass filter keeps the ripple.
5. A 32-tap filter brings the ripple back to the sample rate.

The ripple has four parts: radial force (d), torque ripple (q), phase ripple (a) and common mode.
The sound is a mix of these parts.

The result is that all sidebands `k*fc ± n*f1` have the correct level for each `M`. No table is
necessary. Six-step operation is the same model with `M` above 1.

- Asynchronous mode: `fc` is free.
- Synchronous mode: the carrier phase is `N` times the phase of the fundamental.
- Randomised PWM: each half carrier period gets a new random rate.
- Chopper: one phase leg with a duty cycle.

For the dither haze, the sound is the sum of the three phase ripples with a different delay
each. One phase alone has a level that beats at two times `f1`. The sum is steady.

Two inverter groups run at the same speed and carrier. A difference gives a beat on each tone, and the recordings do not have that beat.

## Motor tones (`engine.rs`)

- Rotor slot tones at `slots / poles * f_rotor ± 2k * f1`, with seven lines.
- A start chirp (S7 only).
- Two resonances of the motor and the car body.
- A motor fan with a blade tone.

## Gear, wheel and rail

- Gear mesh tone with harmonics, modulated at the pinion and axle rates, through a gearcase resonance.
- Rolling noise: brown noise, as measured in an S Stock car. The two ears share 80 % of it.
- Rail joints for each axle of a car: offsets 0, 2.1, 13.4, 15.5, 19.6 and 21.7 m.
- Points at random places, wheel and rail ring modes, and flange squeal on curves.

## Doors and chimes

The doors have three sounds: a chime, the noise of the door leaves (300 Hz to 2.5 kHz) and a
thump at the end. Trains with air-operated doors also have a short hiss. The data item `doors`
holds the chime of a train. A train without this item has doors with no chime.

The doors move only at a standstill. A power step with open doors closes the doors first, and
the train starts when they are closed.

## Steady level of the inverter sound

The ripple of the motor flux is a vector that turns. The model takes its two parts in the frame
that turns with the motor field (d and q). Each part alone has a level that changes with f1.
The model adds q a quarter cycle late to d, so the sum has the steady level of the vector.
The tones are then at multiples of 6 times f1 around each carrier group, and at 2 fc.

For dithered PWM, the model uses the sum of the three phases with different delays.

## Brakes and air

All built-in trains use the measured profile: the data items `squeal` and `airRelease`. A train
without these items gets the generic profile of the web simulator.

The measured squeal is a set of tones at fixed frequencies. A part of each tone is narrow-band
noise, so its level and pitch also move fast. `Squeal modulation` in the drive editor sets this
part: 0 gives clean tones, 1 gives mostly noise, and 0.5 is the default.
Each tone has its own start
time, a slow drift of level and pitch, and sometimes a fall in pitch at its start. The squeal
occurs below 11 km/h, only while the train brakes with the friction brake.

The 1992, 1995 and 1996 Tube Stock release their air in pulses (data item `airPulse`: pressure
step and level). The valve lets the cylinder pressure fall in steps, and each step is one burst
of 55 to 85 ms. The pressure falls more slowly near the end, so the gaps grow from 150 ms to
about 750 ms. No recording was available for this sound; the values are estimates.

In the last moment of a stop, the measured profile adds a harsh squeal chirp, a burst of air,
and valve ticks.

The measured release is one burst of 0.2 s and then a jet. The jet level follows the rate of the
cylinder pressure. The brake apply is almost silent.

## Space

- `Saloon` and `Cab`: fixed source positions with different levels and filters.
- `Platform`: four sources along the train. Each has a distance law (1/r), a delay line for the
  Doppler shift, a pan position and an air-absorption filter.
- A reverb with 7 early reflections and 8 delay lines. A tunnel makes it long and bright.
- A compressor and a soft limiter at the output.

## Limits

- The platform listener moves to the next station when the train is half-way. A small jump in
  pitch occurs there.
- The sound levels of the parts are set by ear and by spectrum, not by a sound level meter.

## Swept carrier (`pwm.rs`)

The data item `rand.sweep` makes the carrier a rising sawtooth, not a random value. The
carrier goes from `fc * (1 - depth)` to `fc * (1 + depth)`, `sweep` times each second. The
Class 700 uses it on DC. The pulse mode label is then `SWEPT PWM`.

## Two supplies (`sim.rs`, `engine.rs`)

A preset can have the data item `ac`: a second drive plan, a list of line converter tones
and a hum level. On AC the simulator uses this plan. The engine adds the line converter
tones (fixed frequencies) and a transformer hum at 100, 200 and 300 Hz.

A change of supply has these sounds:

- To AC: air for the pantograph, a knock when the head touches the wire at 1.5 s, the main
  breaker at 3.0 s, then the line converter tones.
- To DC: the line converter stops, the main breaker opens at 0.3 s, and the pantograph comes
  down at 2.2 s.

## Compressor (`comp.rs`)

There are two machines, each made from one recording. The data item `mech.compStroke` selects
the machine.

- Fast machine (`compStroke` 0): a shaft at 20 Hz with three pressure pulses for each turn.
  This gives strong lines 60 Hz apart and weak lines 20 Hz apart. Three filters put the level
  near 90, 200 and 600 Hz. The modern trains use this machine.
- Slow machine (`compStroke` 3.7): one burst for each stroke, 3.7 bursts each second. Each
  burst is noise and a tone in a band near 225 Hz, about 0.1 s long. A weak motor tone is at
  800 Hz. The older trains use this machine.

The motor speed goes about 7 % past its steady value at a start. The unloader valve gives a
short burst of air at a stop.

## Tractive effort and notches (`traction.rs`)

- Below the base speed (`train.baseKmh`) the full effort gives the acceleration `train.accel`.
- Above the base speed the power is constant: the effort is `accel * baseKmh / speed`.
- A power notch limits the effort and not the power. P3 gives 75 % of the effort up to a
  higher speed, then it follows the same power curve as P4.
- The running resistance (a Davis formula) subtracts from the effort.
- The effort goes to zero only in the last few km/h below the line speed.

