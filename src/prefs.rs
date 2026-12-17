//! The settings: one table of every option (its kind and default) and the values the user chose, kept
//! as JSON in the app's data folder on the TV (/media/developer is writable from the Developer Mode
//! jail and outlives a reinstall). The watcher (scripts/dvd.sh, as root) reads `notify` there, and
//! notify.txt beside it: the texts of its toasts in the app's language, which the app writes. The
//! TV's language is the app's own bookkeeping, not an option. Auto-mount and Start with TV are not
//! settings either: dvd.sh says what they are on the TV.

use crate::paint::Colour;
use serde_json::{Map, Value};

pub enum Kind {
    Toggle(bool),
    /// The values, the default, and how a value is labelled: the key `<prefix>.<value>`, or "" for
    /// the value itself.
    Choice(&'static [&'static str], &'static str, &'static str),
    /// min, max, step, default
    Slider(i64, i64, i64, i64),
}

/// An option: its key, the label and hint of its row in Settings (empty for the panel's own, which
/// the panel labels itself), its kind.
pub struct Opt {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}

macro_rules! opt {
    ($key:literal, $kind:expr) => {
        Opt { key: $key, label: "", hint: "", kind: $kind }
    };
    ($key:literal, $label:literal, $hint:literal, $kind:expr) => {
        Opt { key: $key, label: $label, hint: $hint, kind: $kind }
    };
}
use Kind::*;

/// The app's languages; `auto` is the TV's (Prefs::language).
pub const LANGUAGES: &[&str] = &["auto", "en", "ru", "de", "es", "fr", "pl", "sr", "uk"];

/// The panel's entrance, as webocu-dock's.
pub const EFFECTS: &[&str] = &["edge", "opposite", "top", "bottom", "fade", "pop", "none"];

/// Appearance -> Close after, seconds without a key.
pub const AUTO_HIDE: &[&str] = &["10", "20", "30", "60", "120", "300"];

/// Where Prefs::language keeps the TV's language it found.
const TV_LANGUAGE: &str = "tvLanguage";

pub static OPTS: &[Opt] = &[
    // A TV toast when the watcher mounts a disc (dvd.sh greps for "notify":false).
    opt!("notify", Toggle(true)),
    // Settings (the window behind the panel's ⚙), as in webocu-dock.
    opt!("appLanguage", "app.language", "app.language.hint", Choice(LANGUAGES, "auto", "lang")),
    opt!("appDarkMode", "app.darkMode", "app.darkMode.hint", Toggle(true)),
    opt!("appContrast", "app.contrast", "app.contrast.hint", Toggle(false)),
    opt!("appAccent", "app.accent", "app.accent.hint", Choice(ACCENT_NAMES, "amber", "accent")),
    opt!("appTransparency", "app.transparency", "app.transparency.hint", Slider(0, 70, 5, 0)),
    opt!("appEffect", "app.effect", "app.effect.hint", Choice(EFFECTS, "edge", "app.effect")),
    opt!("appAutoHide", "app.autoHide", "app.autoHide.hint", Choice(AUTO_HIDE, "60", "#sec")),
];

pub fn opt(key: &str) -> &'static Opt {
    OPTS.iter().find(|o| o.key == key).unwrap_or_else(|| panic!("no option {key}"))
}

/// The accent colours, as webocu-dock has them.
pub const ACCENT_NAMES: &[&str] = &[
    "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "azure", "blue", "violet",
    "purple", "orchid", "magenta", "pink", "gray", "silver", "slate", "white", "black", "crimson", "gold", "mint",
    "sky", "indigo", "rose", "coral",
];
const ACCENT_RGB: [u32; 28] = [
    0xff3b30, 0xff7a1a, 0xffab00, 0xffd400, 0xc6e300, 0x3ddc57, 0x00c88a, 0x00bfae, 0x00d5ff, 0x1f8dff, 0x4560ff,
    0x7a5cff, 0xa855f7, 0xd946ef, 0xf21b9c, 0xff5c8a, 0x9ca3af, 0xd1d5db, 0x64748b, 0xf5f5f5, 0x1f1f1f, 0xdc2626,
    0xf59e0b, 0x10b981, 0x0ea5e9, 0x6366f1, 0xf43f5e, 0xfb7185,
];

/// An accent's colour; an unknown name is amber, the default.
pub fn accent_rgb(name: &str) -> Colour {
    let i = ACCENT_NAMES.iter().position(|n| *n == name).unwrap_or(2);
    let v = ACCENT_RGB[i];
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}

/// What draws over the accent (the lit ⏻): near-black on a light accent, white on a dark one.
pub fn on_accent(c: Colour) -> Colour {
    let l = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if l >= 140.0 {
        [16, 20, 28, 255]
    } else {
        [255, 255, 255, 255]
    }
}

/// The colours of a theme: webocu-dock's (the web panels' CSS variables), with the panel's tiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub panel1: Colour,
    pub panel2: Colour,
    pub rail: Colour,
    pub tile: Colour,
    pub tile_hot: Colour,
    pub text: Colour,
    pub dim: Colour,
    pub mute: Colour,
    /// Text on the focused row (on the accent, in the contrast themes).
    pub hot: Colour,
    pub line: Colour,
    pub focus: Colour,
    pub hover: Colour,
    pub hover_soft: Colour,
    pub track: Colour,
    pub track_hot: Colour,
    pub knob: Colour,
    pub toast: Colour,
    /// The dialog: what dims the window behind it, and its red Confirm.
    pub scrim: Colour,
    pub danger_bg: Colour,
    pub danger_text: Colour,
    pub accent: Colour,
    pub dark: bool,
    pub contrast: bool,
}

/// The red of the dialog's Confirm, as webocu-dock's.
pub const DANGER: Colour = [0xe0, 0x57, 0x4d, 255];

const fn a(r: u8, g: u8, b: u8, alpha: f32) -> Colour {
    [r, g, b, (alpha * 255.0 + 0.5) as u8]
}

impl Palette {
    pub fn new(dark: bool, contrast: bool, accent: Colour) -> Palette {
        let (k, w) = ([0, 0, 0, 255], [255, 255, 255, 255]);
        match (dark, contrast) {
            (true, false) => Palette {
                // A little more see-through than dock's: the panel lies over the picture.
                panel1: a(16, 20, 28, 0.9),
                panel2: a(10, 13, 19, 0.94),
                rail: a(8, 10, 15, 0.6),
                tile: a(255, 255, 255, 0.08),
                tile_hot: a(255, 255, 255, 0.16),
                text: [0xf2, 0xf5, 0xf9, 255],
                dim: [0x9a, 0xa4, 0xb4, 255],
                mute: [0x66, 0x70, 0x7f, 255],
                hot: w,
                line: a(255, 255, 255, 0.08),
                focus: w,
                hover: a(255, 255, 255, 0.1),
                hover_soft: a(255, 255, 255, 0.08),
                track: a(255, 255, 255, 0.2),
                track_hot: a(255, 255, 255, 0.32),
                knob: w,
                toast: a(5, 7, 11, 0.88),
                scrim: a(3, 5, 8, 0.62),
                danger_bg: a(224, 87, 77, 0.22),
                danger_text: [0xff, 0xd9, 0xd5, 255],
                accent,
                dark,
                contrast,
            },
            (false, false) => Palette {
                panel1: a(245, 247, 250, 0.95),
                panel2: a(232, 236, 242, 0.97),
                rail: a(216, 222, 232, 0.72),
                tile: a(16, 22, 32, 0.06),
                tile_hot: a(16, 22, 32, 0.12),
                text: [0x10, 0x16, 0x20, 255],
                dim: [0x46, 0x50, 0x5f, 255],
                mute: [0x6b, 0x74, 0x80, 255],
                hot: k,
                line: a(16, 22, 32, 0.12),
                focus: [0x10, 0x16, 0x1f, 255],
                hover: a(16, 22, 32, 0.1),
                hover_soft: a(16, 22, 32, 0.07),
                track: a(16, 22, 32, 0.22),
                track_hot: a(16, 22, 32, 0.34),
                knob: w,
                toast: a(247, 249, 252, 0.94),
                scrim: a(16, 22, 32, 0.42),
                danger_bg: a(224, 87, 77, 0.18),
                danger_text: [0x7d, 0x1a, 0x12, 255],
                accent,
                dark,
                contrast,
            },
            // High contrast: black on white or white on black, the focus in the accent.
            _ => {
                let (bg, fg) = if dark { (k, w) } else { (w, k) };
                let fg_a = |alpha: f32| [fg[0], fg[1], fg[2], (alpha * 255.0 + 0.5) as u8];
                Palette {
                    panel1: bg,
                    panel2: bg,
                    rail: bg,
                    tile: fg_a(0.12),
                    tile_hot: fg_a(0.24),
                    text: fg,
                    dim: fg,
                    mute: if dark { [0xd0, 0xd0, 0xd0, 255] } else { [0x30, 0x30, 0x30, 255] },
                    hot: k,
                    line: if dark { a(255, 255, 255, 0.4) } else { a(0, 0, 0, 0.55) },
                    focus: accent,
                    hover: accent,
                    hover_soft: accent,
                    track: if dark { a(255, 255, 255, 0.45) } else { a(0, 0, 0, 0.5) },
                    track_hot: if dark { a(255, 255, 255, 0.7) } else { a(0, 0, 0, 0.75) },
                    knob: if dark { w } else { k },
                    toast: bg,
                    scrim: if dark { a(0, 0, 0, 0.8) } else { a(255, 255, 255, 0.8) },
                    danger_bg: [0x7d, 0x1a, 0x12, 255],
                    danger_text: w,
                    accent,
                    dark,
                    contrast,
                }
            }
        }
    }
}

pub struct Prefs {
    map: Map<String, Value>,
    path: Option<String>,
    /// Changed since the last save.
    pub dirty: bool,
}

impl Prefs {
    /// The settings in `path` (none: defaults that are never saved, as in screenshots).
    pub fn load(path: Option<String>) -> Prefs {
        let map = path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Prefs { map, path, dirty: false }
    }

    /// The same settings, never written back (screenshots read a prefs file and leave it alone).
    pub fn without_file(self) -> Prefs {
        Prefs { path: None, ..self }
    }

    /// Writes the file whole (a new file renamed over the old one).
    pub fn save(&mut self) {
        self.dirty = false;
        let Some(path) = &self.path else { return };
        if let Some(dir) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = format!("{path}.new");
        let text = Value::Object(self.map.clone()).to_string();
        if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)) {
            crate::log!("settings {path}: {e}");
        }
    }

    pub fn set(&mut self, key: &str, v: Value) {
        if self.map.get(key) != Some(&v) {
            self.map.insert(key.to_string(), v);
            self.dirty = true;
        }
    }

    pub fn remove(&mut self, key: &str) {
        if self.map.remove(key).is_some() {
            self.dirty = true;
        }
    }

    /// General -> Reset settings: everything back to the defaults.
    pub fn reset(&mut self) {
        self.map.clear();
        self.dirty = true;
    }

    /// The language to show: the chosen one, or for `auto` the TV's, asked once (`detect`) and kept
    /// under `tvLanguage`, English when the TV could not tell quickly.
    pub fn language(&mut self, detect: impl FnOnce() -> Result<String, String>) -> &'static str {
        let choice = self.choice("appLanguage");
        if choice != "auto" {
            self.remove(TV_LANGUAGE);
            return choice;
        }
        let kept = self.map.get(TV_LANGUAGE).and_then(Value::as_str);
        if let Some(code) = kept.and_then(|k| crate::strings::LANGS.iter().copied().find(|l| *l == k)) {
            return code;
        }
        let code = match detect() {
            Ok(tag) => {
                crate::log!("TV language {tag}");
                crate::strings::from_locale(&tag)
            }
            Err(e) => {
                crate::log!("TV language unknown, English: {e}");
                "en"
            }
        };
        self.set(TV_LANGUAGE, code.into());
        code
    }

    pub fn on(&self, key: &str) -> bool {
        let Toggle(def) = opt(key).kind else { panic!("{key} is no toggle") };
        self.map.get(key).and_then(Value::as_bool).unwrap_or(def)
    }

    /// The stored value when it is one of the option's, else its default.
    pub fn choice(&self, key: &str) -> &'static str {
        let Choice(values, def, _) = opt(key).kind else { panic!("{key} is no choice") };
        let stored = self.map.get(key).and_then(Value::as_str);
        stored.and_then(|s| values.iter().copied().find(|v| *v == s)).unwrap_or(def)
    }

    /// The stored number held to the slider's range and steps.
    pub fn num(&self, key: &str) -> i64 {
        let Slider(min, max, step, def) = opt(key).kind else { panic!("{key} is no slider") };
        match self.map.get(key).and_then(Value::as_f64) {
            Some(v) => (min + ((v - min as f64) / step as f64).round() as i64 * step).clamp(min, max),
            None => def,
        }
    }

    /// Appearance -> Close after, milliseconds.
    pub fn auto_hide_ms(&self) -> f32 {
        self.choice("appAutoHide").parse::<f32>().unwrap_or(60.0) * 1000.0
    }

    pub fn palette(&self) -> Palette {
        Palette::new(self.on("appDarkMode"), self.on("appContrast"), accent_rgb(self.choice("appAccent")))
    }

    /// How opaque the panels are (Settings → Appearance → Transparency), 0.3..1.
    pub fn opacity(&self) -> f32 {
        (100 - self.num("appTransparency")) as f32 / 100.0
    }

    pub fn toggle(&mut self, key: &str) {
        let v = !self.on(key);
        self.set(key, v.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_validation() {
        let mut p = Prefs::load(None);
        assert!(p.on("notify"));
        assert_eq!(p.opacity(), 1.0, "opaque until asked");
        p.set("appTransparency", serde_json::json!(12));
        assert_eq!(p.num("appTransparency"), 10);
        p.set("appTransparency", serde_json::json!(95));
        assert_eq!(p.opacity(), 0.3, "held to 70%");
        p.set("appAccent", "beige".into());
        assert_eq!(p.choice("appAccent"), "amber", "an unknown value is the default");
        assert_eq!((p.choice("appEffect"), p.auto_hide_ms()), ("edge", 60_000.0));
        p.set("appAutoHide", "10".into());
        assert_eq!(p.auto_hide_ms(), 10_000.0);
        for o in OPTS {
            match o.kind {
                Choice(values, def, _) => assert!(values.contains(&def), "{}", o.key),
                Slider(min, max, step, def) => {
                    assert!(min <= def && def <= max && (def - min) % step == 0, "{}", o.key)
                }
                Toggle(_) => {}
            }
        }
    }

    #[test]
    fn language_once() {
        let mut p = Prefs::load(None);
        assert_eq!(p.language(|| Ok("uk-UA".into())), "uk");
        assert_eq!(p.language(|| panic!("asked again")), "uk", "kept");
        p.set("appLanguage", "de".into());
        assert_eq!(p.language(|| panic!("not asked for a chosen language")), "de");
    }

    #[test]
    fn themes() {
        let mut p = Prefs::load(None);
        let dark = p.palette();
        assert!(dark.dark && !dark.contrast);
        assert_eq!(dark.accent, [0xff, 0xab, 0x00, 255], "amber");
        assert_eq!(dark.tile, [255, 255, 255, 20]);
        p.set("appDarkMode", false.into());
        p.set("appAccent", "teal".into());
        let light = p.palette();
        assert!(!light.dark);
        assert_eq!(light.text, [0x10, 0x16, 0x20, 255]);
        assert_eq!(light.accent, accent_rgb("teal"));
        p.set("appContrast", true.into());
        let hc = p.palette();
        assert_eq!((hc.panel1, hc.text, hc.focus), ([255; 4], [0, 0, 0, 255], accent_rgb("teal")));
        assert_eq!(accent_rgb("nope"), accent_rgb("amber"));
        assert_eq!(ACCENT_NAMES.len(), ACCENT_RGB.len());
        assert_eq!(on_accent(accent_rgb("amber")), [16, 20, 28, 255]);
        assert_eq!(on_accent(accent_rgb("black")), [255; 4]);
    }

    #[test]
    fn reset_and_save() {
        let path = std::env::temp_dir().join(format!("dvd-prefs-{}.json", std::process::id()));
        let path = path.to_string_lossy().into_owned();
        let mut p = Prefs::load(Some(path.clone()));
        p.set("notify", false.into());
        p.set("appAccent", "teal".into());
        p.save();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(r#""notify":false"#), "dvd.sh greps for this: {text}");
        let mut q = Prefs::load(Some(path.clone()));
        assert!(!q.on("notify"));
        q.reset();
        assert!(q.on("notify") && q.dirty);
        assert_eq!(q.choice("appAccent"), "amber");
        let _ = std::fs::remove_file(path);
    }
}
