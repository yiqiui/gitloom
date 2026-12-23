//! IntelliJ IDEA "New UI" colors, dark and light.

use egui::Color32;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Editor and tool window background.
    pub bg: Color32,
    /// Panels: tool window stripe, status bar, dialogs.
    pub panel: Color32,
    pub hover: Color32,
    pub selection: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub on_accent: Color32,
    pub button_bg: Color32,
    pub button_hover: Color32,
    pub button_pressed: Color32,
    pub field_bg: Color32,
    pub field_border: Color32,
    pub focus_border: Color32,
    pub success: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub added: Color32,
    pub modified: Color32,
    pub deleted: Color32,
    pub renamed: Color32,
    pub untracked: Color32,
    pub conflict: Color32,
    /// Diff viewer.
    pub diff_add: Color32,
    pub diff_add_inline: Color32,
    pub diff_del: Color32,
    pub diff_del_inline: Color32,
    pub diff_chg: Color32,
    pub diff_chg_inline: Color32,
    pub diff_gutter: Color32,
    pub diff_empty: Color32,
    pub lanes: [Color32; 10],
}

fn hex(s: &str) -> Color32 {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Palette {
    pub fn dark() -> Self {
        Palette {
            dark: true,
            bg: hex("#1E1F22"),
            panel: hex("#2B2D30"),
            hover: hex("#343639"),
            selection: hex("#2E436E"),
            border: hex("#43454A"),
            separator: hex("#35373C"),
            text: hex("#DFE1E5"),
            text_dim: hex("#9DA0A8"),
            text_faint: hex("#6F737A"),
            accent: hex("#3574F0"),
            accent_hover: hex("#2F6FE4"),
            accent_pressed: hex("#2A64C8"),
            on_accent: Color32::WHITE,
            button_bg: hex("#2B2D30"),
            button_hover: hex("#393B40"),
            button_pressed: hex("#43454A"),
            field_bg: hex("#1E1F22"),
            field_border: hex("#43454A"),
            focus_border: hex("#7AA2F7"),
            success: hex("#5FAD65"),
            error: hex("#DB5C5C"),
            warning: hex("#E0A72E"),
            added: hex("#5FAD65"),
            modified: hex("#B6A765"),
            deleted: hex("#DB5C5C"),
            renamed: hex("#C77DBB"),
            untracked: hex("#C77465"),
            conflict: hex("#E55851"),
            diff_add: hex("#294436"),
            diff_add_inline: hex("#3E6B41"),
            diff_del: hex("#484A4A"),
            diff_del_inline: hex("#5E6060"),
            diff_chg: hex("#374048"),
            diff_chg_inline: hex("#45617F"),
            diff_gutter: hex("#262A2E"),
            diff_empty: hex("#1B1C1E"),
            lanes: [
                hex("#E4B84D"),
                hex("#5FA8E8"),
                hex("#6CBF73"),
                hex("#C77DBB"),
                hex("#E0823D"),
                hex("#4FBFB2"),
                hex("#B487C8"),
                hex("#A3B18A"),
                hex("#D96C6C"),
                hex("#8AA2C8"),
            ],
        }
    }

    pub fn light() -> Self {
        Palette {
            dark: false,
            bg: hex("#F7F8FA"),
            panel: hex("#FFFFFF"),
            hover: hex("#EBECF0"),
            selection: hex("#D4E2FF"),
            border: hex("#CFD5DE"),
            separator: hex("#DFE1E5"),
            text: hex("#1E1F22"),
            text_dim: hex("#6C707E"),
            text_faint: hex("#868A90"),
            accent: hex("#3574F0"),
            accent_hover: hex("#2684FF"),
            accent_pressed: hex("#1E66DA"),
            on_accent: Color32::WHITE,
            button_bg: hex("#FFFFFF"),
            button_hover: hex("#F7F8FA"),
            button_pressed: hex("#EBECF0"),
            field_bg: hex("#FFFFFF"),
            field_border: hex("#CFD5DE"),
            focus_border: hex("#3574F0"),
            success: hex("#2EAD4B"),
            error: hex("#DB5C5C"),
            warning: hex("#C99522"),
            added: hex("#46A758"),
            modified: hex("#C99522"),
            deleted: hex("#DB5C5C"),
            renamed: hex("#964FB4"),
            untracked: hex("#C22721"),
            conflict: hex("#C22721"),
            diff_add: hex("#E4F4E4"),
            diff_add_inline: hex("#ABD6AB"),
            diff_del: hex("#F6E7E7"),
            diff_del_inline: hex("#E3B9B9"),
            diff_chg: hex("#E5EEF9"),
            diff_chg_inline: hex("#C3D5EC"),
            diff_gutter: hex("#F2F3F5"),
            diff_empty: hex("#F7F8FA"),
            lanes: [
                hex("#D9A200"),
                hex("#1E7BD8"),
                hex("#2E9E44"),
                hex("#A24FB0"),
                hex("#D96C2A"),
                hex("#1E9E94"),
                hex("#9261C2"),
                hex("#6E8A4A"),
                hex("#C43C3C"),
                hex("#5A77B0"),
            ],
        }
    }

    /// File name color by status letter (`A` added, `M` modified, ...).
    pub fn status_color(&self, status: char) -> Color32 {
        match status {
            'A' => self.added,
            'D' => self.deleted,
            'R' | 'C' => self.renamed,
            '?' | '!' => self.untracked,
            _ => self.modified,
        }
    }
}

/// Named theme presets, inspired by IDEA / popular editor themes.
/// Each entry: (id, accent, bg, panel, text, button, border, dark).
pub const PRESETS: &[(&str, &str, &str, &str, &str, &str, &str, &str, bool)] = &[
    ("idea-dark", "IDEA Dark", "#3574F0", "#1E1F22", "#2B2D30", "#DFE1E5", "#2B2D30", "#43454A", true),
    ("midnight", "Midnight Ocean", "#2DD4BF", "#0F1B24", "#162733", "#DCEAF0", "#1D3342", "#2C4857", true),
    ("forest", "Everforest", "#A7C080", "#2D353B", "#333C42", "#D3C6AA", "#3B464C", "#4B575E", true),
    ("solarized", "Solarized", "#268BD2", "#002B36", "#073642", "#EEE8D5", "#0B3D49", "#1B4E5B", true),
    ("monokai", "Monokai", "#F92672", "#272822", "#34352F", "#F8F8F2", "#3E3F32", "#494A3E", true),
    ("dracula", "Dracula", "#BD93F9", "#282A36", "#343746", "#F8F8F2", "#44475A", "#50546A", true),
    ("nord", "Nord", "#88C0D0", "#2E3440", "#3B4252", "#ECEFF4", "#434C5E", "#4C566A", true),
    ("idea-light", "IDEA Light", "#3574F0", "#FFFFFF", "#F4F5F7", "#2B2D30", "#FFFFFF", "#DFE1E5", false),
    ("solarized-light", "Solarized Light", "#268BD2", "#FDF6E3", "#EEE8D5", "#586E75", "#FDF6E3", "#D3CBB8", false),
];

fn rgb(s: &str, fallback: Color32) -> Color32 {
    let s = s.trim();
    if s.len() == 7 && s.starts_with('#') {
        if let Ok(v) = u32::from_str_radix(&s[1..], 16) {
            return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    fallback
}

/// Builds a palette from a preset plus optional user RGB overrides.
pub fn from_custom(c: &gitloom_core::settings::CustomTheme) -> Palette {
    let preset = PRESETS.iter().find(|p| p.0 == c.preset).unwrap_or(&PRESETS[0]);
    let dark = preset.8;
    let base = if dark { Palette::dark() } else { Palette::light() };
    let accent = rgb(&c.accent, base.accent);
    Palette {
        dark,
        accent,
        on_accent: if accent.r() as u32 * 299 + accent.g() as u32 * 587 + accent.b() as u32 * 114 > 155000 {
            Color32::from_rgb(20, 22, 26)
        } else {
            Color32::WHITE
        },
        accent_hover: accent.gamma_multiply(0.90),
        accent_pressed: accent.gamma_multiply(0.78),
        bg: rgb(&c.background, base.bg),
        panel: rgb(&c.panel, base.panel),
        text: rgb(&c.text, base.text),
        button_bg: rgb(&c.button, base.button_bg),
        border: rgb(&c.border, base.border),
        ..base
    }
}

static CURRENT: OnceLock<Mutex<Palette>> = OnceLock::new();

fn slot() -> &'static Mutex<Palette> {
    CURRENT.get_or_init(|| Mutex::new(Palette::dark()))
}

pub fn current() -> Palette {
    *slot().lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_current(p: Palette) {
    *slot().lock().unwrap_or_else(|e| e.into_inner()) = p;
}

/// Installs the palette into egui's style: widgets, text sizes and spacing.
pub fn install(ctx: &egui::Context, p: Palette) {
    set_current(p);
    let mut style = (*ctx.style()).clone();
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.override_text_color = Some(p.text);
    v.window_fill = p.panel;
    v.panel_fill = p.panel;
    v.extreme_bg_color = p.field_bg;
    v.faint_bg_color = p.hover;
    v.window_stroke = egui::Stroke::new(1.0f32, p.border);
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = egui::Stroke::NONE;
    v.hyperlink_color = p.accent;
    let shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 110 } else { 50 }),
    };
    v.window_shadow = shadow;
    v.popup_shadow = shadow;
    for (w, bg, bg_hover, bg_pressed) in [
        (
            &mut v.widgets.inactive,
            p.button_bg,
            p.button_hover,
            p.button_pressed,
        ),
        (
            &mut v.widgets.hovered,
            p.button_hover,
            p.button_hover,
            p.button_pressed,
        ),
        (
            &mut v.widgets.active,
            p.button_pressed,
            p.button_pressed,
            p.button_pressed,
        ),
    ] {
        w.bg_stroke = egui::Stroke::new(1.0f32, p.border);
        w.fg_stroke = egui::Stroke::new(1.0f32, p.text);
        w.weak_bg_fill = bg;
        w.corner_radius = egui::CornerRadius::same(8);
        let _ = (bg_hover, bg_pressed);
    }
    // The active state is a focused text field: IDEA gives it a blue border.
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0f32, p.focus_border);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0f32, p.separator);
    v.widgets.noninteractive.weak_bg_fill = p.panel;
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0f32, p.text);
    style.visuals = v;
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(11.5)),
        (TextStyle::Body, FontId::proportional(13.0)),
        (TextStyle::Button, FontId::proportional(13.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
        (TextStyle::Heading, FontId::proportional(18.0)),
        (
            TextStyle::Name("Bold".into()),
            FontId::new(13.0, FontFamily::Name("Bold".into())),
        ),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 4.0);
    style.spacing.button_padding = egui::vec2(14.0, 5.0);
    style.spacing.interact_size.y = 24.0;
    style.spacing.indent = 14.0;
    ctx.set_style(style);
}

/// Best effort detection of the OS theme; defaults to dark when it cannot be read.
/// The probe spawns a subprocess, so its result is cached: the settings UI calls this
/// on every repaint and must never block the UI thread repeatedly.
pub fn system_is_dark() -> bool {
    use std::sync::OnceLock;
    static DARK: OnceLock<bool> = OnceLock::new();
    *DARK.get_or_init(probe_system_dark)
}

fn probe_system_dark() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "SystemUsesLightTheme",
            ])
            .creation_flags(0x0800_0000)
            .output();
        if let Ok(out) = out {
            let text = String::from_utf8_lossy(&out.stdout);
            return !text.lines().any(|l| l.trim_end().ends_with("0x1"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        // Present only while the dark appearance is on.
        if let Ok(out) = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
        {
            return String::from_utf8_lossy(&out.stdout).trim() == "Dark";
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // GNOME / GTK desktops; other desktops are taken as dark.
        let probe = |args: &[&str]| -> Option<String> {
            let out = std::process::Command::new("gsettings").args(args).output().ok()?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).to_lowercase())
        };
        if let Some(scheme) = probe(&["get", "org.gnome.desktop.interface", "color-scheme"]) {
            return !scheme.contains("light");
        }
        if let Some(theme) = probe(&["get", "org.gnome.desktop.interface", "gtk-theme"]) {
            return !theme.contains("light");
        }
    }
    true
}
