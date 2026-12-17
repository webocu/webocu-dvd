//! WebOCU DVD: a USB CD/DVD drive on a webOS TV. The TV's kernel sees the drive (/dev/sr0) but has
//! no file system for discs; the package's helpers mount the disc through the TV's own FUSE at
//! /tmp/usb/sr0/sr0, where apps find it as they find a USB drive. A watcher (scripts/dvd.sh, as root
//! through the Homebrew Channel) keeps whatever disc is in the drive mounted, and can start with the
//! TV.
//!
//! The app is a small panel in the top-left corner, built as webocu-shades' (LG's Quick Settings): the
//! disc, Auto-mount, Start with TV, the disc notification, ⏏, and ⚙ for the Settings window (language;
//! theme, transparency, the panel's entrance and how long it stays). It opens at launch over whatever
//! the TV shows; Back, ✕, a click beside it or a while without a key close the app. A native webOS app
//! (Rust + SDL2): one full-screen transparent overlay window.
//!
//!   webocu-dvd [params-json]                                    on the TV
//!   webocu-dvd --sim <fixtures|sample> [--noroot] [--disc <name>] [--prefs file.json]   simulator
//!   webocu-dvd --sim ... --shot out.png [KEYS]                  one frame to a PNG

// Drawing helpers take a position, a size, a colour and an opacity each: more than clippy's seven.
#![allow(clippy::too_many_arguments)]

#[macro_use]
mod log;
#[cfg(target_arch = "arm")]
mod compat;
mod disc;
mod ease;
mod ident;
mod luna;
mod menu;
mod paint;
mod panel;
mod prefs;
mod sdl;
mod strings;
mod text;
mod tv;
mod ui;

use disc::Disc;
use ident::Ident;
use menu::{MKey, Menu, Out};
use panel::{Act, Key, Panel, View};
use prefs::Prefs;
use std::ffi::CString;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
use strings::t;
use tv::{Cmd, Fail, Msg, Source, Switches};
use ui::{Dialog, Ui, LAYOUT_H, LAYOUT_W};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long the first start waits for the TV's language (as the app, then as root); English after.
const LOCALE_BUDGET: Duration = Duration::from_millis(1500);
const SAVE_MS: f32 = 500.0;
/// state.json is looked at this often (its mtime: the watcher writes it only when something changes).
const POLL_MS: f32 = 1000.0;
/// The Settings window's background is baked on a worker this long after the start (after the
/// panel's entrance), so ⚙ opens it at once.
const PREBAKE_MS: f32 = 1500.0;
/// The simulator's number keys: the drive's states (disc::SAMPLES).
const K_0: i32 = b'0' as i32;
const K_9: i32 = b'9' as i32;

#[derive(Debug, Default, Clone)]
struct Opts {
    sim: Option<String>,
    noroot: bool,
    disc: Option<String>,
    shot: Option<(String, Vec<String>)>,
    prefs: Option<String>,
}

/// The command line (the app manager passes the launch params as JSON, which the app has no use for).
fn parse_args(args: &[String]) -> Opts {
    let mut o = Opts::default();
    let mut i = 0;
    while i < args.len() {
        let next = args.get(i + 1).cloned();
        match args[i].as_str() {
            "--sim" => {
                o.sim = Some(next.unwrap_or_else(|| "sample".into()));
                i += 1;
            }
            "--noroot" => o.noroot = true,
            "--disc" => {
                o.disc = next;
                i += 1;
            }
            "--prefs" => {
                o.prefs = next;
                i += 1;
            }
            "--shot" => {
                o.shot = Some((next.unwrap_or_else(|| "shot.png".into()), args[(i + 2).min(args.len())..].to_vec()));
                break;
            }
            _ => {}
        }
        i += 1;
    }
    o
}

/// The lines of notify.txt: the watcher's toasts in the app's language ("<kind>=<text>", {label} and
/// {n} filled in by dvd.sh).
fn notify_text() -> String {
    let data = t("notify.data");
    [
        ("udf", data.clone()),
        ("iso", data),
        ("video", t("notify.video")),
        ("audio", t("notify.audio")),
        ("unnamed", t("notify.unnamed")),
    ]
    .iter()
    .map(|(k, v)| format!("{k}={}\n", v.replace('\n', " ")))
    .collect()
}

struct Main {
    win: *mut sdl::Window,
    ren: *mut sdl::Renderer,
    ui: Ui,
    panel: Panel,
    menu: Menu,
    /// The Settings window is out (instead of the panel).
    menu_open: bool,
    /// When to bake the Settings window's background ahead.
    prebake_at: Option<f32>,
    source: Source,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    opts: Opts,
    start: Instant,
    prefs: Prefs,
    lang: &'static str,
    /// notify.txt beside the settings (none in the simulator), and what it holds.
    notify_path: Option<String>,
    notify_now: String,
    /// state.json as last read, and its mark (mtime, length); when to look again.
    disc: Option<Disc>,
    disc_mark: Option<(SystemTime, u64)>,
    poll_at: f32,
    /// What dvd.sh said of Auto-mount and Start with TV, and whether root is to be had.
    switches: Option<Switches>,
    root: Option<bool>,
    /// dvd.sh calls on their way.
    watch_busy: bool,
    boot_busy: bool,
    eject_busy: bool,
    /// Where the pointer was last, layout pixels.
    pointer: (f32, f32),
    last_input: f32,
    save_at: Option<f32>,
    /// General -> Reset settings asks here first; it has every key while it is up.
    dialog: Option<Dialog>,
    quit: bool,
    dirty: bool,
    frames: u64,
}

impl Main {
    fn now(&self) -> f32 {
        self.start.elapsed().as_secs_f32() * 1000.0
    }

    fn apply_language(&mut self) {
        let lang = self.prefs.language(|| luna::tv_locale(LOCALE_BUDGET));
        strings::set_language(lang);
        if lang != self.lang {
            self.lang = lang;
            self.ui.forget_texts();
        }
        self.write_notify();
    }

    /// notify.txt in the app's language, when it says something else.
    fn write_notify(&mut self) {
        let Some(path) = &self.notify_path else { return };
        let text = notify_text();
        if text == self.notify_now {
            return;
        }
        let tmp = format!("{path}.new");
        match std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, path)) {
            Ok(()) => self.notify_now = text,
            Err(e) => log!("{path}: {e}"),
        }
    }

    /// A setting of the Settings window changed: the language, the theme and the transparency
    /// follow, and it is saved.
    fn apply_prefs(&mut self) {
        self.apply_language();
        self.ui.set_palette(self.prefs.palette());
        self.ui.opacity = self.prefs.opacity();
        self.schedule_save();
        self.dirty = true;
    }

    fn schedule_save(&mut self) {
        if self.prefs.dirty && self.save_at.is_none() {
            self.save_at = Some(self.now() + SAVE_MS);
        }
    }

    fn spawn(&self, job: impl FnOnce(&Source, &Sender<Msg>) + Send + 'static) {
        let (source, tx) = (self.source.clone(), self.tx.clone());
        std::thread::spawn(move || job(&source, &tx));
    }

    /// dvd.sh `cmd` as root, on a worker.
    fn run_cmd(&mut self, cmd: Cmd) {
        log!("dvd.sh {cmd:?}");
        match cmd {
            Cmd::Watch(_) => self.watch_busy = true,
            Cmd::Boot(_) => self.boot_busy = true,
            Cmd::Eject | Cmd::Close => self.eject_busy = true,
            Cmd::Status => {}
        }
        self.spawn(move |s, tx| s.run(cmd, tx));
        self.dirty = true;
    }

    fn report(&mut self, fail: &Fail) {
        let key = match fail {
            Fail::NeedRoot(why) => {
                log!("no root: {why}");
                "toast.needRoot"
            }
            Fail::Failed(why) if why == "busy" => {
                log!("busy");
                "toast.busy"
            }
            Fail::Failed(why) => {
                log!("failed: {why}");
                "toast.failed"
            }
        };
        self.ui.toast(&t(key), self.now());
        self.dirty = true;
    }

    fn handle_msg(&mut self, m: Msg) {
        match m {
            Msg::Baked(key, img) => self.ui.put_background(key, &img),
            Msg::Done(cmd, result) => {
                match cmd {
                    Cmd::Watch(_) => self.watch_busy = false,
                    Cmd::Boot(_) => self.boot_busy = false,
                    Cmd::Eject | Cmd::Close => self.eject_busy = false,
                    Cmd::Status => {}
                }
                match result {
                    Ok(sw) => {
                        self.root = Some(true);
                        if let Some(sw) = sw {
                            log!("watch {} boot {}", sw.watch, sw.boot);
                            self.switches = Some(sw);
                        }
                        if let Cmd::Boot(on) = cmd {
                            let key = if on { "toast.bootOn" } else { "toast.bootOff" };
                            self.ui.toast(&t(key), self.now());
                        }
                    }
                    Err(f) => {
                        if matches!(f, Fail::NeedRoot(_)) {
                            self.root = Some(false);
                        }
                        self.report(&f);
                    }
                }
                // dvd.sh has written state.json (status, eject), or the watcher is about to.
                self.poll_state();
                self.dirty = true;
            }
        }
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            self.handle_msg(m);
        }
    }

    /// state.json again, if it changed.
    fn poll_state(&mut self) {
        self.poll_at = self.now() + POLL_MS;
        if let Some((mark, disc)) = self.source.state(self.disc_mark) {
            self.disc_mark = Some(mark);
            if disc != self.disc {
                if let Some(d) = &disc {
                    log!("disc: {} '{}' mounted {} error '{}'", d.kind, d.label, d.mounted, d.error);
                }
                self.disc = disc;
                self.dirty = true;
            }
        }
    }

    // ---------------------------------------------------------------- the panel ---

    /// The app manager launched us again (the launcher, make tv-launch): the window comes up.
    fn relaunch(&mut self) {
        log!("relaunch");
        unsafe { sdl::SDL_RaiseWindow(self.win) };
        self.last_input = self.now();
        self.poll_state();
        self.dirty = true;
    }

    fn quit(&mut self, why: &str) {
        log!("quit ({why})");
        self.quit = true;
    }

    /// The Settings window's background baked on a worker, unless it is baked already.
    fn prebake(&mut self) {
        self.prebake_at = None;
        if let Some((key, job)) = menu::prebake(&self.ui) {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Baked(key, job()));
                sdl::wake();
            });
        }
    }

    /// ⚙: the Settings window instead of the panel, on the rail, the section it showed last.
    fn open_menu(&mut self) {
        log!("settings");
        self.menu.reopen(self.now());
        self.menu_open = true;
        self.dirty = true;
    }

    /// What the Settings window asks for after a key or the pointer.
    fn menu_out(&mut self, out: Out) {
        match out {
            Out::None => {}
            Out::Moved => self.dirty = true,
            Out::Changed => self.apply_prefs(),
            Out::Close => {
                log!("settings closed");
                self.menu_open = false;
                self.last_input = self.now();
                self.panel.open_on(self.now(), panel::Item::Settings);
                self.dirty = true;
            }
            Out::Leave => self.quit("a click beside Settings"),
            Out::Reset => {
                self.ui.dialog_btns = None;
                self.dialog = Some(Dialog {
                    text: t("app.confirmReset"),
                    confirm: t("dialog.confirm"),
                    on_confirm: false,
                    opened: self.now(),
                });
                self.dirty = true;
            }
        }
    }

    /// A switch that goes through root: not before dvd.sh has answered, and not without root.
    fn can_switch(&mut self, busy: bool) -> Option<Switches> {
        if self.root == Some(false) {
            self.report(&Fail::NeedRoot("asked again".into()));
            return None;
        }
        if busy {
            return None;
        }
        self.switches
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::None => {}
            Act::Moved => self.dirty = true,
            Act::Settings => self.open_menu(),
            Act::Watch => {
                if let Some(sw) = self.can_switch(self.watch_busy) {
                    self.run_cmd(Cmd::Watch(!sw.watch));
                }
            }
            Act::Boot => {
                if let Some(sw) = self.can_switch(self.boot_busy) {
                    self.run_cmd(Cmd::Boot(!sw.boot));
                }
            }
            Act::Eject => {
                let Some(d) = self.disc.as_ref().filter(|d| d.present()) else { return };
                let cmd = if d.kind == "open" { Cmd::Close } else { Cmd::Eject };
                if self.root == Some(false) {
                    self.report(&Fail::NeedRoot("asked again".into()));
                } else if !self.eject_busy {
                    self.run_cmd(cmd);
                }
            }
            Act::Notify => {
                // The watcher reads it from the settings file at the next disc: saved soon.
                self.schedule_save();
                self.dirty = true;
            }
            Act::Quit => self.quit("the user"),
        }
    }

    // ------------------------------------------------------------------- input ---

    fn key(&mut self, sym: i32, scancode: i32, repeat: bool) {
        if self.source.is_sim() && !repeat {
            if sym == sdl::K_R {
                return self.relaunch();
            }
            if (K_0..=K_9).contains(&sym) {
                // 1..9, 0: the drive's states.
                let i = ((sym - K_0) as usize + 9) % 10;
                self.source.sim_disc(disc::SAMPLES[i]);
                return self.poll_state();
            }
        }
        self.last_input = self.now();
        let k = match sym {
            sdl::K_UP => Key::Up,
            sdl::K_DOWN => Key::Down,
            sdl::K_LEFT => Key::Left,
            sdl::K_RIGHT => Key::Right,
            sdl::K_RETURN | sdl::K_KP_ENTER => Key::Ok,
            sdl::K_AC_BACK | sdl::K_ESCAPE | sdl::K_BACKSPACE => Key::Back,
            _ if scancode == sdl::SCANCODE_WEBOS_BACK => Key::Back,
            _ => return,
        };
        if repeat && matches!(k, Key::Ok | Key::Back) {
            return;
        }
        if self.dialog.is_some() {
            return self.dialog_key(k);
        }
        if self.menu_open {
            let mk = match k {
                Key::Up => MKey::Up,
                Key::Down => MKey::Down,
                Key::Left => MKey::Left,
                Key::Right => MKey::Right,
                Key::Ok => MKey::Ok,
                Key::Back => MKey::Back,
            };
            let now = self.now();
            let out = self.menu.key(mk, &mut menu::Ctx { prefs: &mut self.prefs, version: VERSION }, now);
            return self.menu_out(out);
        }
        let act = self.panel.key(k, &mut self.prefs);
        self.act(act);
    }

    /// The dialog's keys: ◀ Cancel, ▶ Confirm, OK takes the one in focus, Back cancels.
    fn dialog_key(&mut self, k: Key) {
        let Some(d) = &mut self.dialog else { return };
        match k {
            Key::Left => d.on_confirm = false,
            Key::Right => d.on_confirm = true,
            Key::Ok => {
                let yes = d.on_confirm;
                self.dialog = None;
                if yes {
                    self.reset();
                }
            }
            Key::Back => self.dialog = None,
            _ => {}
        }
        self.dirty = true;
    }

    /// General -> Reset settings, confirmed: the defaults, applied at once. The TV keeps Auto-mount
    /// and Start with TV.
    fn reset(&mut self) {
        log!("settings reset");
        self.prefs.reset();
        self.apply_prefs();
        self.ui.toast(&t("toast.reset"), self.now());
    }

    fn pointer_moved(&mut self, x: i32, y: i32) {
        let (x, y) = (x as f32, y as f32);
        self.pointer = (x, y);
        let now = self.now();
        self.last_input = now;
        if let Some(d) = &mut self.dialog {
            if let Some(yes) = self.ui.dialog_hit(x, y) {
                if d.on_confirm != yes {
                    d.on_confirm = yes;
                    self.dirty = true;
                }
            }
        } else if self.menu_open {
            let out = self.menu.pointer(x, y, false, &mut menu::Ctx { prefs: &mut self.prefs, version: VERSION }, now);
            self.menu_out(out);
        } else {
            let act = self.panel.pointer(x, y, false, &mut self.prefs);
            self.act(act);
        }
    }

    fn click(&mut self, x: i32, y: i32) {
        let (x, y) = (x as f32, y as f32);
        self.pointer = (x, y);
        let now = self.now();
        self.last_input = now;
        if self.dialog.is_some() {
            // A click on a button takes it; beside them it cancels.
            let yes = self.ui.dialog_hit(x, y);
            self.dialog = None;
            if yes == Some(true) {
                self.reset();
            }
            self.dirty = true;
        } else if self.menu_open {
            let out = self.menu.pointer(x, y, true, &mut menu::Ctx { prefs: &mut self.prefs, version: VERSION }, now);
            self.menu_out(out);
        } else {
            let act = self.panel.pointer(x, y, true, &mut self.prefs);
            self.act(act);
        }
    }

    fn wheel(&mut self, dy: i32) {
        if self.menu_open && dy != 0 {
            let now = self.now();
            self.last_input = now;
            self.menu.wheel(dy, now);
            self.dirty = true;
        }
    }

    fn window_event(&mut self, w: u8) {
        match w {
            sdl::WINDOWEVENT_CLOSE => self.quit("closed by the compositor"),
            sdl::WINDOWEVENT_MINIMIZED => log!("window: minimized"),
            sdl::WINDOWEVENT_FOCUS_LOST => log!("window: focus lost"),
            sdl::WINDOWEVENT_FOCUS_GAINED => log!("window: focus gained"),
            _ => {}
        }
        self.dirty = true;
    }

    fn event(&mut self, e: &sdl::Event) {
        match e.kind() {
            sdl::QUIT => self.quit("SDL"),
            sdl::KEYDOWN => self.key(e.key_sym(), e.key_scancode(), e.key_repeat()),
            sdl::MOUSEMOTION => self.pointer_moved(e.mouse_x(), e.mouse_y()),
            sdl::MOUSEBUTTONDOWN if e.mouse_button() == 1 => self.click(e.mouse_x(), e.mouse_y()),
            sdl::MOUSEWHEEL => self.wheel(e.wheel_y()),
            sdl::WINDOWEVENT => self.window_event(e.window_event()),
            sdl::USEREVENT if e.user_code() == sdl::CODE_RELAUNCH => self.relaunch(),
            sdl::USEREVENT if e.user_code() == sdl::CODE_POWER => {
                let state = e.user_data1();
                log!("power state {state}");
                // The screen goes dark: nobody is looking at the panel.
                if matches!(state, sdl::POWER_SCREEN_OFF | sdl::POWER_SCREEN_SAVER) {
                    self.quit("screen off");
                }
            }
            sdl::WAKE => self.drain(),
            _ => {}
        }
    }

    // ----------------------------------------------------------------- drawing ---

    fn draw(&mut self, now: f32) {
        self.ui.tick(now);
        self.ui.opacity = 1.0;
        if self.source.is_sim() {
            // The desktop window is opaque: a stand-in for the picture under the panel.
            self.ui.clear([0, 0, 0, 255]);
            self.ui.draw_backdrop();
        } else {
            // The compositor shows the app below through the window's transparent pixels.
            self.ui.clear([0; 4]);
        }
        self.ui.opacity = self.prefs.opacity();
        if self.menu_open {
            self.menu.draw(&mut self.ui, &menu::Ctx { prefs: &mut self.prefs, version: VERSION }, now);
        } else {
            let view = View {
                disc: self.disc.as_ref(),
                switches: self.switches,
                root: self.root,
                watch_busy: self.watch_busy,
                boot_busy: self.boot_busy,
                eject_busy: self.eject_busy,
            };
            self.panel.draw(&mut self.ui, &self.prefs, now, view);
        }
        if let Some(d) = &self.dialog {
            self.ui.opacity = 1.0;
            self.ui.draw_dialog(d, now);
        }
        let min_x = if self.menu_open { 0.0 } else { self.panel.right() + 24.0 };
        self.ui.draw_toast(now, min_x);
    }

    fn frame(&mut self) {
        let now = self.now();
        self.draw(now);
        unsafe { sdl::SDL_RenderPresent(self.ren) };
        if self.frames == 0 {
            log!("first frame");
        }
        self.frames += 1;
        self.dirty = false;
    }

    fn animating(&self, now: f32) -> bool {
        let opening = if self.menu_open { self.menu.animating(now) } else { self.panel.animating(now) };
        let asking = self.dialog.as_ref().is_some_and(|d| now - d.opened < 160.0);
        opening || asking || self.ui.toast_animating(now)
    }

    /// When the app closes for want of a key (Appearance -> Close after). The Settings window and
    /// the dialog stay until they are closed.
    fn idle_at(&self) -> Option<f32> {
        (!self.menu_open && self.dialog.is_none()).then_some(self.last_input + self.prefs.auto_hide_ms())
    }

    fn timers(&mut self, now: f32) {
        if self.save_at.is_some_and(|t| now >= t) {
            self.save_at = None;
            self.prefs.save();
        }
        if self.idle_at().is_some_and(|t| now >= t) {
            self.quit("idle");
        }
        if now >= self.poll_at {
            self.poll_state();
        }
        if self.prebake_at.is_some_and(|t| now >= t) {
            self.prebake();
        }
        if self.ui.toast_due().is_some_and(|t| now >= t) {
            self.dirty = true;
        }
    }

    fn run(&mut self) {
        let mut e = sdl::Event::zeroed();
        while !self.quit {
            let now = self.now();
            self.timers(now);
            if self.quit {
                break;
            }
            if self.animating(now) || self.dirty {
                self.frame();
                while !self.quit && unsafe { sdl::SDL_PollEvent(&mut e) } != 0 {
                    self.event(&e);
                }
                continue;
            }
            // Idle: sleep until an event, a worker's answer or the next timer.
            let mut wait = self.poll_at - now;
            for at in [self.idle_at(), self.save_at, self.ui.toast_due(), self.prebake_at].into_iter().flatten() {
                wait = wait.min(at - now);
            }
            if unsafe { sdl::SDL_WaitEventTimeout(&mut e, wait.clamp(10.0, POLL_MS) as i32) } != 0 {
                self.event(&e);
                while !self.quit && unsafe { sdl::SDL_PollEvent(&mut e) } != 0 {
                    self.event(&e);
                }
            }
            self.drain();
        }
    }

    // ------------------------------------------------------------- screenshots ---

    /// The workers' answers that are due (the simulator answers within half a second).
    fn settle(&mut self, wait: Duration) {
        while let Ok(m) = self.rx.recv_timeout(wait) {
            self.handle_msg(m);
        }
    }

    /// --shot: the panel out, then the keys (U D L R, O = OK, B = Back, W = the timers that are
    /// due, then wait for the workers, M<x>,<y> = the pointer, C = a click, D<name> = the drive holds
    /// that (disc::SAMPLES), T<ms> = the frame that long after the last key, else every transition
    /// finished), saved as a PNG.
    fn shot(&mut self, out: &str, keys: &[String]) {
        let set_clock = |m: &mut Main, at: f32| m.start = Instant::now() - Duration::from_millis(at as u64);
        let mut at = 0.0;
        set_clock(self, at);
        self.settle(Duration::from_millis(600));
        self.poll_state();
        let (mut capture, mut pointer) = (None, (0, 0));
        for k in keys {
            // A frame between the keys, as on the TV (the panel learns where its tiles are from one).
            self.draw(at + 999.0);
            at += 1000.0;
            set_clock(self, at);
            self.last_input = at;
            let sym = match k.as_str() {
                "U" => sdl::K_UP,
                "D" => sdl::K_DOWN,
                "L" => sdl::K_LEFT,
                "R" => sdl::K_RIGHT,
                "O" => sdl::K_RETURN,
                "B" => sdl::K_ESCAPE,
                "W" => {
                    self.settle(Duration::from_millis(600));
                    let now = self.now();
                    self.poll_state();
                    self.timers(now);
                    continue;
                }
                s if s.starts_with('D') => {
                    self.source.sim_disc(&s[1..]);
                    self.poll_state();
                    continue;
                }
                "C" => {
                    self.click(pointer.0, pointer.1);
                    self.settle(Duration::from_millis(600));
                    continue;
                }
                s if s.starts_with('T') => {
                    capture = s[1..].parse::<f32>().ok();
                    continue;
                }
                s if s.starts_with('M') => {
                    if let Some((x, y)) = s[1..].split_once(',') {
                        pointer = (x.parse().unwrap_or(0), y.parse().unwrap_or(0));
                        self.pointer_moved(pointer.0, pointer.1);
                    }
                    continue;
                }
                _ => continue,
            };
            self.key(sym, 0, false);
            self.settle(Duration::from_millis(600));
            self.poll_state();
        }
        self.draw(at);
        let end = at + capture.unwrap_or(10_000.0);
        set_clock(self, end);
        // The panel stays for the picture however long it was left.
        self.last_input = end;
        let now = self.now();
        self.draw(now);
        let (w, h) = (LAYOUT_W as i32, LAYOUT_H as i32);
        let mut img = paint::Rgba::new(w, h);
        let px = img.px.as_mut_ptr() as *mut _;
        if unsafe { sdl::SDL_RenderReadPixels(self.ren, std::ptr::null(), sdl::PIXELFORMAT_RGBA32, px, w * 4) } != 0 {
            log!("read pixels: {}", sdl::error());
            std::process::exit(1);
        }
        for p in img.px.chunks_mut(4) {
            p[3] = 255;
        }
        match paint::encode_png(&img).map(|b| std::fs::write(out, b)) {
            Ok(Ok(())) => log!("wrote {out}"),
            Ok(Err(e)) => log!("{out}: {e}"),
            Err(e) => log!("{out}: {e}"),
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = parse_args(&args);
    let on_tv = opts.sim.is_none();
    let shot = opts.shot.is_some();
    let ident = if on_tv { Ident::on_tv() } else { Ident::new(ident::DEFAULT_ID.into(), ident::exe_dir()) };
    if on_tv {
        log::to_file(&ident.log);
    }
    log!("WebOCU DVD {VERSION} as {} pid {} args {args:?}", ident.id, std::process::id());

    let source = match on_tv {
        true => Source::Tv {
            root_dir: ident.root_dir.clone(),
            jail_dir: ident.jail_dir.clone(),
            state: format!("{}/state.json", ident.data),
        },
        false => Source::sim(!opts.noroot, opts.disc.as_deref().unwrap_or("udf")),
    };
    if on_tv {
        // The data folder as the app's own (dvd.sh, as root, would make it root's): the settings and
        // notify.txt go there.
        if let Err(e) = std::fs::create_dir_all(&ident.data) {
            log!("{}: {e}", ident.data);
        }
        // SDL-webOS registers the app with the app manager under APPID: a copy's own.
        if std::env::var_os("APPID").is_none() {
            std::env::set_var("APPID", &ident.id);
        }
        if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
            std::env::set_var("XDG_RUNTIME_DIR", "/tmp/xdg");
        }
    }
    let mut prefs = Prefs::load(if on_tv { Some(ident.prefs.clone()) } else { opts.prefs.clone() });
    if shot {
        prefs = prefs.without_file();
    }

    sdl::set_hint("SDL_RENDER_SCALE_QUALITY", "1");
    sdl::set_hint("SDL_WEBOS_ACCESS_POLICY_KEYS_BACK", "true");
    sdl::set_hint("SDL_VIDEO_EGL_ALLOW_TRANSPARENCY", "1");
    sdl::set_hint("SDL_VIDEO_ALLOW_SCREENSAVER", "1");
    sdl::set_hint("SDL_WEBOS_CURSOR_SLEEP_TIME", "keep");
    sdl::set_hint("SDL_QUIT_ON_LAST_WINDOW_CLOSE", "0");
    // An overlay over whatever the TV shows, with the remote while the panel is out (all the time).
    sdl::set_hint("SDL_WEBOS_WINDOW_TYPE", "_WEBOS_WINDOW_TYPE_OVERLAY");
    sdl::set_hint("SDL_WEBOS_SURFACE_PROPS", "needFocus=true");
    sdl::set_hint("SDL_WEBOS_INPUT_REGION", "");
    if unsafe { sdl::SDL_Init(sdl::INIT_VIDEO | sdl::INIT_EVENTS) } != 0 {
        log!("SDL_Init: {}", sdl::error());
        std::process::exit(1);
    }
    // An alpha channel in the window's surface: the app below shows through.
    unsafe { sdl::SDL_GL_SetAttribute(sdl::GL_ALPHA_SIZE, 8) };
    let (w, h, flags) = match (on_tv, shot) {
        (true, _) => (1920, 1080, sdl::WINDOW_FULLSCREEN),
        (_, true) => (1920, 1080, 0),
        _ => (1280, 720, sdl::WINDOW_RESIZABLE),
    };
    let title = CString::new("WebOCU DVD").unwrap();
    let win = unsafe { sdl::SDL_CreateWindow(title.as_ptr(), 0, 0, w, h, flags) };
    if win.is_null() {
        log!("SDL_CreateWindow: {}", sdl::error());
        std::process::exit(1);
    }
    let rflags = if shot { sdl::RENDERER_SOFTWARE } else { sdl::RENDERER_ACCELERATED | sdl::RENDERER_PRESENTVSYNC };
    let mut ren = unsafe { sdl::SDL_CreateRenderer(win, -1, rflags) };
    if ren.is_null() && !shot {
        log!("accelerated renderer: {}; trying any", sdl::error());
        ren = unsafe { sdl::SDL_CreateRenderer(win, -1, 0) };
    }
    if ren.is_null() {
        log!("SDL_CreateRenderer: {}", sdl::error());
        std::process::exit(1);
    }
    let (mut ww, mut wh, mut alpha) = (0, 0, -1);
    unsafe {
        sdl::SDL_RenderSetLogicalSize(ren, LAYOUT_W as i32, LAYOUT_H as i32);
        sdl::SDL_SetRenderDrawBlendMode(ren, sdl::BLENDMODE_BLEND);
        sdl::SDL_GetWindowSize(win, &mut ww, &mut wh);
        sdl::SDL_GL_GetAttribute(sdl::GL_ALPHA_SIZE, &mut alpha);
    }
    log!("SDL {} video {} window {ww}x{wh} alpha {alpha}", sdl::version(), sdl::video_driver());

    let font_dirs: Vec<String> = match &opts.sim {
        None => vec!["/usr/share/fonts".into()],
        Some(d) => {
            vec![
                format!("{d}/fs/usr/share/fonts"),
                "/usr/share/fonts/truetype/dejavu".into(),
                "/usr/share/fonts".into(),
            ]
        }
    };
    let Some(fonts) = text::Fonts::find(&font_dirs) else {
        log!("no font in {font_dirs:?}");
        std::process::exit(1);
    };
    log!("fonts: {}", fonts.faces.iter().map(|f| f.path.as_str()).collect::<Vec<_>>().join(" / "));

    let mut ui = Ui::new(ren, fonts, prefs.palette());
    if !on_tv {
        let b = ui::backdrop();
        ui.backdrop = sdl::Tex::from_rgba(ren, b.w, b.h, &b.px);
    }
    let (tx, rx) = channel();
    let mut m = Main {
        win,
        ren,
        ui,
        panel: Panel::default(),
        menu: Menu::new(0.0),
        menu_open: false,
        prebake_at: None,
        source,
        tx,
        rx,
        opts,
        start: Instant::now(),
        prefs,
        lang: "",
        notify_path: on_tv.then(|| format!("{}/notify.txt", ident.data)),
        notify_now: String::new(),
        disc: None,
        disc_mark: None,
        poll_at: 0.0,
        switches: None,
        root: None,
        watch_busy: false,
        boot_busy: false,
        eject_busy: false,
        pointer: (LAYOUT_W, LAYOUT_H),
        last_input: 0.0,
        save_at: None,
        dialog: None,
        quit: false,
        dirty: true,
        frames: 0,
    };
    m.ui.opacity = m.prefs.opacity();
    if let Some(path) = &m.notify_path {
        m.notify_now = std::fs::read_to_string(path).unwrap_or_default();
    }
    // What the watcher said last, and dvd.sh asked for the state now (it reads the drive when no
    // watcher runs).
    m.poll_state();
    m.run_cmd(Cmd::Status);
    m.panel.open(0.0);
    if !shot {
        // At once, before the TV's language is asked (up to LOCALE_BUDGET at the first start).
        m.frame();
    }
    m.apply_language();
    if let Some((out, keys)) = m.opts.shot.clone() {
        m.shot(&out, &keys);
        return;
    }
    // The entrance from now, seen whole however long the start took.
    let now = m.now();
    m.panel.open(now);
    m.last_input = now;
    m.prebake_at = Some(now + PREBAKE_MS);
    m.run();
    log!("exit");
    if m.prefs.dirty {
        m.prefs.save();
    }
    // Textures first, while their renderer is alive: SDL_Quit destroys the renderer and frees every
    // texture it holds, and a Tex dropped after that frees one twice.
    drop(m);
    unsafe {
        sdl::SDL_DestroyRenderer(ren);
        sdl::SDL_DestroyWindow(win);
        sdl::SDL_Quit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn command_line() {
        let o = parse_args(&args(&[r#"{"x":1}"#]));
        assert!(o.sim.is_none() && o.shot.is_none());
        let o =
            parse_args(&args(&["--sim", "fixtures", "--noroot", "--disc", "audio", "--shot", "x.png", "D", "T500"]));
        assert_eq!(o.sim.as_deref(), Some("fixtures"));
        assert!(o.noroot);
        assert_eq!(o.disc.as_deref(), Some("audio"));
        assert_eq!(o.shot, Some(("x.png".into(), args(&["D", "T500"]))));
    }

    #[test]
    fn notify_lines() {
        let text = notify_text();
        for k in ["udf=", "iso=", "video=", "audio=", "unnamed="] {
            assert_eq!(text.lines().filter(|l| l.starts_with(k)).count(), 1, "{k}: {text}");
        }
        assert!(text.contains("{label}") && text.contains("{n}"), "{text}");
    }
}
