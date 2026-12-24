# Use of TractionSim

## The window

The window has three columns.

- Left: the master controller, the effort bars, `Auto run`, `Emergency`, `Regen` and `Compressor`.
- Centre: the speed dial, the drive readouts, the pulse oscilloscope, the carrier chart, the spectrum and the waterfall.
- Right: the mixer, the listener controls and the drive editor.

The `PULSES` oscilloscope shows the inverter waveform. It has three lines:

- `ref`: the reference wave of phase A and the carrier.
- `A`: the switch state of phase A.
- `A-B`: the voltage between phase A and phase B.

In a locked mode the picture shows one cycle of `f1` (two cycles in one-pulse mode). In a free-running mode it shows 14 carrier periods, and the reference moves slowly. For a chopper it shows the saw, the switch and the current ripple. The program calculates the picture from the drive state with the comparator rule of the sound model.

The top row shows the trains. The status box at the top right shows the pulse mode, `f1` and the speed.

## Keys

| Key | Function |
| --- | --- |
| `Up`, `Down` | Move the master controller one notch |
| `Space` | Coast (notch N) |
| `B` | Emergency brake |
| `R` | Auto run on or off |
| `G` | Regenerative brake on or off |
| `V` | Change the supply (a train with two supplies, at a stand) |
| `1` to `9`, `0` | Select train 1 to 10 |

## Listener

- `Saloon`: you sit in a car. The rolling noise is the loudest sound.
- `Cab`: you sit at the front. The motors are behind you.
- `Platform`: you stand at each station. The train comes, stops and goes, with Doppler shift.

`Open air`, `Tunnel` and `Mixed` set the reflections. In `Mixed`, tunnel and open-air sections alternate (850 m of tunnel in each 1500 m).

`Station distance` sets the stop marks for `Auto run` and for the platform listener.

## Drive editor

The editor changes the selected train while it runs. The carrier chart shows each change immediately.

- `Reset train` gets the built-in values again.
- `Copy JSON` puts the edited train on the clipboard.
- `Record WAV` writes the output to `recordings\` next to the exe.

To change the built-in list, put a `presets.json` file next to the exe. Use `assets/presets.json` as the pattern.

## Command line

The exe opens no console window. Start it from a terminal to see the text output.

```
tractionsim --render OUT.wav --preset lus7 --auto --secs 70
tractionsim --render OUT.wav --preset lus7 --script "1:P4,25:N,30:B3" --secs 45 --trace
tractionsim --render OUT.wav --preset lus7 --only inverter --dry
tractionsim --list
```

| Option | Function |
| --- | --- |
| `--preset ID` | The train. `--list` shows the IDs |
| `--secs N` | Length in seconds |
| `--auto` | Automatic driver |
| `--script S` | Notch changes at given times, in seconds. `DO` and `DC` open and close the doors. `SAC` and `SDC` change the supply |
| `--supply S` | `ac` or `dc`: the supply at the start, for a train with two supplies |
| `--listener L` | `saloon`, `cab` or `platform` |
| `--scene S` | `open`, `tunnel` or `mixed` |
| `--welded` | No rail joints |
| `--curves X` | Quantity of curves, 0 to 1 |
| `--only BUS` | `inverter`, `gear`, `roll`, `brake` or `aux` |
| `--dry` | No reflections |
| `--trace` | Print the drive state each second |
| `--mute` | Window: no sound at the sound card |
| `--touch` | Window: the phone layout, in a window of phone size |
| `--shot FILE.png --after N` | Window: save a picture after N seconds, then stop |

## Doors, Auto run and the position line

- `Doors` (key D) opens or closes the doors. It works only at a standstill.
- `Auto run` (key R) drives from station to station. At each station it stops, opens the doors,
  waits, closes the doors and starts again.
- The line at the bottom of the window shows the two stations and the train between them. The
  train bar is green while the doors are open.
- In a `--script`, `DO` opens the doors and `DC` closes them, for example `20:DO,26:DC`.

## Supply: AC and DC

The Class 700 has two supplies. The `SUPPLY` section shows below the master controller for
such a train only. On the phone layout it is in the `MENU` sheet.

- `DC 750 V third rail`: the drive uses a swept carrier. This is the supply at the start.
- `AC 25 kV overhead`: the drive uses clean carriers, and you hear the line converter.

Stop the train and set the master controller to `N` before you change the supply. The change
takes about 3 seconds. You hear the pantograph and the main breaker. Power is not available
during the change. The carrier chart shows the plan of the present supply.

The drive editor changes the DC plan only. Change `presets.json` to edit the AC plan (the
data item `ac`).
