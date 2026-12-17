//! The panel in the top-left corner, after LG's Quick Settings and webocu-shades': a header with the
//! settings, eject and close buttons, a wide tile with the disc (what it is, where its files are),
//! then tiles of two columns: Auto-mount and Start with TV, which dvd.sh switches as root on the TV,
//! the disc notification (a setting), and the drive's name.
//!
//! The remote: the arrows move the focus, OK presses a button or switches a toggle, Back closes the
//! app. The pointer: hovering moves the focus, a click is OK, a click beside the panel closes the app.

use crate::disc::{self, Disc};
use crate::ease;
use crate::prefs::{on_accent, Palette, Prefs};
use crate::sdl::FRect;
use crate::strings::t;
use crate::tv::Switches;
use crate::ui::{contains, rect, Ui, LAYOUT_H, LAYOUT_W, NO_TF, W400, W600, W700};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Settings,
    Eject,
    Quit,
    Watch,
    Boot,
    Notify,
}

use Item::*;

/// The focus moves over these rows; the drive's tile (beside Notify) takes none.
const ROWS: &[&[Item]] = &[&[Settings, Eject, Quit], &[Watch, Boot], &[Notify]];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

/// What a key or the pointer asked for, for the app to act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    None,
    /// The focus moved: draw again.
    Moved,
    /// The Settings window.
    Settings,
    /// ⏏: out with the disc (or in with the tray, when it is open).
    Eject,
    /// Auto-mount and Start with TV, asked to switch (through root: the app shows them switched when
    /// dvd.sh says so).
    Watch,
    Boot,
    /// The disc notification switched (a setting).
    Notify,
    /// Back, ✕ or a click beside the panel: the app ends.
    Quit,
}

// The layout, at 1920×1080.
const X0: f32 = 48.0;
const Y0: f32 = 48.0;
const W: f32 = 600.0;
const PAD: f32 = 24.0;
const GAP: f32 = 16.0;
const HEAD_H: f32 = 64.0;
const DISC_H: f32 = 156.0;
const TILE_H: f32 = 124.0;
const TILE_R: f32 = 20.0;
const ENTER_MS: f32 = 240.0;
const FADE_MS: f32 = 200.0;

/// What the panel shows of the TV.
#[derive(Clone, Copy, Debug, Default)]
pub struct View<'a> {
    /// state.json (None until it is read).
    pub disc: Option<&'a Disc>,
    /// What dvd.sh said of Auto-mount and Start with TV (None until it answered).
    pub switches: Option<Switches>,
    /// root is to be had: None until dvd.sh answered.
    pub root: Option<bool>,
    /// A dvd.sh call is on its way for these.
    pub watch_busy: bool,
    pub boot_busy: bool,
    pub eject_busy: bool,
}

impl View<'_> {
    fn tray_open(&self) -> bool {
        self.disc.is_some_and(|d| d.kind == "open")
    }

    /// ⏏ can do something: there is a drive, root, and nothing on its way.
    fn eject_live(&self) -> bool {
        self.disc.is_some_and(Disc::present) && self.root != Some(false) && !self.eject_busy
    }
}

pub struct Panel {
    row: usize,
    col: usize,
    /// The column the focus goes back to on a row of two.
    col_mem: usize,
    /// Where the last frame put each item, for the pointer.
    targets: Vec<(Item, FRect)>,
    area: FRect,
    /// When the entrance started.
    open_at: f32,
}

impl Default for Panel {
    fn default() -> Self {
        Panel { row: 1, col: 0, col_mem: 0, targets: Vec::new(), area: rect(X0, Y0, W, 0.0), open_at: 0.0 }
    }
}

fn place(item: Item) -> (usize, usize) {
    for (r, row) in ROWS.iter().enumerate() {
        if let Some(c) = row.iter().position(|i| *i == item) {
            return (r, c);
        }
    }
    (1, 0)
}

impl Panel {
    pub fn focus(&self) -> Item {
        ROWS[self.row][self.col]
    }

    /// The panel comes out: the focus on Auto-mount.
    pub fn open(&mut self, now: f32) {
        self.open_on(now, Watch);
    }

    /// The panel comes out with the focus on `item` (⚙, back from Settings).
    pub fn open_on(&mut self, now: f32, item: Item) {
        let (row, col) = place(item);
        *self =
            Panel { row, col, col_mem: col, targets: std::mem::take(&mut self.targets), area: self.area, open_at: now };
    }

    /// Where the panel ends on the right, for what is drawn beside it.
    pub fn right(&self) -> f32 {
        X0 + W
    }

    pub fn animating(&self, now: f32) -> bool {
        now < self.open_at + ENTER_MS
    }

    fn go(&mut self, d: i64) -> Act {
        let row = (self.row as i64 + d).clamp(0, ROWS.len() as i64 - 1) as usize;
        if row == self.row {
            return Act::None;
        }
        self.row = row;
        self.col = self.col_mem.min(ROWS[row].len() - 1);
        Act::Moved
    }

    fn side(&mut self, d: i64) -> Act {
        let col = (self.col as i64 + d).clamp(0, ROWS[self.row].len() as i64 - 1) as usize;
        if col == self.col {
            return Act::None;
        }
        self.col = col;
        // The header's three buttons do not set the column the tiles go back to.
        if self.row > 0 {
            self.col_mem = col;
        }
        Act::Moved
    }

    pub fn key(&mut self, k: Key, p: &mut Prefs) -> Act {
        match k {
            Key::Up => self.go(-1),
            Key::Down => self.go(1),
            Key::Left => self.side(-1),
            Key::Right => self.side(1),
            Key::Ok => activate(self.focus(), p),
            Key::Back => Act::Quit,
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Item> {
        self.targets.iter().find(|(_, r)| contains(r, x, y)).map(|(i, _)| *i)
    }

    /// The pointer at (`x`, `y`), and whether it clicked there.
    pub fn pointer(&mut self, x: f32, y: f32, click: bool, p: &mut Prefs) -> Act {
        let Some(item) = self.hit(x, y) else {
            return if click && !contains(&self.area, x, y) { Act::Quit } else { Act::None };
        };
        let mut act = Act::None;
        if item != self.focus() {
            let (row, col) = place(item);
            (self.row, self.col) = (row, col);
            if row > 0 {
                self.col_mem = col;
            }
            act = Act::Moved;
        }
        if click {
            activate(item, p)
        } else {
            act
        }
    }

    // ------------------------------------------------------------------ drawing ---

    pub fn draw(&mut self, ui: &mut Ui, p: &Prefs, now: f32, v: View) {
        let pal = ui.pal;
        let inner = W - 2.0 * PAD;
        let h = PAD + HEAD_H + GAP + DISC_H + GAP + 2.0 * TILE_H + GAP + PAD;
        self.area = rect(X0, Y0, W, h);
        let (tf, alpha) = entrance(p.choice("appEffect"), now - self.open_at, h);
        ui.set_tf(tf);
        ui.panel_back(self.area, 28.0, alpha);
        self.targets.clear();
        let focus = self.focus();

        // The header: the name, a line on what the focused button does (else Auto-mount), the buttons.
        let (x, y) = (X0 + PAD, Y0 + PAD);
        let buttons_w = 3.0 * HEAD_H + 2.0 * GAP;
        let title = ui.ellipsize(&t("app.title"), 36.0, W700, inner - buttons_w - GAP);
        ui.put(&title, 36.0, W700, x, y + 34.0, pal.text, alpha);
        let line = match focus {
            Settings => t("btn.settings"),
            Eject if v.tray_open() => t("btn.close"),
            Eject => t("btn.eject"),
            Quit => t("btn.quit"),
            _ => match v.switches {
                Some(s) => format!("{}: {}", t("tile.watch"), t(if s.watch { "state.on" } else { "state.off" })),
                None => String::new(),
            },
        };
        let line = ui.ellipsize(&line, 22.0, W400, inner - buttons_w - GAP);
        ui.put(&line, 22.0, W400, x, y + 60.0, pal.dim, alpha);
        let quit = rect(X0 + W - PAD - HEAD_H, y, HEAD_H, HEAD_H);
        let eject = rect(quit.x - GAP - HEAD_H, y, HEAD_H, HEAD_H);
        let settings = rect(eject.x - GAP - HEAD_H, y, HEAD_H, HEAD_H);
        for (item, r) in [(Settings, settings), (Eject, eject), (Quit, quit)] {
            ui.rrect(r, r.h / 2.0, 0.0, if focus == item { pal.tile_hot } else { pal.tile }, alpha);
            let (glyph, size) = match item {
                Settings => ("app", 34.0),
                Eject => ("eject", 36.0),
                _ => ("x", 32.0),
            };
            let live = item != Eject || v.eject_live();
            let g = rect(r.x + (r.w - size) / 2.0, r.y + (r.h - size) / 2.0, size, size);
            ui.glyph(glyph, g, if live { pal.text } else { pal.mute }, alpha);
            self.ring(ui, &pal, item, r, r.h / 2.0, alpha);
            self.targets.push((item, r));
        }

        // The disc: a glyph, what it is, and where its files are.
        let card = rect(x, y + HEAD_H + GAP, inner, DISC_H);
        ui.rrect(card, 24.0, 0.0, pal.tile, alpha);
        let mounted = v.disc.is_some_and(|d| d.mounted);
        let g = 64.0;
        let gr = rect(card.x + 24.0, card.y + (DISC_H - g) / 2.0, g, g);
        if mounted {
            ui.rrect(rect(gr.x - 8.0, gr.y - 8.0, g + 16.0, g + 16.0), (g + 16.0) / 2.0, 0.0, pal.accent, alpha);
        }
        ui.glyph("disc", gr, if mounted { on_accent(pal.accent) } else { pal.dim }, alpha);
        let tx = gr.x + g + 32.0;
        let tw = card.x + card.w - 24.0 - tx;
        let head = if v.eject_busy { t("disc.ejecting") } else { disc::headline(v.disc) };
        let px = [32.0, 28.0, 24.0].into_iter().find(|px| ui.measure(&head, *px, W600) <= tw).unwrap_or(24.0);
        let head = ui.ellipsize(&head, px, W600, tw);
        let present = v.disc.is_some_and(|d| d.present());
        ui.put(&head, px, W600, tx, card.y + 58.0, if present { pal.text } else { pal.dim }, alpha);
        let details = disc::details(v.disc);
        for (i, l) in details.lines().take(2).enumerate() {
            let l = ui.ellipsize(l, 21.0, W400, tw);
            let colour = if i == 1 && mounted { pal.text } else { pal.dim };
            ui.put(&l, 21.0, W400, tx, card.y + 94.0 + i as f32 * 30.0, colour, alpha);
        }

        // The tiles: Auto-mount, Start with TV; the notification, the drive.
        let tw = (inner - GAP) / 2.0;
        let ty = card.y + DISC_H + GAP;
        for (item, r) in [
            (Watch, rect(x, ty, tw, TILE_H)),
            (Boot, rect(x + tw + GAP, ty, tw, TILE_H)),
            (Notify, rect(x, ty + TILE_H + GAP, tw, TILE_H)),
        ] {
            self.switch_tile(ui, p, item, r, alpha, v);
            self.targets.push((item, r));
        }
        drive_tile(ui, rect(x + tw + GAP, ty + TILE_H + GAP, tw, TILE_H), alpha, v);
        ui.set_tf(NO_TF);
    }

    /// The focus ring round an item.
    fn ring(&self, ui: &mut Ui, pal: &Palette, item: Item, r: FRect, radius: f32, alpha: f32) {
        if self.focus() == item {
            ui.rrect(r, radius, 3.0, pal.focus, alpha);
        }
    }

    fn switch_tile(&self, ui: &mut Ui, p: &Prefs, item: Item, r: FRect, alpha: f32, v: View) {
        let pal = ui.pal;
        let focused = self.focus() == item;
        ui.rrect(r, TILE_R, 0.0, if focused { pal.tile_hot } else { pal.tile }, alpha);
        let title = t(match item {
            Watch => "tile.watch",
            Boot => "tile.boot",
            _ => "tile.notify",
        });
        let (x, w) = (r.x + 20.0, r.w - 40.0);
        tile_title(ui, &title, x, r.y + 36.0, w, pal.dim, alpha);
        // On or off, and whether that is what the TV has now (else it is drawn faint).
        let rooted = v.root != Some(false);
        let (on, live) = match item {
            Watch => (v.switches.is_some_and(|s| s.watch), rooted && v.switches.is_some() && !v.watch_busy),
            Boot => (v.switches.is_some_and(|s| s.boot), rooted && v.switches.is_some() && !v.boot_busy),
            _ => (p.on("notify"), true),
        };
        let value = t(if on { "state.on" } else { "state.off" });
        let value = ui.ellipsize(&value, 32.0, W600, w - 76.0);
        ui.put(&value, 32.0, W600, x, r.y + 80.0, if live { pal.text } else { pal.mute }, alpha);
        let (sw, sh) = (60.0, 32.0);
        let s = rect(x + w - sw, r.y + 54.0, sw, sh);
        ui.rrect(s, sh / 2.0, 0.0, if on { pal.accent } else { pal.track }, alpha * if live { 1.0 } else { 0.5 });
        let kd = sh - 8.0;
        let kx = s.x + 4.0 + if on { sw - 8.0 - kd } else { 0.0 };
        ui.rrect(rect(kx, s.y + 4.0, kd, kd), kd / 2.0, 0.0, pal.knob, alpha);
        self.ring(ui, &pal, item, r, TILE_R, alpha);
    }
}

/// OK on an item.
fn activate(item: Item, p: &mut Prefs) -> Act {
    match item {
        Settings => Act::Settings,
        Eject => Act::Eject,
        Quit => Act::Quit,
        Watch => Act::Watch,
        Boot => Act::Boot,
        Notify => {
            p.toggle("notify");
            Act::Notify
        }
    }
}

/// The drive's tile: its name, two lines when it needs them. It takes no focus.
fn drive_tile(ui: &mut Ui, r: FRect, alpha: f32, v: View) {
    let pal = ui.pal;
    ui.rrect(r, TILE_R, 0.0, pal.tile, alpha);
    let (x, w) = (r.x + 20.0, r.w - 40.0);
    tile_title(ui, &t("tile.drive"), x, r.y + 36.0, w, pal.dim, alpha);
    let (name, live) = disc::drive_name(v.disc);
    let colour = if live { pal.text } else { pal.mute };
    if ui.measure(&name, 26.0, W600) <= w {
        ui.put(&name, 26.0, W600, x, r.y + 80.0, colour, alpha);
        return;
    }
    let lines = ui.wrap(&name, 20.0, W600, w);
    for (i, l) in lines.iter().take(2).enumerate() {
        let l = if i == 1 && lines.len() > 2 { ui.ellipsize(&lines[1..].join(" "), 20.0, W600, w) } else { l.clone() };
        ui.put(&l, 20.0, W600, x, r.y + 72.0 + i as f32 * 27.0, colour, alpha);
    }
}

/// A tile's name: smaller before it is cut (some languages' names are long).
fn tile_title(ui: &mut Ui, s: &str, x: f32, base: f32, w: f32, colour: crate::paint::Colour, alpha: f32) {
    let px = [22.0, 20.0, 18.0].into_iter().find(|px| ui.measure(s, *px, W400) <= w).unwrap_or(18.0);
    let s = ui.ellipsize(s, px, W400, w);
    ui.put(&s, px, W400, x, base, colour, alpha);
}

/// Where the entrance has the panel `t` ms after it began (Appearance -> Entrance effect, as
/// webocu-dock's): translation, scale and the scale's origin, and its opacity. The panel comes from
/// behind its edge (the left) by default; from the right, the top or the bottom; or fades, or grows a
/// little from its edge. `h`: the panel's height.
fn entrance(effect: &str, t: f32, h: f32) -> ([f32; 5], f32) {
    if effect == "none" {
        return (NO_TF, 1.0);
    }
    let k = 1.0 - ease::out_quart((t / ENTER_MS).clamp(0.0, 1.0));
    let alpha = (t / FADE_MS).clamp(0.0, 1.0);
    let tf = match effect {
        "opposite" => [(LAYOUT_W - X0) * k, 0.0, 1.0, 0.0, 0.0],
        "top" => [0.0, -(h + Y0) * k, 1.0, 0.0, 0.0],
        "bottom" => [0.0, (LAYOUT_H - Y0) * k, 1.0, 0.0, 0.0],
        "fade" => NO_TF,
        "pop" => [0.0, 0.0, 1.0 - 0.15 * k, X0, Y0 + h / 2.0],
        _ => [-(W + X0) * k, 0.0, 1.0, 0.0, 0.0],
    };
    (tf, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs;

    fn panel() -> (Panel, Prefs) {
        let mut pn = Panel::default();
        pn.open(0.0);
        (pn, Prefs::load(None))
    }

    #[test]
    fn opens_on_auto_mount() {
        let (mut pn, _) = panel();
        assert_eq!(pn.focus(), Watch);
        pn.open_on(0.0, Settings);
        assert_eq!(pn.focus(), Settings, "back from Settings: on ⚙");
    }

    #[test]
    fn focus_moves_over_the_rows() {
        let (mut pn, mut p) = panel();
        assert_eq!(pn.key(Key::Right, &mut p), Act::Moved);
        assert_eq!(pn.focus(), Boot);
        assert_eq!(pn.key(Key::Right, &mut p), Act::None, "the right end");
        assert_eq!(pn.key(Key::Down, &mut p), Act::Moved);
        assert_eq!(pn.focus(), Notify, "the drive's tile takes no focus");
        assert_eq!(pn.key(Key::Down, &mut p), Act::None, "the bottom");
        pn.key(Key::Up, &mut p);
        assert_eq!(pn.focus(), Boot, "the column remembered");
        pn.key(Key::Up, &mut p);
        assert_eq!(pn.focus(), Eject, "the header's middle");
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.focus(), Quit);
        pn.key(Key::Down, &mut p);
        assert_eq!(pn.focus(), Boot, "the tiles' column, not the header's");
        assert_eq!(pn.key(Key::Back, &mut p), Act::Quit, "Back closes the app");
    }

    #[test]
    fn buttons_and_switches() {
        let (mut pn, mut p) = panel();
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Watch);
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Boot);
        pn.key(Key::Down, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Notify);
        assert!(!p.on("notify"), "a setting: switched at once");
        pn.open_on(0.0, Settings);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Settings);
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Eject);
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Quit);
    }

    #[test]
    fn pointer() {
        let (mut pn, mut p) = panel();
        let boot = rect(356.0, 400.0, 268.0, TILE_H);
        pn.targets = vec![(Watch, rect(72.0, 400.0, 268.0, TILE_H)), (Boot, boot)];
        pn.area = rect(X0, Y0, W, 700.0);
        assert_eq!(pn.pointer(400.0, 420.0, false, &mut p), Act::Moved);
        assert_eq!(pn.focus(), Boot);
        assert_eq!(pn.pointer(400.0, 420.0, false, &mut p), Act::None, "still there");
        assert_eq!(pn.pointer(400.0, 420.0, true, &mut p), Act::Boot);
        assert_eq!(pn.pointer(600.0, 650.0, true, &mut p), Act::None, "inside the panel, on nothing");
        assert_eq!(pn.pointer(1200.0, 700.0, true, &mut p), Act::Quit, "beside the panel");
    }

    #[test]
    fn entrances() {
        for e in prefs::EFFECTS {
            let (tf, alpha) = entrance(e, ENTER_MS, 800.0);
            assert_eq!((tf[0], tf[1], tf[2], alpha), (0.0, 0.0, 1.0, 1.0), "{e}: in place at the end");
        }
        let at = |e| entrance(e, 0.0, 800.0);
        assert_eq!(at("edge"), ([-(W + X0), 0.0, 1.0, 0.0, 0.0], 0.0), "behind the left edge");
        assert!(at("opposite").0[0] >= LAYOUT_W - X0, "behind the right edge");
        assert_eq!(at("fade"), (NO_TF, 0.0));
        assert_eq!(at("none"), (NO_TF, 1.0), "at once");
    }

    #[test]
    fn eject_needs_a_drive_and_root() {
        let d = disc::sample("udf", true).unwrap();
        let mut v = View { disc: Some(&d), root: Some(true), ..View::default() };
        assert!(v.eject_live());
        v.eject_busy = true;
        assert!(!v.eject_live(), "on its way already");
        v.eject_busy = false;
        v.root = Some(false);
        assert!(!v.eject_live(), "no root");
        let none = disc::sample("nodrive", true).unwrap();
        let v = View { disc: Some(&none), root: Some(true), ..View::default() };
        assert!(!v.eject_live(), "no drive");
        let open = disc::sample("open", true).unwrap();
        assert!(View { disc: Some(&open), ..View::default() }.tray_open());
    }
}
