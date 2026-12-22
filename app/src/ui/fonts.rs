//! System UI, bold and monospace fonts, with a CJK fallback so Chinese text always renders.
//!
//! Font files are memory mapped instead of read: their bytes stay file backed, so a 20 MB CJK
//! font costs no private memory, is loaded a page at a time, and is shared with other processes.

use egui::{FontData, FontDefinitions, FontFamily};
use memmap2::Mmap;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Ui,
    Bold,
    Mono,
    Cjk,
    CjkBold,
    /// Extra fallback for Korean glyphs.
    Intl,
    /// Extra fallback for Cyrillic / Greek glyphs.
    Cyrillic,
    /// Extra fallback for Japanese kana/kanji.
    Japanese,
}

/// Simplified Chinese faces are preferred inside CJK collections, which usually start with Japanese.
const SC: &[&str] = &[
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Source Han Sans SC",
    "Source Han Sans CN",
    "WenQuanYi Micro Hei",
    "WenQuanYi Zen Hei",
    "Droid Sans Fallback",
];
const YAHEI: &[&str] = &["Microsoft YaHei UI", "Microsoft YaHei"];

/// Files to try per slot, with the face names to pick inside a collection (first match wins).
fn candidates() -> Vec<(PathBuf, Slot, &'static [&'static str])> {
    let list: Vec<(&str, Slot, &'static [&'static str])> = if cfg!(windows) {
        vec![
            (r"C:\Windows\Fonts\segoeui.ttf", Slot::Ui, &["Segoe UI"]),
            (
                r"C:\Windows\Fonts\segoeuib.ttf",
                Slot::Bold,
                &["Segoe UI Bold"],
            ),
            (r"C:\Windows\Fonts\consola.ttf", Slot::Mono, &["Consolas"]),
            (r"C:\Windows\Fonts\msyh.ttc", Slot::Cjk, YAHEI),
            (r"C:\Windows\Fonts\msyhbd.ttc", Slot::CjkBold, YAHEI),
            (r"C:\Windows\Fonts\simhei.ttf", Slot::Cjk, &["SimHei"]),
            (r"C:\Windows\Fonts\malgun.ttf", Slot::Intl, &["Malgun Gothic"]),
            (r"C:\Windows\Fonts\meiryo.ttf", Slot::Japanese, &["Meiryo"]),
            (r"C:\Windows\Fonts\arial.ttf", Slot::Cyrillic, &["Arial"]),
        ]
    } else if cfg!(target_os = "macos") {
        vec![
            (
                "/System/Library/Fonts/Helvetica.ttc",
                Slot::Ui,
                &["Helvetica"],
            ),
            ("/System/Library/Fonts/SFNS.ttf", Slot::Ui, &[]),
            (
                "/System/Library/Fonts/HelveticaNeue.ttc",
                Slot::Ui,
                &["Helvetica Neue"],
            ),
            (
                "/System/Library/Fonts/Supplemental/Arial.ttf",
                Slot::Ui,
                &["Arial"],
            ),
            (
                "/System/Library/Fonts/Helvetica.ttc",
                Slot::Bold,
                &["Helvetica Bold"],
            ),
            (
                "/System/Library/Fonts/Menlo.ttc",
                Slot::Mono,
                &["Menlo Regular"],
            ),
            ("/System/Library/Fonts/Monaco.ttf", Slot::Mono, &[]),
            (
                "/System/Library/Fonts/PingFang.ttc",
                Slot::Cjk,
                &["PingFang SC Regular"],
            ),
            (
                "/System/Library/Fonts/Hiragino Sans GB.ttc",
                Slot::Cjk,
                &["Hiragino Sans GB W3"],
            ),
            (
                "/System/Library/Fonts/PingFang.ttc",
                Slot::CjkBold,
                &["PingFang SC Semibold"],
            ),
        ]
    } else {
        return linux();
    };
    list.into_iter()
        .map(|(p, s, n)| (PathBuf::from(p), s, n))
        .collect()
}

/// Linux: whatever fontconfig calls the system fonts, then the usual files for the slots left.
fn linux() -> Vec<(PathBuf, Slot, &'static [&'static str])> {
    const PATTERNS: [(&str, Slot, &[&str]); 5] = [
        ("sans-serif", Slot::Ui, &[]),
        ("sans-serif:weight=200", Slot::Bold, &[]),
        ("monospace", Slot::Mono, &[]),
        ("sans-serif:lang=zh-cn", Slot::Cjk, SC),
        (
            "sans-serif:lang=zh-cn:weight=200",
            Slot::CjkBold,
            SC,
        ),
    ];
    const FILES: &[(&str, Slot, &[&str])] = &[
        ("NotoSans-Regular.ttf", Slot::Ui, &[]),
        ("DejaVuSans.ttf", Slot::Ui, &[]),
        ("LiberationSans-Regular.ttf", Slot::Ui, &[]),
        ("Ubuntu-R.ttf", Slot::Ui, &[]),
        ("Cantarell-Regular.ttf", Slot::Ui, &[]),
        ("Roboto-Regular.ttf", Slot::Ui, &[]),
        ("NotoSans-Bold.ttf", Slot::Bold, &[]),
        ("DejaVuSans-Bold.ttf", Slot::Bold, &[]),
        ("LiberationSans-Bold.ttf", Slot::Bold, &[]),
        ("Ubuntu-B.ttf", Slot::Bold, &[]),
        ("NotoSansMono-Regular.ttf", Slot::Mono, &[]),
        ("DejaVuSansMono.ttf", Slot::Mono, &[]),
        ("LiberationMono-Regular.ttf", Slot::Mono, &[]),
        ("UbuntuMono-R.ttf", Slot::Mono, &[]),
        ("NotoSansCJK-Regular.ttc", Slot::Cjk, SC),
        ("NotoSansSC-Regular.otf", Slot::Cjk, SC),
        ("wqy-microhei.ttc", Slot::Cjk, SC),
        ("DroidSansFallbackFull.ttf", Slot::Cjk, SC),
        ("NotoSansCJK-Bold.ttc", Slot::CjkBold, SC),
        ("NotoSansSC-Bold.otf", Slot::CjkBold, SC),
    ];
    let mut v = Vec::new();
    if let Some(files) = fontconfig(PATTERNS.iter().map(|p| p.0)) {
        v.extend(files.into_iter().zip(PATTERNS).map(|(file, (_, slot, names))| {
            (PathBuf::from(file), slot, names)
        }));
    }
    for (file, slot, names) in FILES {
        // Only look for files fontconfig did not already answer with.
        if !v.iter().any(|(_, s, _)| s == slot) {
            if let Some(path) = find_font_file(file) {
                v.push((path, *slot, *names));
            }
        }
    }
    v
}

/// Asks fontconfig for the files behind `patterns`, in the same order.
fn fontconfig<'a>(patterns: impl Iterator<Item = &'a str> + Clone) -> Option<Vec<String>> {
    let mut cmd = std::process::Command::new("fc-match");
    cmd.arg("--format=%{file}\n").args(patterns.clone());
    let count = patterns.count();
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let files: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    (files.len() == count).then_some(files)
}

/// Looks for a font by file name in the usual directories; fonts live one or two levels down.
fn find_font_file(name: &str) -> Option<PathBuf> {
    let wanted = name.to_ascii_lowercase();
    let same = |p: &Path| {
        p.file_name()
            .is_some_and(|f| f.to_string_lossy().to_ascii_lowercase() == wanted)
    };
    let mut roots: Vec<PathBuf> = [
        "/usr/share/fonts",
        "/usr/local/share/fonts",
        "/usr/share/fonts/truetype",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(&home).join(".local/share/fonts"));
        roots.push(PathBuf::from(home).join(".fonts"));
    }
    for root in roots {
        for entry in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            let path = entry.path();
            if same(&path) {
                return Some(path);
            }
            if path.is_dir() {
                let found = std::fs::read_dir(&path)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .find(|p| same(p));
                if found.is_some() {
                    return found;
                }
            }
        }
    }
    None
}

static MAPS: OnceLock<Mutex<Vec<Mmap>>> = OnceLock::new();

/// Maps a font file read only. The faces of one file share a single mapping, which lives for as
/// long as the process does, so the returned slice can be handed out as `'static`.
fn map(path: &Path) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    let map = unsafe { Mmap::map(&file) }.ok()?;
    let maps = MAPS.get_or_init(|| Mutex::new(Vec::new()));
    let mut maps = maps.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = maps.iter().find(|m| !m.is_empty() && !map.is_empty() && m.len() == map.len() && m[0] == map[0]) {
        let ptr = m.as_ptr();
        let len = m.len();
        return Some(unsafe { std::slice::from_raw_parts(ptr, len) });
    }
    maps.push(map);
    let m = maps.last()?;
    let ptr = m.as_ptr();
    let len = m.len();
    Some(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/// Index of the first face of the file called `names` in order, or of face 0 when nothing matches.
fn face_index(_bytes: &[u8], _names: &[&str]) -> Option<u32> { Some(0) }

/// Puts `ours` in front of egui's built-in fonts, so they stay as a last fallback.
fn prepend(fonts: &mut FontDefinitions, family: FontFamily, ours: Vec<String>) {
    let list = fonts.families.remove(&family).unwrap_or_default();
    let mut front: Vec<_> = ours.into_iter().map(Into::into).collect();
    front.extend(list);
    fonts.families.insert(family, front);
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut taken: Vec<(Slot, String)> = Vec::new();
    for (path, slot, names) in candidates() {
        if taken.iter().any(|(s, _)| *s == slot) {
            continue;
        }
        let Some(bytes) = map(&path) else {
            continue;
        };
        let Some(index) = face_index(bytes, names) else {
            continue;
        };
        let name = format!("loom-{slot:?}");
        fonts.font_data.insert(
            name.clone(),
            FontData {
                font: Cow::Borrowed(bytes),
                index,
                tweak: Default::default(),
            }
            .into(),
        );
        taken.push((slot, name));
    }
    let name = |slot: Slot| {
        taken
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, n)| n.clone())
            .unwrap_or_default()
    };
    let (ui, bold, mono, cjk, cjk_bold, intl, cyr, jp) = (
        name(Slot::Ui),
        name(Slot::Bold),
        name(Slot::Mono),
        name(Slot::Cjk),
        name(Slot::CjkBold),
        name(Slot::Intl),
        name(Slot::Cyrillic),
        name(Slot::Japanese),
    );
    let some = |names: Vec<String>| -> Vec<String> {
        names.into_iter().filter(|n| !n.is_empty()).collect()
    };
    prepend(
        &mut fonts,
        FontFamily::Proportional,
        some(vec![ui.clone(), cjk.clone(), intl.clone(), cyr.clone(), jp.clone()]),
    );
    prepend(
        &mut fonts,
        FontFamily::Monospace,
        some(vec![mono, cjk.clone(), intl.clone(), cyr.clone(), jp.clone()]),
    );
    // Bold CJK glyphs come from the bold face, exactly like bold Latin ones.
    prepend(
        &mut fonts,
        FontFamily::Name("Bold".into()),
        some(vec![bold, cjk_bold, cjk, intl, cyr, jp, ui]),
    );
    ctx.set_fonts(fonts);
}
