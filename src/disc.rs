//! The drive and its disc as scripts/dvd.sh last saw them: state.json in the app's data folder, which
//! the watcher (root) writes when something changes and the app reads without root. And the words
//! the panel has for it.

use crate::strings::{t, tf};
use serde_json::Value;

/// state.json, as dvd.sh writes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disc {
    /// The kernel has the drive (/dev/sr0).
    pub drive: bool,
    /// Vendor and model, from sysfs.
    pub model: String,
    /// `discfs probe`'s word: nodrive none open busy udf iso audio data.
    pub kind: String,
    /// The volume name (UDF or ISO 9660); may be empty.
    pub label: String,
    /// Bytes on a data disc.
    pub size: u64,
    /// Tracks on an audio CD.
    pub tracks: u32,
    /// A DVD-Video (VIDEO_TS on the mounted disc), and its titles.
    pub video: bool,
    pub titles: u32,
    pub mounted: bool,
    /// Where the disc is mounted.
    pub path: String,
    /// Why the disc would not mount (the helper's last line).
    pub error: String,
    /// The watcher runs (auto-mount).
    pub watch: bool,
}

impl Disc {
    pub fn parse(text: &str) -> Option<Disc> {
        let v: Value = serde_json::from_str(text).ok()?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
        let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        let kind = s("kind");
        if kind.is_empty() {
            return None;
        }
        Some(Disc {
            drive: b("drive"),
            model: s("model"),
            kind,
            label: s("label"),
            size: n("size"),
            tracks: n("tracks") as u32,
            video: b("video"),
            titles: n("titles") as u32,
            mounted: b("mounted"),
            path: s("path"),
            error: s("error"),
            watch: b("watch"),
        })
    }

    /// The disc can be mounted.
    pub fn readable(&self) -> bool {
        matches!(self.kind.as_str(), "udf" | "iso" | "audio")
    }

    /// The drive is there (⏏ and the tray are for it).
    pub fn present(&self) -> bool {
        self.drive && self.kind != "nodrive"
    }
}

/// Bytes as MB or GB (decimal, as discs are sold), with the language's decimal sign.
pub fn size_text(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    let mb = bytes as f64 / 1e6;
    let (key, n) =
        if mb >= 1000.0 { ("unit.gb", format!("{:.1}", mb / 1000.0)) } else { ("unit.mb", format!("{mb:.0}")) };
    let n = if t("unit.decimal") == "," { n.replace('.', ",") } else { n };
    tf(key, &[("n", &n)])
}

/// CD or DVD, by what fits: a CD holds at most 900 MB.
fn medium(bytes: u64) -> &'static str {
    if bytes > 900_000_000 {
        "DVD"
    } else {
        "CD"
    }
}

/// The big line of the disc's tile.
pub fn headline(d: Option<&Disc>) -> String {
    let Some(d) = d else { return t("disc.checking") };
    match d.kind.as_str() {
        _ if !d.drive => t("disc.nodrive"),
        "nodrive" => t("disc.nodrive"),
        "none" => t("disc.none"),
        "open" => t("disc.open"),
        "busy" => t("disc.busy"),
        "data" => t("disc.data"),
        "audio" => t("disc.audio"),
        _ if !d.label.is_empty() => d.label.clone(),
        _ if d.video => t("disc.video"),
        _ => t("disc.untitled"),
    }
}

/// The small line under it: what the disc is, then where its files are, or why they are not there.
pub fn details(d: Option<&Disc>) -> String {
    let Some(d) = d else { return String::new() };
    let what = match d.kind.as_str() {
        _ if !d.drive => return t("disc.nodrive.sub"),
        "nodrive" => return t("disc.nodrive.sub"),
        "none" | "open" => return t("disc.none.sub"),
        "busy" => return String::new(),
        "data" => return t("disc.data.sub"),
        "audio" => tf("disc.tracks", &[("n", &d.tracks.to_string())]),
        kind => {
            let fs = if kind == "udf" { "UDF" } else { "ISO 9660" };
            let mut parts = vec![if d.video { "DVD-Video".to_string() } else { medium(d.size).to_string() }];
            if d.video && d.titles > 0 {
                parts.push(tf("disc.titles", &[("n", &d.titles.to_string())]));
            }
            parts.push(size_text(d.size));
            parts.push(fs.to_string());
            parts.retain(|p| !p.is_empty());
            parts.join(" · ")
        }
    };
    let place = if d.mounted {
        tf("disc.mounted", &[("path", &d.path)])
    } else if !d.error.is_empty() {
        tf("disc.failed", &[("error", &d.error)])
    } else if d.watch {
        t("disc.mounting")
    } else {
        t("disc.notMounted")
    };
    format!("{what}\n{place}")
}

/// The drive's tile: its name, or that there is none.
pub fn drive_name(d: Option<&Disc>) -> (String, bool) {
    match d {
        Some(d) if d.present() && !d.model.is_empty() => (d.model.clone(), true),
        Some(d) if d.present() => (t("drive.unknown"), true),
        Some(_) => (t("drive.none"), false),
        None => ("…".into(), false),
    }
}

/// What the simulator's drive holds, by name (make shot DISC=..., the D<name> key).
pub fn sample(name: &str, watch: bool) -> Option<Disc> {
    let model = "HL-DT-ST DVDRAM GP57EB40".to_string();
    let path = "/tmp/usb/sr0/sr0".to_string();
    let mut d = Disc { drive: true, model, path, watch, ..Disc::default() };
    match name {
        "nodrive" => {
            d.drive = false;
            d.model.clear();
            d.kind = "nodrive".into();
        }
        "none" | "open" | "busy" | "data" => d.kind = name.into(),
        "udf" => {
            d.kind = "udf".into();
            d.label = "FAMILY PHOTOS 2019".into();
            d.size = 4_368_000_000;
        }
        "iso" => {
            d.kind = "iso".into();
            d.label = "BACKUP_CD".into();
            d.size = 654_000_000;
        }
        "video" => {
            d.kind = "udf".into();
            d.label = "THE_MOVIE".into();
            d.size = 7_912_000_000;
            d.video = true;
            d.titles = 12;
        }
        "audio" => {
            d.kind = "audio".into();
            d.tracks = 14;
        }
        "error" => {
            d.kind = "iso".into();
            d.label = "OLD_DISC".into();
            d.size = 512_000_000;
            d.error = "fuseiso: bad volume descriptor".into();
        }
        _ => return None,
    }
    d.mounted = watch && d.readable() && d.error.is_empty();
    Some(d)
}

/// The states the simulator steps through (keys 1-9 and 0).
pub const SAMPLES: &[&str] = &["nodrive", "none", "open", "busy", "udf", "iso", "video", "audio", "data", "error"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_what_dvd_sh_writes() {
        let text = r#"{"drive":true,"model":"HL-DT-ST DVDRAM GP57EB40","kind":"udf","label":"MY DISC","size":4700000000,"tracks":0,"video":false,"titles":0,"mounted":true,"path":"/tmp/usb/sr0/sr0","error":"","watch":true}"#;
        let d = Disc::parse(text).unwrap();
        assert_eq!(
            (d.kind.as_str(), d.label.as_str(), d.size, d.mounted, d.watch),
            ("udf", "MY DISC", 4_700_000_000, true, true)
        );
        assert!(d.readable() && d.present());
        assert_eq!(Disc::parse("{}"), None, "no kind: nothing known");
        assert_eq!(Disc::parse("not json"), None);
        let d = Disc::parse(r#"{"drive":false,"kind":"nodrive"}"#).unwrap();
        assert!(!d.present() && !d.readable());
    }

    // English: the language is global and the tests leave it alone.
    #[test]
    fn words() {
        assert_eq!(size_text(4_368_000_000), "4.4 GB");
        assert_eq!(size_text(654_000_000), "654 MB");
        assert_eq!(size_text(0), "");
        assert_eq!(headline(None), "Checking the drive…");
        let s = |n| sample(n, true);
        assert_eq!(headline(s("nodrive").as_ref()), "No drive");
        assert_eq!(headline(s("udf").as_ref()), "FAMILY PHOTOS 2019");
        assert_eq!(details(s("udf").as_ref()), "DVD · 4.4 GB · UDF\nFiles in /tmp/usb/sr0/sr0");
        assert_eq!(details(s("iso").as_ref()), "CD · 654 MB · ISO 9660\nFiles in /tmp/usb/sr0/sr0");
        assert_eq!(details(s("video").as_ref()), "DVD-Video · 12 titles · 7.9 GB · UDF\nFiles in /tmp/usb/sr0/sr0");
        assert_eq!(headline(s("audio").as_ref()), "Audio CD");
        assert_eq!(details(s("audio").as_ref()), "14 tracks\nFiles in /tmp/usb/sr0/sr0");
        assert!(details(s("error").as_ref()).ends_with("Could not mount: fuseiso: bad volume descriptor"));
        assert!(details(sample("udf", false).as_ref()).ends_with("Not mounted: auto-mount is off"));
        let mut d = sample("udf", true).unwrap();
        d.mounted = false;
        assert!(details(Some(&d)).ends_with("Mounting…"));
        d.label.clear();
        assert_eq!(headline(Some(&d)), "Untitled disc");
        d.video = true;
        assert_eq!(headline(Some(&d)), "DVD-Video");
        assert_eq!(drive_name(s("udf").as_ref()), ("HL-DT-ST DVDRAM GP57EB40".into(), true));
        assert!(!drive_name(s("nodrive").as_ref()).1);
        for n in SAMPLES {
            assert!(sample(n, true).is_some(), "{n}");
            assert!(!headline(sample(n, true).as_ref()).starts_with("disc."), "{n}: a raw key");
        }
    }
}
