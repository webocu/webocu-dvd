//! The TV: the package's scripts/dvd.sh as root (through the Homebrew Channel's exec, as the other
//! webocu apps run their root scripts) and the watcher's state.json, which the app reads itself.
//! Every dvd.sh call runs on a worker thread and answers through a Msg.
//!
//!   dvd.sh status          state.json brought up to date; "ok watch=on|off boot=on|off"
//!   dvd.sh watch on|off    the watcher (auto-mount) now
//!   dvd.sh boot on|off     the watcher at every TV start (an init.d link)
//!   dvd.sh eject | close   the tray
//!
//! dvd.sh always exits 0 and says "ok ..." or "error <why>" on its last line: an exec that fails is
//! no root. The simulator has no TV: Source::Sim plays one, with or without root (--noroot), and
//! keeps its drive in a Disc.

use crate::disc::{self, Disc};
use crate::luna;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// dvd.sh eject waits for the FUSE helper to let go of the drive for up to 10 s.
const ROOT: Duration = Duration::from_secs(25);

/// Why a request did not happen.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// root was not to be had.
    NeedRoot(String),
    /// dvd.sh said no ("busy": the disc is in use).
    Failed(String),
}

/// The watcher (auto-mount) and the init.d link (start with TV), as dvd.sh says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    pub watch: bool,
    pub boot: bool,
}

/// What a dvd.sh call was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Status,
    Watch(bool),
    Boot(bool),
    Eject,
    Close,
}

impl Cmd {
    fn args(self) -> &'static str {
        match self {
            Cmd::Status => "status",
            Cmd::Watch(true) => "watch on",
            Cmd::Watch(false) => "watch off",
            Cmd::Boot(true) => "boot on",
            Cmd::Boot(false) => "boot off",
            Cmd::Eject => "eject",
            Cmd::Close => "close",
        }
    }
}

pub enum Msg {
    /// dvd.sh answered: the switches (None for eject and close), or why not.
    Done(Cmd, Result<Option<Switches>, Fail>),
    /// The Settings window's background, baked ahead on a worker.
    Baked(crate::ui::BackKey, crate::paint::Rgba),
}

/// The simulator's TV.
pub struct SimTv {
    pub root: bool,
    pub watch: bool,
    pub boot: bool,
    /// What the drive holds (a name of disc::SAMPLES).
    pub disc: String,
    /// Bumped at every change, as a new mtime of state.json.
    pub stamp: u64,
}

#[derive(Clone)]
pub enum Source {
    Tv { root_dir: String, jail_dir: String, state: String },
    Sim(Arc<Mutex<SimTv>>),
}

fn send(tx: &Sender<Msg>, m: Msg) {
    let _ = tx.send(m);
    crate::sdl::wake();
}

/// A shell command that runs one of the package's scripts as root, wherever the app's folder is.
fn root_script(root_dir: &str, jail_dir: &str, script: &str) -> String {
    let dirs = [root_dir, jail_dir].map(luna::quote).join(" ");
    format!(
        r#"run() {{ for d in {dirs}; do [ -f "$d/scripts/{script}" ] && {{ /bin/sh "$d/scripts/{script}" "$@"; return; }}; done; echo "error no {script}"; }}; run"#
    )
}

/// dvd.sh's last line: "ok watch=on boot=off" (status, watch, boot), "ok ..." (eject, close), or
/// "error <why>".
pub fn answer(stdout: &str) -> Result<Option<Switches>, Fail> {
    let last = stdout.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    let Some(rest) = last.strip_prefix("ok") else {
        let why = last.strip_prefix("error ").unwrap_or(last);
        return Err(Fail::Failed(if why.is_empty() { "no answer".into() } else { why.chars().take(200).collect() }));
    };
    let word = |k: &str| rest.split_whitespace().find_map(|w| w.strip_prefix(k)).map(|v| v == "on");
    Ok(match (word("watch="), word("boot=")) {
        (Some(watch), Some(boot)) => Some(Switches { watch, boot }),
        _ => None,
    })
}

impl Source {
    pub fn sim(root: bool, disc: &str) -> Source {
        Source::Sim(Arc::new(Mutex::new(SimTv { root, watch: true, boot: false, disc: disc.into(), stamp: 1 })))
    }

    pub fn is_sim(&self) -> bool {
        matches!(self, Source::Sim(_))
    }

    /// dvd.sh `cmd` as root; the answer comes as Msg::Done.
    pub fn run(&self, cmd: Cmd, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { root_dir, jail_dir, .. } => {
                let line = format!("{} {}", root_script(root_dir, jail_dir, "dvd.sh"), cmd.args());
                match luna::root_exec(&line, ROOT) {
                    Ok(out) => {
                        crate::log!("dvd.sh {}: {} {}", cmd.args(), out.stdout.trim(), out.stderr.trim());
                        answer(&out.stdout)
                    }
                    Err(e) => Err(Fail::NeedRoot(e)),
                }
            }
            Source::Sim(s) => {
                std::thread::sleep(Duration::from_millis(if cmd == Cmd::Eject { 400 } else { 100 }));
                let mut s = s.lock().unwrap();
                if !s.root {
                    Err(Fail::NeedRoot("simulator: no root".into()))
                } else {
                    match cmd {
                        Cmd::Watch(on) => s.watch = on,
                        Cmd::Boot(on) => {
                            s.boot = on;
                            s.watch |= on;
                        }
                        Cmd::Eject => s.disc = "open".into(),
                        Cmd::Close => s.disc = "busy".into(),
                        Cmd::Status => {}
                    }
                    s.stamp += 1;
                    match cmd {
                        Cmd::Eject | Cmd::Close => Ok(None),
                        _ => Ok(Some(Switches { watch: s.watch, boot: s.boot })),
                    }
                }
            }
        };
        send(tx, Msg::Done(cmd, result));
    }

    /// state.json when it changed since `seen` (its mtime and length, or the simulator's stamp):
    /// the new mark and what it says. Read on the main thread: a small file in the app's own folder.
    pub fn state(&self, seen: Option<(SystemTime, u64)>) -> Option<((SystemTime, u64), Option<Disc>)> {
        match self {
            Source::Tv { state, .. } => {
                let meta = std::fs::metadata(state).ok()?;
                let mark = (meta.modified().ok()?, meta.len());
                if Some(mark) == seen {
                    return None;
                }
                let text = std::fs::read_to_string(state).ok()?;
                Some((mark, Disc::parse(&text)))
            }
            Source::Sim(s) => {
                let s = s.lock().unwrap();
                let mark = (SystemTime::UNIX_EPOCH + Duration::from_secs(s.stamp), s.stamp);
                if Some(mark) == seen {
                    return None;
                }
                Some((mark, disc::sample(&s.disc, s.watch)))
            }
        }
    }

    /// The simulator's drive changes (make shot's D<name>, the sim's number keys).
    pub fn sim_disc(&self, name: &str) {
        if let Source::Sim(s) = self {
            let mut s = s.lock().unwrap();
            s.disc = name.to_string();
            s.stamp += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        assert_eq!(answer("ok watch=on boot=off\n"), Ok(Some(Switches { watch: true, boot: false })));
        assert_eq!(answer("x\nok watch=off boot=on"), Ok(Some(Switches { watch: false, boot: true })));
        assert_eq!(answer("ok ejected"), Ok(None));
        assert_eq!(answer("error busy"), Err(Fail::Failed("busy".into())));
        assert_eq!(answer(""), Err(Fail::Failed("no answer".into())));
        let cmd = root_script("/root/app", "/jail/app", "dvd.sh");
        assert!(cmd.starts_with("run() {") && cmd.contains("'/root/app' '/jail/app'"), "{cmd}");
        assert_eq!(Cmd::Boot(true).args(), "boot on");
    }

    #[test]
    fn the_simulator() {
        let (tx, rx) = std::sync::mpsc::channel();
        let s = Source::sim(true, "udf");
        let (mark, d) = s.state(None).unwrap();
        assert_eq!(d.unwrap().kind, "udf");
        assert!(s.state(Some(mark)).is_none(), "unchanged");
        s.run(Cmd::Eject, &tx);
        assert!(matches!(rx.recv().unwrap(), Msg::Done(Cmd::Eject, Ok(None))));
        let (_, d) = s.state(Some(mark)).unwrap();
        assert_eq!(d.unwrap().kind, "open");
        let s = Source::sim(false, "none");
        s.run(Cmd::Watch(true), &tx);
        assert!(matches!(rx.recv().unwrap(), Msg::Done(_, Err(Fail::NeedRoot(_)))));
    }
}
