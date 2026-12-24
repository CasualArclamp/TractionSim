//! TractionSim: the sound of an electric train's traction drive, computed from a
//! model of the inverter, the motor, the gearbox, the wheels and the brakes.
//!
//! With no arguments it opens the window. `--render OUT.wav` writes a file with no
//! window (see `render.rs`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use tractionsim::engine::{Listener, Scene};
use tractionsim::{gui, presets, render, sim};

const HELP: &str = "\
TractionSim - train traction sound simulator

  tractionsim                      open the window
  tractionsim --render OUT.wav     write a WAV file, no window

Render options:
  --preset ID        train (default lus7); --list shows the IDs
  --secs N           length in seconds (default 60)
  --auto             automatic driver, station to station
  --script S         notch changes, for example \"1:P4,25:N,30:B3\"
  --supply S         ac | dc, for a train with two supplies (default dc)
  --listener L       saloon | cab | platform
  --scene S          open | tunnel | mixed
  --welded           welded rail (no joints)
  --curves X         0..1, flange squeal on curves
  --only BUS         inverter | gear | roll | brake | aux
  --dry              no reflections and reverb
  --compressor       compressor on
  --trace            print the drive state each second

Window options:
  --preset ID        start with this train
  --mute             start with the sound off
  --auto             start the automatic driver
  --touch            the phone layout, in a window of phone size
  --shot FILE.png    save a picture of the window after --after seconds, then exit
";

struct Args {
    job: render::Job,
    render: bool,
    list: bool,
    help: bool,
    gui: gui::Options,
}

fn parse() -> Result<Args, String> {
    let mut a = Args { job: render::Job::default(), render: false, list: false, help: false, gui: gui::Options::default() };
    let mut it = std::env::args().skip(1);
    let mut preset_set = false;
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--render" => {
                a.job.out = val("--render")?;
                a.render = true;
            }
            "--preset" => {
                a.job.preset = val("--preset")?;
                preset_set = true;
            }
            "--secs" => a.job.secs = val("--secs")?.parse().map_err(|_| "--secs needs a number")?,
            "--auto" => {
                a.job.auto = true;
                a.gui.auto = true;
            }
            "--script" => a.job.script = render::parse_script(&val("--script")?)?,
            "--listener" => {
                a.job.listener = match val("--listener")?.as_str() {
                    "saloon" => Listener::Saloon,
                    "cab" => Listener::Cab,
                    "platform" => Listener::Platform,
                    o => return Err(format!("unknown listener '{o}'")),
                }
            }
            "--scene" => {
                a.job.scene = match val("--scene")?.as_str() {
                    "open" => Scene::Open,
                    "tunnel" => Scene::Tunnel,
                    "mixed" => Scene::Mixed,
                    o => return Err(format!("unknown scene '{o}'")),
                }
            }
            "--welded" => a.job.welded = true,
            "--curves" => a.job.curves = val("--curves")?.parse().map_err(|_| "--curves needs a number")?,
            "--only" => a.job.only = Some(val("--only")?),
            "--dry" => a.job.dry = true,
            "--compressor" => a.job.comp = sim::CompMode::On,
            "--trace" => a.job.trace = true,
            "--supply" => {
                a.gui.ac = false;
                a.job.ac = match val("--supply")?.as_str() {
                    "ac" => true,
                    "dc" => false,
                    o => return Err(format!("unknown supply '{o}' (ac, dc)")),
                }
            }
            "--mute" => a.gui.mute = true,
            "--touch" => a.gui.touch = true,
            "--shot" => a.gui.shot = Some(val("--shot")?.into()),
            "--after" => a.gui.after = val("--after")?.parse().map_err(|_| "--after needs a number")?,
            "--list" => a.list = true,
            "-h" | "--help" => a.help = true,
            o => return Err(format!("unknown option '{o}' (--help shows the options)")),
        }
    }
    a.gui.ac = a.job.ac;
    if preset_set {
        a.gui.preset = Some(a.job.preset.clone());
    }
    Ok(a)
}

/// A GUI exe has no console. When a terminal started it, attach to that terminal so
/// that --help and --render can print.
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() -> eframe::Result {
    attach_console();
    let args = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let (list, source) = presets::load();
    if args.help {
        println!("{HELP}");
        return Ok(());
    }
    if args.list {
        for p in &list {
            println!("{:10} {}", p.id, p.name);
        }
        return Ok(());
    }
    if args.render {
        match render::run(&args.job, &list) {
            Ok(s) => println!("{s}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    gui::run(list, source, args.gui)
}
