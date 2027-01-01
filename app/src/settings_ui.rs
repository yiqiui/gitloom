//! Settings pages.
//!
//! The settings layout follows the same DESIGN.md rules as the workspace:
//! quiet surfaces, semantic color tokens, one accent, and dense but breathing
//! rows. Every control writes to the real `Settings` model immediately.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::gpui::{
    div, img, px, relative, AnyElement, ClickEvent, Context, FontWeight, MouseButton, Pixels, SharedString, Size,
};
use gpui_kit::prelude::*;
use std::sync::OnceLock;

use gitloom_core::i18n::{tr, trf};
use gitloom_core::settings::{conflicting_action, default_keymap, Lang, UpdatePolicy};

use crate::app_view::{self, icon, Palette};
use crate::state::Tab;
use crate::{hex, GitLoomApp};

// ---------------------------------------------------------------------------
// Color presets
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub dark: bool,
    pub accent: &'static str,
    pub background: &'static str,
    pub panel: &'static str,
    pub text: &'static str,
    pub button: &'static str,
    pub border: &'static str,
}

// Every theme color field needs id/label/mode plus three hex slots; a builder
// struct would hide the positional layout the table below relies on.
#[allow(clippy::too_many_arguments)]
const fn p(
    id: &'static str,
    label: &'static str,
    dark: bool,
    accent: &'static str,
    background: &'static str,
    panel: &'static str,
    text: &'static str,
    button: &'static str,
    border: &'static str,
) -> Preset {
    Preset {
        id,
        label,
        dark,
        accent,
        background,
        panel,
        text,
        button,
        border,
    }
}

pub(crate) const PRESETS: &[Preset] = &[
    p("idea-dark", "IntelliJ Dark", true, "#3574F0", "#1E1F22", "#26282E", "#D8D9DD", "#2E3136", "#393B42"),
    p("idea-light", "IntelliJ Light", false, "#2563EB", "#FFFFFF", "#F5F6F8", "#1F2328", "#F5F6F8", "#D0D7DE"),
    p("paper", "Paper Light", false, "#2563EB", "#FCFCFD", "#F1F3F5", "#1F2328", "#F1F3F5", "#D5DAE0"),
    p("midnight", "Midnight", true, "#60A5FA", "#0B1220", "#111A2B", "#D6DCE8", "#172238", "#243147"),
    p("nord", "Nord", true, "#88C0D0", "#2E3440", "#3B4252", "#D8DEE9", "#434C5E", "#4C566A"),
    p("dracula", "Dracula", true, "#BD93F9", "#282A36", "#343746", "#F8F8F2", "#44475A", "#6272A4"),
    p("solarized", "Solarized", true, "#268BD2", "#002B36", "#073642", "#93A1A1", "#0A4450", "#586E75"),
    p("gruvbox", "Gruvbox", true, "#FABD2F", "#282828", "#3C3836", "#EBDBB2", "#45403C", "#504945"),
    p("github", "GitHub", true, "#58A6FF", "#0D1117", "#161B22", "#C9D1D9", "#21262D", "#30363D"),
    p("monokai", "Monokai", true, "#66D9EF", "#272822", "#383830", "#F8F8F2", "#45443E", "#49483E"),
    p("tokyo", "Tokyo Night", true, "#7AA2F7", "#1A1B26", "#24283B", "#C0CAF5", "#2F3549", "#414868"),
    p("forest", "Forest", true, "#6EE7B7", "#1B2A22", "#24382D", "#D7E4DB", "#2C4436", "#3E5B4A"),
];

/// Apply the colors of a built-in preset. Unknown preset ids are a no-op so a
/// settings file written by an older build never loses the user's colors.
pub(crate) fn apply_preset(ct: &mut gitloom_core::settings::CustomTheme, id: &str) {
    let Some(found) = PRESETS.iter().find(|preset| preset.id == id) else {
        return;
    };
    ct.accent = found.accent.to_string();
    ct.background = found.background.to_string();
    ct.panel = found.panel.to_string();
    ct.text = found.text.to_string();
    ct.button = found.button.to_string();
    ct.border = found.border.to_string();
    ct.preset = found.id.to_string();
}

// ---------------------------------------------------------------------------
// Structure helpers
// ---------------------------------------------------------------------------

const TABS: &[(&str, &str, IconName)] = &[
    ("appearance", "Appearance", IconName::Palette),
    ("git", "Git", IconName::GitBranch),
    ("commit", "Commit", IconName::GitCommitHorizontal),
    ("languages", "Languages", IconName::Globe),
    ("keymap", "Keymap", IconName::Keyboard),
    ("hooks", "Hooks & Actions", IconName::SquareTerminal),
    ("updates", "Updates", IconName::RefreshCw),
    ("about", "About", IconName::Info),
];

fn page_intro(title: impl Into<SharedString>, desc: impl Into<SharedString>, p: &Palette) -> AnyElement {
    let title: SharedString = title.into();
    let desc: SharedString = desc.into();
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pb_1()
        .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(tr(&title)))
        .child(div().text_size(px(12.)).text_color(p.muted).child(tr(&desc)))
        .into_any_element()
}

fn card(title: impl Into<SharedString>, desc: Option<&str>, children: Vec<AnyElement>, p: &Palette) -> AnyElement {
    let title: SharedString = title.into();
    let desc = desc.map(tr);
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded_lg()
        .border_1()
        .border_color(p.border_soft)
        .bg(p.panel)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .px_4()
                .pt_3()
                .pb_2()
                .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(tr(&title)))
                .when_some(desc, |d, text| {
                    d.child(div().text_size(px(11.)).text_color(p.muted).child(text))
                }),
        )
        .child(div().flex().flex_col().px_2().pb_2().children(children))
        .into_any_element()
}

fn row(title: impl Into<SharedString>, desc: impl Into<SharedString>, control: AnyElement, p: &Palette) -> AnyElement {
    let title: SharedString = title.into();
    let desc: SharedString = desc.into();
    div()
        .flex()
        .items_center()
        .gap_4()
        .min_h(px(48.))
        .px_2()
        .py_2()
        .border_t_1()
        .border_color(p.border_soft)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(div().text_size(px(12.)).text_color(p.fg).child(tr(&title)))
                .when_some(Some(desc), |d, text: SharedString| {
                    let text = tr(&text);
                    if !text.is_empty() {
                        d.child(div().text_size(px(11.)).text_color(p.muted).child(text))
                    } else {
                        d
                    }
                }),
        )
        .child(div().flex().items_center().flex_none().child(control))
        .into_any_element()
}

fn text_note(text: impl Into<SharedString>, p: &Palette) -> AnyElement {
    let text: SharedString = text.into();
    div()
        .px_3()
        .py_2()
        .text_size(px(11.))
        .text_color(p.muted)
        .child(tr(&text))
        .into_any_element()
}

fn outline_button(
    id: impl Into<gpui_kit::gpui::ElementId>,
    label: impl Into<SharedString>,
    action: &'static str,
    cx: &Context<GitLoomApp>,
    p: &Palette,
) -> Button {
    let label: SharedString = label.into();
    Button::new(id)
        .label(tr(&label))
        .ghost()
        .h(px(26.))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(p.border_soft)
        .text_xs()
        .text_color(p.fg)
        .on_click(cx.listener(move |this, _, _, _| this.state.action(action)))
}

fn toggle(
    id: impl Into<gpui_kit::gpui::ElementId>,
    on: bool,
    action: &'static str,
    cx: &Context<GitLoomApp>,
    p: &Palette,
) -> Button {
    Button::new(id)
        .label(tr(if on { "On" } else { "Off" }))
        .ghost()
        .h(px(24.))
        .min_w(px(44.))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(if on { p.accent.opacity(0.55) } else { p.border_soft })
        .text_xs()
        .text_color(if on { p.accent } else { p.muted })
        .when(on, |b| b.bg(p.accent_soft))
        .on_click(cx.listener(move |this, _, _, _| this.state.action(action)))
}

fn toggle_row(
    id: &'static str,
    title: &'static str,
    desc: &'static str,
    on: bool,
    action: &'static str,
    cx: &Context<GitLoomApp>,
    p: &Palette,
) -> AnyElement {
    row(title, desc, toggle(id, on, action, cx, p).into_any_element(), p)
}

fn badge(value: impl Into<SharedString>, mono: bool, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut b = div()
        .flex()
        .items_center()
        .h(px(24.))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(p.border_soft)
        .bg(p.field)
        .text_size(px(11.))
        .text_color(p.muted);
    if mono {
        b = b.font_family(Theme::global(cx).mono_font_family.clone());
    }
    b.child(value.into()).into_any_element()
}

// ---------------------------------------------------------------------------
// Entrypoint
// ---------------------------------------------------------------------------

pub(crate) fn render_settings(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let requested = if app.state.settings_tab == "tools" { "commit" } else { app.state.settings_tab.as_str() };
    let current = TABS
        .iter()
        .find(|(id, _, _)| *id == requested)
        .map(|(id, _, _)| *id)
        .unwrap_or("appearance");

    let mut nav: Vec<AnyElement> = Vec::new();
    for (id, label, name) in TABS.iter().copied() {
        let active = current == id;
        nav.push(
            Button::new(format!("settings-nav-{id}"))
                .label("")
                .ghost()
                .w_full()
                .h(px(32.))
                .px_2()
                .rounded_md()
                .justify_start()
                .when(active, |b| b.bg(p.selection))
                .on_click(cx.listener(move |this, _, _, _| {
                    this.state.settings_tab = id.to_string();
                    this.state.settings.settings_tab = id.to_string();
                    this.state.pending_save = true;
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(name, 15.).text_color(if active { p.accent } else { p.muted }))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(if active { p.fg } else { p.muted })
                                .child(tr(label)),
                        ),
                )
                .into_any_element(),
        );
    }

    let blocks = match current {
        "appearance" => appearance_blocks(app, cx, p),
        "git" => git_blocks(app, cx, p),
        "commit" => commit_blocks(app, cx, p),
        "languages" => language_blocks(app, cx, p),
        "keymap" => keymap_blocks(app, cx, p),
        "hooks" => hook_blocks(app, cx, p),
        "updates" => updates_blocks(app, cx, p),
        _ => about_blocks(app, cx, p),
    };

    let side = div()
        .flex()
        .flex_col()
        .w(px(184.))
        .h_full()
        .flex_none()
        .gap(px(2.))
        .px_2()
        .py_4()
        .bg(p.panel)
        .border_r_1()
        .border_color(p.border_soft)
        .child(
            div()
                .px_2()
                .pb_2()
                .text_size(px(10.))
                .text_color(p.faint)
                .child(tr("SETTINGS")),
        )
        .children(nav)
        .into_any_element();

    let scroll = div()
        .id(format!("settings-scroll-{current}"))
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .px_5()
        .child(
            div()
                .w_full()
                .min_w_0()
                .py_5()
                .flex()
                .flex_col()
                .gap_4()
                .children(blocks),
        )
        .into_any_element();

    div().flex().flex_1().min_w_0().min_h_0().child(side).child(scroll).into_any_element()
}

// ---------------------------------------------------------------------------
// Appearance
// ---------------------------------------------------------------------------

fn appearance_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    // Keep each settings group in its own function. Besides being easier to
    // read, this keeps debug-build stack frames small on Windows, where the
    // main thread only has a 1 MiB stack by default.
    vec![
        page_intro(
            "Appearance",
            "Choose a palette or tune the editor yourself. Changes preview instantly and are saved as you go.",
            p,
        ),
        appearance_palette_card(app, cx, p),
        appearance_colors_card(app, cx, p),
        appearance_background_card(app, cx, p),
        appearance_editor_card(app, cx, p),
    ]
}

fn appearance_palette_card(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let ct = &app.state.settings.custom_theme;
    let mut preset_cards: Vec<AnyElement> = Vec::new();
    for row in PRESETS.chunks(4) {
        let mut cells: Vec<AnyElement> = Vec::new();
        for preset in row {
        let active = ct.preset == preset.id;
        let swatch = hex(preset.background).unwrap_or(p.bg);
        let accent = hex(preset.accent).unwrap_or(p.accent);
        cells.push(
            Button::new(format!("preset-{}", preset.id))
                .label("")
                .ghost()
                .flex_1()
                .min_w_0()
                .h(px(48.))
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(if active { p.accent } else { p.border_soft })
                .when(active, |b| b.bg(p.accent_soft))
                .on_click(cx.listener(move |this, _, _, _| {
                    let mut palette = this.state.settings.custom_theme.clone();
                    apply_preset(&mut palette, preset.id);
                    this.state.settings.custom_theme = palette;
                    this.state.settings.theme = if preset.dark {
                        gitloom_core::settings::Theme::Dark
                    } else {
                        gitloom_core::settings::Theme::Light
                    };
                    this.pending_theme =
                        Some(if preset.dark { ThemeMode::Dark } else { ThemeMode::Light });
                    this.pending_custom_theme = true;
                    this.state.pending_save = true;
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .w(px(30.))
                                .flex_none()
                                .child(
                                    div()
                                        .h(px(15.))
                                        .rounded_sm()
                                        .bg(swatch)
                                        .border_1()
                                        .border_color(p.border_soft),
                                )
                                .child(div().h(px(7.)).rounded_sm().bg(accent)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(p.fg)
                                        .child(preset.label),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(p.muted)
                                        .child(if preset.dark { tr("Dark") } else { tr("Light") }),
                                ),
                        ),
                )
                .into_any_element(),
        );
        }
        preset_cards.push(div().flex().gap_2().w_full().children(cells).into_any_element());
    }
    card(
        "Color theme",
        Some("Curated palettes with the contrast tuned for long sessions."),
        vec![div()
            .flex()
            .flex_col()
            .gap_2()
            .px_2()
            .pb_2()
            .children(preset_cards)
            .into_any_element()],
        p,
    )
}

fn appearance_colors_card(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let ct = &app.state.settings.custom_theme;
    let mut color_rows: Vec<AnyElement> = Vec::new();
    for (field, label) in [
        (ColorField::Accent, "Accent"),
        (ColorField::Background, "Background"),
        (ColorField::Panel, "Panels"),
        (ColorField::Text, "Text"),
        (ColorField::Button, "Controls"),
        (ColorField::Border, "Borders"),
    ] {
        let value = field_of(ct, field).to_string();
        let swatch = hex(&value).unwrap_or(p.bg);
        let control = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(color_step(format!("color-{label}-dec"), "−", field, -16, cx, p))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(26.))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(p.border_soft)
                    .bg(p.field)
                    .child(
                        div()
                            .w(px(12.))
                            .h(px(12.))
                            .rounded_sm()
                            .bg(swatch)
                            .border_1()
                            .border_color(p.border_soft),
                    )
                    .child(
                        div()
                            .font_family(Theme::global(cx).mono_font_family.clone())
                            .text_size(px(11.))
                            .text_color(p.fg)
                            .child(value),
                    ),
            )
            .child(color_step(format!("color-{label}-inc"), "+", field, 16, cx, p))
            .into_any_element();
        color_rows.push(row(
            label,
            "Use the steppers for a quick nudge, then preview the result in the workspace.",
            control,
            p,
        ));
    }
    card(
        "Custom colors",
        Some("Fine-tune the six core colors. Editing switches the preset to Custom."),
        color_rows,
        p,
    )
}

fn appearance_background_card(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let ct = &app.state.settings.custom_theme;
    let image = ct.background_image.clone();
    let image_label = image
        .as_deref()
        .and_then(|s| std::path::Path::new(s).file_name())
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| tr("None"));
    let mut image_control: Vec<AnyElement> = vec![
        div()
            .max_w(px(220.))
            .text_size(px(11.))
            .text_color(p.muted)
            .overflow_hidden()
            .whitespace_nowrap()
            .child(image_label.clone())
            .into_any_element(),
        Button::new("bg-choose")
            .label(tr("Choose image…"))
            .ghost()
            .h(px(26.))
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(p.border_soft)
            .text_xs()
            .text_color(p.fg)
            .on_click(cx.listener(|_, _, window, cx| {
                // Run the blocking native picker on the background executor:
                // inside the click handler its nested message loop would let
                // GPUI input timers re-borrow the entity and panic.
                let task = cx.background_spawn(async move {
                    rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                });
                cx.spawn_in(window, async move |this, cx| {
                    if let Some(path) = task.await {
                        let _ = this.update_in(cx, |app, _window, cx| {
                            app.state.settings.custom_theme.background_image =
                                Some(path.display().to_string());
                            app.state.pending_save = true;
                            cx.notify();
                        });
                    }
                })
                .detach();
            }))
            .into_any_element(),
    ];
    if image.is_some() {
        image_control.push(
            Button::new("bg-clear")
                .label(tr("Remove"))
                .ghost()
                .h(px(26.))
                .px_2()
                .text_xs()
                .text_color(p.danger)
                .on_click(cx.listener(|this, _, _, _| {
                    this.state.settings.custom_theme.background_image = None;
                    this.state.pending_save = true;
                }))
                .into_any_element(),
        );
    }
    let opacity = (ct.background_opacity * 100.).round() as i32;
    let opacity_control = div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            Button::new("bg-opacity-dec")
                .label("−")
                .ghost()
                .compact()
                .w(px(24.))
                .h(px(24.))
                .rounded_md()
                .border_1()
                .border_color(p.border_soft)
                .text_color(p.muted)
                .on_click(cx.listener(|this, _, _, _| this.nudge_opacity(-0.05))),
        )
        .child(
            div()
                .min_w(px(38.))
                .text_center()
                .text_size(px(11.))
                .text_color(p.fg)
                .child(format!("{opacity}%")),
        )
        .child(
            Button::new("bg-opacity-inc")
                .label("+")
                .ghost()
                .compact()
                .w(px(24.))
                .h(px(24.))
                .rounded_md()
                .border_1()
                .border_color(p.border_soft)
                .text_color(p.muted)
                .on_click(cx.listener(|this, _, _, _| this.nudge_opacity(0.05))),
        )
        .into_any_element();
    card(
        "Background",
        Some("Paint a quiet image wash over the workspace. The wash is capped at 35% opacity to keep text legible."),
        vec![
            row(
                "Background image",
                "PNG, JPG or WebP",
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(image_control)
                    .into_any_element(),
                p,
            ),
            row(
                "Image wash strength",
                "0–100% of the maximum 35% wash",
                opacity_control,
                p,
            ),
        ],
        p,
    )
}

const FONT_SIZE_CHOICES: &[f32] = &[10., 11., 12., 13., 14., 15., 16., 17., 18., 20., 22., 24., 26., 28.];

/// Installed UI font families. Font enumeration is expensive and the settings
/// page re-renders as the user opens menus, so do it once for the process.
fn available_font_families() -> &'static [String] {
    static FONTS: OnceLock<Vec<String>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let mut names = std::collections::BTreeSet::new();
        for face in db.faces() {
            for (family, _) in &face.families {
                let name = family.trim();
                if !name.is_empty() {
                    names.insert(name.to_string());
                }
            }
        }
        let all: Vec<String> = names.into_iter().collect();
        let preferred = [
            "Microsoft YaHei",
            "SimSun",
            "NSimSun",
            "KaiTi",
            "FangSong",
            "SimHei",
            "Microsoft JhengHei",
            "PingFang SC",
            "Noto Sans CJK SC",
            "Source Han Sans SC",
            "Meiryo",
            "Yu Gothic",
            "Malgun Gothic",
            "Segoe UI",
            "Arial",
            "Consolas",
        ];
        let mut ordered = Vec::new();
        for name in preferred {
            if let Some(found) = all.iter().find(|font| font.eq_ignore_ascii_case(name)) {
                ordered.push(found.clone());
            }
        }
        for name in all {
            if !ordered.iter().any(|font| font.eq_ignore_ascii_case(&name)) {
                ordered.push(name);
            }
        }
        ordered
    })
}

/// Height of one dropdown row; keeps panel size estimates in one place.
const FONT_MENU_ROW_H: f32 = 26.0;

fn close_font_pickers(this: &mut GitLoomApp, cx: &mut Context<GitLoomApp>) {
    this.font_family_picker_open = false;
    this.font_size_picker_open = false;
    cx.notify();
}

/// One row inside a font picker dropdown: full-width menu entry, label on the
/// left, a check mark on the selected row, and (for real fonts) the label
/// rendered in its own typeface as a live preview.
fn font_menu_row(
    id: String,
    label: impl Into<SharedString>,
    preview_family: Option<String>,
    active: bool,
    action: String,
    cx: &Context<GitLoomApp>,
    p: &Palette,
) -> AnyElement {
    let mut button = Button::new(id)
        .ghost()
        .h(px(FONT_MENU_ROW_H))
        .w_full()
        .justify_start()
        .px_2()
        .rounded_md()
        .text_size(px(12.))
        .child(
            div()
                .flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_3()
                .child(div().min_w_0().truncate().child(label.into()))
                .when(active, |d| d.child(icon(IconName::Check, 12.))),
        )
        .when(active, |b| b.text_color(p.accent))
        .on_click(cx.listener(move |this, _, _, cx| this.menu_action(&action, cx)));
    if let Some(family) = preview_family {
        button = button.font_family(family);
    }
    button.into_any_element()
}

/// Anchored dropdown for the font family setting: a compact, scrollable,
/// IDEA-style list with a filter box on top, replacing the old inline wall of
/// chips. Rendered at window level so it overlays the settings page.
pub(crate) fn render_font_family_dropdown(
    app: &GitLoomApp,
    cx: &mut Context<GitLoomApp>,
    p: &Palette,
    viewport: Size<Pixels>,
) -> AnyElement {
    let panel_w = 380.0_f32;
    let query = app.font_search_input.read(cx).value().trim().to_lowercase();
    let selected = app.state.settings.font_family.trim().is_empty();
    let mut rows: Vec<AnyElement> = vec![font_menu_row(
        "font-choice-system".to_string(),
        tr("System default"),
        None,
        selected,
        "font_family_system".to_string(),
        cx,
        p,
    )];
    let mut shown = 0usize;
    for family in available_font_families() {
        if !query.is_empty() && !family.to_lowercase().contains(&query) {
            continue;
        }
        let action = format!("font_family:{family}");
        rows.push(font_menu_row(
            format!("font-choice-{shown}"),
            family.clone(),
            Some(family.clone()),
            app.state.settings.font_family == *family,
            action,
            cx,
            p,
        ));
        shown += 1;
    }
    if shown == 0 {
        rows.push(
            div()
                .px_3()
                .py_2()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr("No matching fonts"))
                .into_any_element(),
        );
    }
    let list_h = ((shown.max(1) as f32) * FONT_MENU_ROW_H + 12.0).min(300.0);
    let est_h = list_h + 44.0; // filter box plus panel padding
    let left = app
        .font_picker_anchor
        .0
        .clamp(8.0, (f32::from(viewport.width) - panel_w - 8.0).max(8.0));
    let top = (app.font_picker_anchor.1 + 32.0).clamp(8.0, (f32::from(viewport.height) - est_h - 8.0).max(8.0));
    let panel = div()
        .id("font-family-dropdown")
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(panel_w))
        .flex()
        .flex_col()
        .rounded_lg()
        .bg(p.raised)
        .border_1()
        .border_color(p.border)
        .shadow_lg()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .px_2()
                .pt_2()
                .pb_1()
                .child(Input::new(&app.font_search_input).bordered(true).h(px(26.))),
        )
        .child(
            div()
                .id("font-family-list")
                .flex()
                .flex_col()
                .p_1()
                .max_h(px(list_h))
                .overflow_y_scroll()
                .children(rows),
        );
    div()
        .id("font-family-backdrop")
        .absolute()
        .inset_0()
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| close_font_pickers(this, cx)))
        .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| close_font_pickers(this, cx)))
        .child(panel)
        .into_any_element()
}

/// Anchored dropdown for the font size setting: a plain vertical list of the
/// available sizes, selected size checked.
pub(crate) fn render_font_size_dropdown(
    app: &GitLoomApp,
    cx: &mut Context<GitLoomApp>,
    p: &Palette,
    viewport: Size<Pixels>,
) -> AnyElement {
    let panel_w = 110.0_f32;
    let mut rows: Vec<AnyElement> = Vec::new();
    for size in FONT_SIZE_CHOICES.iter().copied() {
        let active = (app.state.settings.font_size - size).abs() < 0.01;
        let action = format!("font_size:{size}");
        rows.push(font_menu_row(
            format!("font-size-choice-{size:.0}"),
            format!("{size:.0} px"),
            None,
            active,
            action,
            cx,
            p,
        ));
    }
    let list_h = (FONT_SIZE_CHOICES.len() as f32 * FONT_MENU_ROW_H + 12.0).min(240.0);
    let est_h = list_h + 8.0;
    let left = app
        .font_picker_anchor
        .0
        .clamp(8.0, (f32::from(viewport.width) - panel_w - 8.0).max(8.0));
    let top = (app.font_picker_anchor.1 + 32.0).clamp(8.0, (f32::from(viewport.height) - est_h - 8.0).max(8.0));
    let panel = div()
        .id("font-size-dropdown")
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(panel_w))
        .flex()
        .flex_col()
        .rounded_lg()
        .bg(p.raised)
        .border_1()
        .border_color(p.border)
        .shadow_lg()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .id("font-size-list")
                .flex()
                .flex_col()
                .p_1()
                .max_h(px(list_h))
                .overflow_y_scroll()
                .children(rows),
        );
    div()
        .id("font-size-backdrop")
        .absolute()
        .inset_0()
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| close_font_pickers(this, cx)))
        .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| close_font_pickers(this, cx)))
        .child(panel)
        .into_any_element()
}

fn appearance_editor_card(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut children: Vec<AnyElement> = vec![
        toggle_row(
            "toggle-sbs",
            "Side-by-side diff",
            "Show old and new versions next to each other",
            app.state.settings.side_by_side,
            "toggle:side_by_side",
            cx,
            p,
        ),
        toggle_row(
            "toggle-syntax",
            "Syntax highlighting",
            "Color keywords, strings, numbers and comments in diffs",
            app.state.settings.syntax_highlight,
            "toggle:syntax_highlight",
            cx,
            p,
        ),
        toggle_row(
            "toggle-inline-blame",
            "Inline blame in diffs",
            "Show the author, time and commit summary on the selected diff line",
            app.state.settings.inline_blame,
            "toggle:inline_blame",
            cx,
            p,
        ),
        toggle_row(
            "toggle-staging",
            "Staging area",
            "Group changes into Staged and Unstaged lists. Turn off for a single Changes list",
            app.state.settings.staging_area,
            "toggle:staging_area",
            cx,
            p,
        ),
    ];
    let ws = app.state.settings.diff_whitespace;
    let mut ws_choices: Vec<AnyElement> = Vec::new();
    for (value, label) in [
        (0u8, "Do not ignore whitespace"),
        (1, "Ignore whitespace at line ends"),
        (2, "Ignore all whitespace"),
    ] {
        let active = ws == value;
        let action = format!("diff_ws:{value}");
        ws_choices.push(
            Button::new(format!("diff-ws-{value}"))
                .label(tr(label))
                .ghost()
                .h(px(24.))
                .px_2()
                .rounded_md()
                .text_xs()
                .when(active, |b| b.bg(p.selection).text_color(p.accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.action(&action);
                    cx.notify();
                }))
                .into_any_element(),
        );
    }
    children.push(row(
        "Ignore whitespace",
        "Hide changes that only touch whitespace",
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(2.))
            .rounded_md()
            .bg(p.field)
            .p(px(2.))
            .children(ws_choices)
            .into_any_element(),
        p,
    ));
    let ctx_lines = app.state.settings.diff_context;
    let mut ctx_choices: Vec<AnyElement> = Vec::new();
    for value in [2u8, 3, 5, 8] {
        let active = ctx_lines == value;
        let action = format!("diff_ctx:{value}");
        ctx_choices.push(
            Button::new(format!("diff-ctx-{value}"))
                .label(value.to_string())
                .ghost()
                .h(px(24.))
                .px_3()
                .rounded_md()
                .text_xs()
                .when(active, |b| b.bg(p.selection).text_color(p.accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.action(&action);
                    cx.notify();
                }))
                .into_any_element(),
        );
    }
    children.push(row(
        "Context lines",
        "Unchanged lines shown around each change",
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .rounded_md()
            .bg(p.field)
            .p(px(2.))
            .children(ctx_choices)
            .into_any_element(),
        p,
    ));
    let family_label: SharedString = if app.state.settings.font_family.trim().is_empty() {
        tr("System default").into()
    } else {
        app.state.settings.font_family.clone().into()
    };
    children.push(row(
        "Font family",
        "Used for the interface and the diff viewer",
        Button::new("font-family-toggle")
            .label(format!("{family_label} ▾"))
            .ghost()
            .h(px(28.))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(if app.font_family_picker_open { p.accent } else { p.border_soft })
            .text_size(px(12.))
            .text_color(p.fg)
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                if let ClickEvent::Mouse(click) = event {
                    this.font_picker_anchor = (f32::from(click.up.position.x), f32::from(click.up.position.y));
                }
                this.font_search_input.update(cx, |input, cx| {
                    input.set_value(String::new(), window, cx);
                    input.set_placeholder(tr("Search fonts…"), window, cx);
                });
                this.menu_action("font_picker:family", cx);
            }))
            .into_any_element(),
        p,
    ));
    children.push(row(
        "Font size",
        "Applies to the interface and the diff viewer",
        Button::new("font-size-toggle")
            .label(format!("{:.0} px ▾", app.state.settings.font_size))
            .ghost()
            .h(px(28.))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(if app.font_size_picker_open { p.accent } else { p.border_soft })
            .text_size(px(12.))
            .text_color(p.fg)
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                if let ClickEvent::Mouse(click) = event {
                    this.font_picker_anchor = (f32::from(click.up.position.x), f32::from(click.up.position.y));
                }
                this.menu_action("font_picker:size", cx);
            }))
            .into_any_element(),
        p,
    ));
    card(
        "Editor & diff",
        Some("These switches take effect immediately in the commit and history views."),
        children,
        p,
    )
}

#[derive(Clone, Copy)]
enum ColorField {
    Accent,
    Background,
    Panel,
    Text,
    Button,
    Border,
}

fn field_of(
    ct: &gitloom_core::settings::CustomTheme,
    field: ColorField,
) -> &str {
    match field {
        ColorField::Accent => &ct.accent,
        ColorField::Background => &ct.background,
        ColorField::Panel => &ct.panel,
        ColorField::Text => &ct.text,
        ColorField::Button => &ct.button,
        ColorField::Border => &ct.border,
    }
}

fn set_field(ct: &mut gitloom_core::settings::CustomTheme, field: ColorField, value: String) {
    match field {
        ColorField::Accent => ct.accent = value,
        ColorField::Background => ct.background = value,
        ColorField::Panel => ct.panel = value,
        ColorField::Text => ct.text = value,
        ColorField::Button => ct.button = value,
        ColorField::Border => ct.border = value,
    }
}

fn color_step(
    id: impl Into<gpui_kit::gpui::ElementId>,
    label: &'static str,
    field: ColorField,
    delta: i32,
    cx: &Context<GitLoomApp>,
    p: &Palette,
) -> Button {
    Button::new(id)
        .label(label)
        .ghost()
        .compact()
        .w(px(24.))
        .h(px(24.))
        .rounded_md()
        .border_1()
        .border_color(p.border_soft)
        .text_color(p.muted)
        .on_click(cx.listener(move |this, _, _, _| shift_color(this, field, delta)))
}

fn shift_color(app: &mut GitLoomApp, field: ColorField, delta: i32) {
    let current = field_of(&app.state.settings.custom_theme, field);
    let Some(next) = shift_hex(current, delta) else {
        return;
    };
    let ct = &mut app.state.settings.custom_theme;
    set_field(ct, field, next);
    ct.preset = "custom".to_string();
    app.pending_custom_theme = true;
    app.state.pending_save = true;
}

fn shift_hex(value: &str, delta: i32) -> Option<String> {
    let raw = value.trim_start_matches('#');
    if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = String::from("#");
    for i in (0..6).step_by(2) {
        let c = u8::from_str_radix(&raw[i..i + 2], 16).ok()? as i32;
        out.push_str(&format!("{:02X}", (c + delta).clamp(0, 255)));
    }
    Some(out)
}

impl GitLoomApp {
    fn nudge_opacity(&mut self, delta: f32) {
        let ct = &mut self.state.settings.custom_theme;
        ct.background_opacity = ((ct.background_opacity + delta).clamp(0.0, 1.0) * 20.0).round() / 20.0;
        self.state.pending_save = true;
    }
}

// ---------------------------------------------------------------------------
// Git
// ---------------------------------------------------------------------------

fn git_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    let s = &app.state.settings;
    let effective_path = s.git_path.clone().unwrap_or_else(|| tr("git (from PATH)"));
    let proxy = s.proxy.clone().unwrap_or_else(|| tr("System default"));
    let key = s.ssh_key.clone().unwrap_or_else(|| tr("SSH agent / default"));
    let editor = s.external_editor.clone().unwrap_or_else(|| tr("(OS default)"));
    let terminal = s.external_terminal.clone().unwrap_or_else(|| tr("(OS default)"));
    let clone_dir = s.default_clone_dir.clone().unwrap_or_else(|| std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_else(|_| ".".into()));

    let mut blocks = vec![page_intro("Git", "Configure the Git executable, network access and update strategy.", p)];
    blocks.push(card(
        "Executable & environment",
        None,
        vec![
            row("Git executable", effective_path, outline_button("git-exe", "Change", "prompt:git_path", cx, p).into_any_element(), p),
            row("HTTP(S) proxy", proxy, outline_button("git-proxy", "Change", "prompt:proxy", cx, p).into_any_element(), p),
            row("SSH private key", key, outline_button("git-ssh", "Change", "prompt:ssh_key", cx, p).into_any_element(), p),
            row("External editor", editor, outline_button("git-editor", "Change", "prompt:external_editor", cx, p).into_any_element(), p),
            row("External terminal", terminal, outline_button("git-terminal", "Change", "prompt:external_terminal", cx, p).into_any_element(), p),
            row("Default clone directory", clone_dir, outline_button("git-clone-dir", "Change", "prompt:clone_dir", cx, p).into_any_element(), p),
        ],
        p,
    ));

    blocks.push(card(
        "Update & authentication",
        Some("The update strategy is used by Pull, Update Project and Sync."),
        vec![
            row(
                "Update strategy",
                "Rebase keeps history linear. Merge records a merge commit",
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded_md()
                    .bg(p.field)
                    .p(px(2.))
                    .child(policy_button(UpdatePolicy::Merge, s.update_policy, cx, p))
                    .child(policy_button(UpdatePolicy::Rebase, s.update_policy, cx, p))
                    .into_any_element(),
                p,
            ),
            toggle_row(
                "toggle-credential-prompt",
                "Interactive HTTPS credentials",
                "Let git prompt in the terminal when credentials are missing. Off by default to avoid hangs",
                s.credential_prompt,
                "toggle:credential_prompt",
                cx,
                p,
            ),
            toggle_row(
                "toggle-auto-fetch",
                "Fetch remotes automatically",
                "Update remote branches in the background. Never pulls, merges or pushes local work",
                s.auto_fetch,
                "toggle:auto_fetch",
                cx,
                p,
            ),
            row(
                "Automatic fetch interval",
                "Minimum time between background fetches; network errors are reported here",
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .children([1u32, 5, 10, 30, 60].into_iter().map(|minutes| {
                        let active = s.auto_fetch_minutes == minutes;
                        Button::new(format!("auto-fetch-{minutes}"))
                            .label(format!("{minutes} min"))
                            .ghost()
                            .h(px(24.))
                            .px_2()
                            .rounded_md()
                            .text_xs()
                            .when(active, |b| b.bg(p.selection).text_color(p.accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.action(&format!("auto_fetch_minutes:{minutes}"));
                                cx.notify();
                            }))
                    }))
                    .into_any_element(),
                p,
            ),
        ],
        p,
    ));
    if let Some(error) = &app.state.auto_fetch_error {
        blocks.push(text_note(trf("Automatic fetch failed: {error}", &[("error", error)]), p));
    }

    blocks.push(card(
        "Local History",
        Some("Snapshots of working files taken before commits, discards, resets and clean, and on demand. They live in .git/gitloom and are never committed."),
        vec![row(
            "Snapshots kept per file",
            "Older snapshots are pruned automatically when a file exceeds the limit",
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .children([10u32, 25, 50, 100, 200].into_iter().map(|keep| {
                    let active = s.local_history_retention == keep;
                    Button::new(format!("lh-retention-{keep}"))
                        .label(format!("{keep}"))
                        .ghost()
                        .h(px(24.))
                        .px_2()
                        .rounded_md()
                        .text_xs()
                        .when(active, |b| b.bg(p.selection).text_color(p.accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("local_history_retention:{keep}"));
                            cx.notify();
                        }))
                }))
                .into_any_element(),
            p,
        )],
        p,
    ));

    blocks
}

fn commit_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    let s = &app.state.settings;
    let mut blocks = Vec::new();
    blocks.push(page_intro(
        "Commit",
        "Commit message generation, templates and signing defaults",
        p,
    ));
    let ai_mode = if s.ai_base_url.trim().is_empty() {
        tr("Local offline generator (no network calls)")
    } else {
        trf("LLM via {url} (falls back to local generator on error)", &[("url", &s.ai_base_url)])
    };
    blocks.push(card(
        "AI Commit Message",
        Some("The magic wand button on the Commit page generates a Conventional Commits message from your staged diff."),
        vec![
            row(
                "Engine",
                "Local rule-based generator works offline out of the box; configure an OpenAI-compatible endpoint to use an LLM.",
                div().text_size(px(11.)).text_color(p.muted).child(ai_mode).into_any_element(),
                p,
            ),
            row(
                "Base URL",
                "e.g. https://api.openai.com/v1 or http://localhost:11434/v1. Leave empty to use the local generator.",
                outline_button("ai-base-url", if s.ai_base_url.is_empty() { tr("Configure…") } else { tr("Edit…") }, "prompt:ai_base_url", cx, p).into_any_element(),
                p,
            ),
            row(
                "API Key",
                if s.ai_api_key.is_empty() { tr("Not set (local mode)") } else { tr("•••••••• (configured)") },
                outline_button("ai-api-key", "Edit…", "prompt:ai_api_key", cx, p).into_any_element(),
                p,
            ),
            row(
                "Model",
                s.ai_model.clone(),
                outline_button("ai-model", "Edit…", "prompt:ai_model", cx, p).into_any_element(),
                p,
            ),
        ],
        p,
    ));
    let tpl_preview = if s.commit_template_text.trim().is_empty() {
        tr("No template configured")
    } else {
        s.commit_template_text.clone().lines().next().unwrap_or("").chars().take(64).collect()
    };
    blocks.push(card(
        "Commit message template",
        Some("Applied into the commit box by the Template button on the Commit page."),
        vec![row(
            "Message template",
            tpl_preview,
            outline_button("commit-template-text", "Edit…", "prompt:commit_template_text", cx, p).into_any_element(),
            p,
        )],
        p,
    ));
    blocks.push(card(
        "Commit signing",
        Some("Format and key are passed to git commit -S; leave the key empty to use git's default."),
        vec![
            toggle_row(
                "toggle-sign-commits",
                "Sign commits",
                "Create GPG-signed commits with git commit -S",
                s.sign_commits,
                "toggle:sign_commits",
                cx,
                p,
            ),
            row(
                "Signing format",
                if s.signing_format.eq_ignore_ascii_case("ssh") { "SSH (gpg.format=ssh)" } else { "GPG / OpenPGP" },
                outline_button("signing-format", "Change", "prompt:signing_format", cx, p).into_any_element(),
                p,
            ),
            row(
                "Signing key",
                s.signing_key.clone().unwrap_or_else(|| tr("(git default user.signingkey)")),
                outline_button("signing-key", "Change", "prompt:signing_key", cx, p).into_any_element(),
                p,
            ),
            toggle_row(
                "toggle-sign-off",
                "Add Signed-off-by",
                "Append a trailer to every commit message",
                s.sign_off,
                "toggle:sign_off",
                cx,
                p,
            ),
        ],
        p,
    ));
    blocks.push(card(
        "Commit Hooks",
        Some("Commands run before or after a commit (configured in Hooks & Actions)."),
        vec![
            row(
                "Pre-commit hook",
                s.pre_commit_hook.clone().unwrap_or_else(|| tr("None")),
                outline_button("commit-hook-pre", "Edit…", "prompt:hook_pre", cx, p).into_any_element(),
                p,
            ),
            row(
                "Post-commit hook",
                s.post_commit_hook.clone().unwrap_or_else(|| tr("None")),
                outline_button("commit-hook-post", "Edit…", "prompt:hook_post", cx, p).into_any_element(),
                p,
            ),
        ],
        p,
    ));
    blocks
}

fn policy_button(policy: UpdatePolicy, current: UpdatePolicy, cx: &Context<GitLoomApp>, p: &Palette) -> Button {
    let selected = current == policy;
    let label = match policy {
        UpdatePolicy::Merge => tr("Merge"),
        UpdatePolicy::Rebase => tr("Rebase"),
    };
    Button::new(format!("update-policy-{label}"))
                .label(label.clone())
        .ghost()
        .h(px(24.))
        .px_3()
        .rounded_md()
        .text_xs()
        .when(selected, |b| b.bg(p.selection).text_color(p.accent))
        .on_click(cx.listener(move |this, _, _, _| {
            this.state.settings.update_policy = policy;
            this.state.pending_save = true;
        }))
}

// ---------------------------------------------------------------------------
// Languages
// ---------------------------------------------------------------------------

const LANGS: &[Lang] = &[
    Lang::System,
    Lang::En,
    Lang::Zh,
    Lang::ZhTw,
    Lang::Ja,
    Lang::Ko,
    Lang::Fr,
    Lang::De,
    Lang::Ru,
    Lang::Es,
    Lang::Pt,
];

fn lang_label(lang: Lang) -> &'static str {
    match lang {
        Lang::System => "System default",
        Lang::En => "English",
        Lang::Zh => "简体中文",
        Lang::ZhTw => "繁體中文",
        Lang::Ja => "日本語",
        Lang::Ko => "한국어",
        Lang::Fr => "Français",
        Lang::De => "Deutsch",
        Lang::Ru => "Русский",
        Lang::Es => "Español",
        Lang::Pt => "Português",
    }
}

fn language_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    let current = app.state.settings.lang;
    // Explicit 4-column rows. Cells are plain clickable divs, not Buttons: a
    // Button with `.flex_1()` keeps its fit-content width inside the stateful
    // style layers, so columns came out unequal. Cells use an explicit
    // quarter-width flex basis: with `flex_1()` (basis 0) taffy gave an empty
    // filler cell a smaller share than the content cells, squeezing the last
    // row out of alignment, while a fixed 25% basis is resolved identically
    // for every row regardless of content or filler.
    let basis = relative(0.25);
    let mut grid: Vec<AnyElement> = Vec::new();
    for chunk in LANGS.chunks(4) {
        let mut row: Vec<AnyElement> = Vec::new();
        for lang in chunk.iter().copied() {
            let active = lang == current;
            row.push(
                div()
                    .id(SharedString::from(format!("lang-{}", lang_label(lang))))
                    .flex_grow(1.)
                    .flex_shrink(1.)
                    .flex_basis(basis)
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .rounded_md()
                    .border_1()
                    .border_color(if active { p.accent } else { p.border_soft })
                    .when(active, |d| d.bg(p.accent_soft))
                    .when(!active, |d| d.hover(|s| s.bg(p.raised)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.settings.lang = lang;
                        gitloom_core::i18n::set_lang(lang);
                        this.state.pending_save = true;
                    }))
                    .child(if active {
                        icon(IconName::Check, 14.).text_color(p.accent).into_any_element()
                    } else {
                        div().w(px(14.)).into_any_element()
                    })
                    .child(div().text_size(px(12.)).text_color(p.fg).child(tr(lang_label(lang))))
                    .into_any_element(),
            );
        }
        // Pad the last row with an invisible spacer sharing the same flex
        // basis as the real cells (3 langs must not stretch wider, and the
        // spacer must resolve to the same width as the cells above).
        while row.len() < 4 {
            row.push(
                div()
                    .flex_grow(1.)
                    .flex_shrink(1.)
                    .flex_basis(basis)
                    .h(px(40.))
                    .into_any_element(),
            );
        }
        grid.push(div().flex().gap_2().w_full().children(row).into_any_element());
    }
    vec![
        page_intro("Languages", "Choose the language for the GitLoom interface.", p),
        card(
            "Interface language",
            Some("Interface labels are translated by the project; some messages come from git itself and follow its own locale."),
            vec![div().flex().flex_col().gap_2().px_2().pb_2().children(grid).into_any_element()],
            p,
        ),
    ]
}

// ---------------------------------------------------------------------------
// Keymap
// ---------------------------------------------------------------------------

const KEYMAP_ACTIONS: &[(&str, &str)] = &[
    ("open_commit", "Open Commit"),
    ("commit", "Commit"),
    ("commit_push", "Commit and Push"),
    ("push", "Push"),
    ("pull", "Pull"),
    ("fetch", "Fetch"),
    ("update", "Update Project"),
    ("refresh", "Refresh"),
    ("rollback", "Rollback"),
    ("diff", "Show Diff"),
    ("prompt:find_action", "Find Action"),
    ("menu:git", "Git Menu"),
    ("history_cherry_pick", "Cherry-pick"),
    ("history_revert", "Revert"),
    ("history_reword", "Reword…"),
    ("history_drop", "Drop…"),
    ("history_reset_soft", "Reset (Soft)…"),
    ("history_reset_mixed", "Reset (Mixed)…"),
    ("history_reset_hard", "Reset (Hard)…"),
    ("history_checkout", "Checkout Revision (detached)…"),
    ("history_new_branch", "New Branch Here…"),
    ("history_new_tag", "New Tag Here…"),
    ("history_rebase_plan", "Interactive Rebase…"),
    ("history_copy_hash", "Copy Commit Hash"),
    ("history_copy_subject", "Copy Commit Subject"),
];

fn keymap_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    let mono = Theme::global(cx).mono_font_family.clone();
    let mut rows: Vec<AnyElement> = Vec::new();
    for (action, label) in KEYMAP_ACTIONS {
        let binding = app
            .state
            .settings
            .keymap
            .get(*action)
            .cloned()
            .unwrap_or_else(|| tr("Not assigned"));
        let conflict = conflicting_action(&app.state.settings.keymap, action, &binding);
        let mut desc = action.to_string();
        if let Some(conflict) = &conflict {
            desc = format!("{desc}  ·  {}", trf("conflicts with {conflict}", &[("conflict", conflict)]));
        }
        // Status first, then the binding: a green check means the shortcut is
        // conflict-free, a red cross means it clashes with another action
        // (named in the description under the row title).
        let (status_bg, status_glyph, status_fg) = if conflict.is_some() {
            (p.del_bg, IconName::CircleX, p.danger)
        } else {
            (p.add_bg, IconName::CircleCheck, p.ok)
        };
        let status = div()
            .size(px(18.))
            .flex_shrink_0()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(status_bg)
            .child(icon(status_glyph, 12.).text_color(status_fg))
            .into_any_element();
        let control = div()
            .flex()
            .items_center()
            .gap_2()
            .child(status)
            .child(badge(binding, true, cx, p))
            .child(
                Button::new(format!("keymap-edit-{action}"))
                    .label(tr("Edit"))
                    .ghost()
                    .h(px(26.))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(p.border_soft)
                    .text_xs()
                    .text_color(p.fg)
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.action(&format!("keymap_edit:{action}"));
                    })),
            )
            .into_any_element();
        rows.push(row(format!("{}  ({})", tr(label), action), desc, control, p));
    }
    let reset = Button::new("keymap-reset")
        .label(tr("Restore defaults"))
        .ghost()
        .h(px(26.))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(p.border_soft)
        .text_xs()
        .text_color(p.fg)
        .on_click(cx.listener(|this, _, _, _| {
            this.state.settings.keymap = default_keymap();
            this.state.pending_save = true;
            this.state.notice = Some(tr("Keyboard shortcuts restored"));
        }))
        .into_any_element();
    vec![
        page_intro(
            "Keymap",
            "Click Edit and press the key combination you want to assign. A green check marks a conflict-free shortcut; a red cross marks a conflict with another action, so the assignment cannot be saved.",
            p,
        ),
        card("Workspace shortcuts", None, rows, p),
        card(
            "Reset",
            None,
            vec![row("Restore defaults", "Replace every shortcut with the built-in keymap", reset, p)],
            p,
        ),
        text_note(
            trf(
                "Shortcut names are stored as text, e.g. Ctrl+Shift+A. The currently loaded mono font is {font}.",
                &[("font", &mono)],
            ),
            p,
        ),
    ]
}

// ---------------------------------------------------------------------------
// Hooks and custom actions
// ---------------------------------------------------------------------------

fn hook_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    let s = &app.state.settings;
    let pre = s
        .pre_commit_hook
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| tr("Not set"));
    let post = s
        .post_commit_hook
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| tr("Not set"));

    let mut blocks = vec![page_intro(
        "Hooks & Actions",
        "Run commands around a commit or launch your own scripts without leaving GitLoom.",
        p,
    )];
    blocks.push(card(
        "Commit hooks",
        Some("Commands run with the repository root as the working directory. Leave a command empty to clear it."),
        vec![
            row("Pre-commit hook", pre, outline_button("hook-pre", "Edit", "prompt:hook_pre", cx, p).into_any_element(), p),
            row("Post-commit hook", post, outline_button("hook-post", "Edit", "prompt:hook_post", cx, p).into_any_element(), p),
        ],
        p,
    ));

    let mut action_rows: Vec<AnyElement> = Vec::new();
    let mut names: Vec<&String> = s.custom_actions.keys().collect();
    names.sort();
    if names.is_empty() {
        action_rows.push(text_note(
            "No custom actions yet. Add one with a name and the command line to run.",
            p,
        ));
    }
    for name in names {
        let command = s.custom_actions.get(name).cloned().unwrap_or_default();
        let name_owned = name.clone();
        let run_name = name.clone();
        let edit_name = name.clone();
        let remove_name = name.clone();
        let control = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                Button::new(format!("ca-run-{name}"))
                    .label(tr("Run"))
                    .ghost()
                    .h(px(26.))
                    .px_2()
                    .text_xs()
                    .text_color(p.accent)
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.action(&format!("run_script:{run_name}"));
                        this.state.set_tab(Tab::Console);
                    })),
            )
            .child(
                Button::new(format!("ca-edit-{name}"))
                    .label(tr("Edit"))
                    .ghost()
                    .h(px(26.))
                    .px_2()
                    .text_xs()
                    .text_color(p.muted)
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.action(&format!("prompt:custom_action_edit:{edit_name}"));
                    })),
            )
            .child(
                Button::new(format!("ca-del-{name}"))
                    .label(tr("Delete"))
                    .ghost()
                    .h(px(26.))
                    .px_2()
                    .text_xs()
                    .text_color(p.muted)
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.action(&format!("remove_custom_action:{remove_name}"));
                    })),
            )
            .into_any_element();
        action_rows.push(row(
            name_owned.clone(),
            command,
            control,
            p,
        ));
    }
    action_rows.push(row(
        "New custom action",
        "Opens a prompt. Use the format  name = command",
        outline_button("ca-add", "Add action", "prompt:custom_action", cx, p).into_any_element(),
        p,
    ));
    blocks.push(card(
        "Custom actions",
        Some("Running an action switches to the Console so you can inspect its output."),
        action_rows,
        p,
    ));

    blocks.push(card(
        "Staging list",
        Some("Appearance → Editor & diff contains the staging-area grouping switch."),
        vec![toggle_row(
            "hooks-toggle-staging",
            "Staging area",
            "Group changes into Staged and Unstaged lists in the commit view",
            s.staging_area,
            "toggle:staging_area",
            cx,
            p,
        )],
        p,
    ));
    blocks
}

// ---------------------------------------------------------------------------
// Updates
// ---------------------------------------------------------------------------

fn updates_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    let current = env!("CARGO_PKG_VERSION");
    let mut blocks: Vec<AnyElement> = vec![page_intro(
        "Updates",
        "Check GitHub Releases for a newer GitLoom build.",
        p,
    )];

    let mut source_children = Vec::new();
    for (id, label, desc) in [
        ("github", "GitHub Releases", "Read the official release feed directly from GitHub."),
        ("mirror", "GitHub mirror", "Read the same releases through gh-proxy.com."),
    ] {
        let active = crate::updates::source_id(&app.state.settings.update_source) == id;
        source_children.push(row(
            label,
            desc,
            Button::new(format!("update-source-{id}"))
                .label(if active { tr("Selected") } else { tr("Select") })
                .ghost()
                .h(px(26.))
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(if active { p.accent } else { p.border_soft })
                .when(active, |b| b.bg(p.accent_soft))
                .text_xs()
                .text_color(if active { p.accent } else { p.fg })
                .on_click(cx.listener({
                    let action = format!("updates:source:{id}");
                    move |this, _, _, cx| this.menu_action(&action, cx)
                }))
                .into_any_element(),
            p,
        ));
    }
    blocks.push(card(
        "Update source",
        Some("Choose where GitLoom reads release announcements."),
        source_children,
        p,
    ));

    let mut check_children: Vec<AnyElement> = vec![row(
        "Installed version",
        "The version running on this computer",
        div().text_size(px(12.)).text_color(p.fg).child(format!("v{current}")).into_any_element(),
        p,
    )];
    check_children.push(toggle_row(
        "updates-auto-check",
        "Check for updates automatically",
        "Look for a newer release when GitLoom starts",
        app.state.settings.auto_check_updates,
        "toggle:auto_check_updates",
        cx,
        p,
    ));
    if app.state.update_loading {
        check_children.push(text_note("Checking for updates…", p));
    } else if let Some(error) = &app.state.update_error {
        check_children.push(text_note(
            trf("Update check failed: {error}", &[("error", error.as_str())]),
            p,
        ));
    } else if app.state.update_checked {
        let newer = app
            .state
            .update_entries
            .first()
            .filter(|entry| crate::updates::is_newer(&entry.version, current));
        match newer {
            Some(entry) => check_children.push(text_note(
                trf(
                    "GitLoom v{version} is available. Open its release notes below.",
                    &[("version", entry.version.as_str())],
                ),
                p,
            )),
            None => check_children.push(text_note("You are up to date.", p)),
        }
    }
    check_children.push(row(
        "Check for updates",
        "Fetch the latest releases from the selected source",
        Button::new("updates-check")
            .label(if app.state.update_loading { tr("Checking…") } else { tr("Check for updates") })
            .ghost()
            .h(px(28.))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(p.border_soft)
            .text_xs()
            .text_color(p.fg)
            .on_click(cx.listener(|this, _, _, cx| this.menu_action("updates:check", cx)))
            .into_any_element(),
        p,
    ));
    blocks.push(card(
        "Updates",
        Some("Release checks run in the background and never interrupt your work."),
        check_children,
        p,
    ));

    let mut note_children: Vec<AnyElement> = Vec::new();
    if app.state.update_entries.is_empty() {
        note_children.push(text_note(
            if app.state.update_loading {
                "Checking for updates…"
            } else {
                "No releases loaded yet. Use Check for updates above."
            },
            p,
        ));
    } else {
        for (index, entry) in app.state.update_entries.iter().enumerate() {
            let open = app.state.update_expanded == Some(index);
            let url = entry.url.clone();
            let date = entry.date.chars().take(10).collect::<String>();
            note_children.push(
                Button::new(format!("release-note-{index}"))
                    .label("")
                    .ghost()
                    .w_full()
                    .h(px(38.))
                    .px_3()
                    .rounded_md()
                    .border_1()
                    .border_color(if open { p.accent } else { p.border_soft })
                    .when(open, |b| b.bg(p.accent_soft))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.update_expanded = if this.state.update_expanded == Some(index) {
                            None
                        } else {
                            Some(index)
                        };
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.fg)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("v{}", entry.version)),
                            )
                            .child(div().text_size(px(11.)).text_color(p.muted).child(date))
                            .child(div().flex_1())
                            .child(div().text_size(px(12.)).text_color(p.muted).child(if open { "▾" } else { "▸" })),
                    )
                    .into_any_element(),
            );
            if open {
                note_children.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .px_3()
                        .pb_3()
                        .child(
                            div()
                                .w_full()
                                .text_size(px(12.))
                                .text_color(p.fg)
                                .child(if entry.notes.trim().is_empty() {
                                    tr("No release notes for this version.").to_string()
                                } else {
                                    entry.notes.clone()
                                }),
                        )
                        .child(
                            Button::new(format!("release-open-{index}"))
                                .label(tr("Open release"))
                                .ghost()
                                .h(px(26.))
                                .px_2()
                                .rounded_md()
                                .border_1()
                                .border_color(p.border_soft)
                                .text_xs()
                                .text_color(p.fg)
                                .on_click(cx.listener(move |_, _, _, _| open_url(&url)))
                                .into_any_element(),
                        )
                        .into_any_element(),
                );
            }
        }
    }
    blocks.push(card(
        "Release notes",
        Some("Recent releases from the selected update source."),
        note_children,
        p,
    ));
    blocks
}

// ---------------------------------------------------------------------------
// About
// ---------------------------------------------------------------------------

pub(crate) fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let widen = |text: &str| -> Vec<u16> {
            text.encode_utf16().chain(std::iter::once(0)).collect()
        };
        let operation = widen("open");
        let target = widen(url);
        // ShellExecuteW hands the URL to the default browser without spawning
        // a console window (which made `cmd /C start` flash on screen).
        unsafe {
            let _ = ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        let _ = url;
    }
}

struct DeviceSummary {
    os: String,
    host: String,
    memory: String,
    arch: String,
}

fn device_summary() -> &'static DeviceSummary {
    static DEVICE: OnceLock<DeviceSummary> = OnceLock::new();
    DEVICE.get_or_init(|| {
        let os = sysinfo::System::long_os_version()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| std::env::consts::OS.to_string());
        let host = sysinfo::System::host_name()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "Unknown".to_string());
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        let total = system.total_memory();
        let memory = if total > 0 {
            format!("{:.1} GB", total as f64 / (1024.0 * 1024.0 * 1024.0))
        } else {
            "Unknown".to_string()
        };
        DeviceSummary {
            os,
            host,
            memory,
            arch: std::env::consts::ARCH.to_string(),
        }
    })
}

fn about_blocks(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
    let version = env!("CARGO_PKG_VERSION");
    let link_row = |id: &'static str, label: &'static str, url: &'static str, cx: &Context<GitLoomApp>, p: &Palette| {
        row(
            label,
            url,
            Button::new(id)
                .label(tr("Open"))
                .ghost()
                .h(px(26.))
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(p.border_soft)
                .text_xs()
                .text_color(p.fg)
                .on_click(cx.listener(move |this, _, _, _| {
                    let _ = this;
                    open_url(url);
                }))
                .into_any_element(),
            p,
        )
    };

    let info_value = |text: String, p: &Palette| -> AnyElement {
        div().text_size(px(11.)).text_color(p.muted).child(text).into_any_element()
    };
    let device = device_summary();
    let (repo_desc, branch) = match &app.state.repo {
        Some(repo) => {
            let branch = if app.state.status.detached {
                tr("Detached HEAD").to_string()
            } else if let Some(branch) = app.state.status.branch.as_deref() {
                branch.to_string()
            } else {
                "—".to_string()
            };
            (repo.root.display().to_string(), branch)
        }
        None => (tr("No repository").to_string(), "—".to_string()),
    };

    vec![
        page_intro("About GitLoom", "A native Git client built with Rust and GPUI.", p),
        card(
            "GitLoom",
            None,
            vec![div()
                .flex()
                .items_center()
                .gap_4()
                .px_2()
                .py_4()
                .child(img(app_view::logo_image()).w(px(64.)).h(px(64.)).flex_none())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child("GitLoom"))
                        .child(div().text_size(px(12.)).text_color(p.muted).child(trf("Version {version}", &[("version", version)])))
                        .child(div().text_size(px(11.)).text_color(p.muted).child(tr("Fast, local-first and keyboard-first."))),
                )
                .into_any_element()],
            p,
        ),
        card(
            "Repository",
            None,
            vec![row(
                "Current repository",
                repo_desc,
                info_value(branch, p),
                p,
            )],
            p,
        ),
        card(
            "Device",
            None,
            vec![
                row("Operating system", "", info_value(device.os.clone(), p), p),
                row("Computer name", "", info_value(device.host.clone(), p), p),
                row("Architecture", "", info_value(device.arch.clone(), p), p),
                row("Memory", "", info_value(device.memory.clone(), p), p),
            ],
            p,
        ),
        card(
            "Links",
            None,
            vec![
                link_row("about-github", "Project home", "https://github.com/yiqiui/gitloom", cx, p),
                link_row("about-license", "License", "https://github.com/yiqiui/gitloom/blob/main/LICENSE", cx, p),
            ],
            p,
        ),
        card(
            "Thanks",
            None,
            vec![
                row("GPUI", "Interface toolkit", div().text_size(px(11.)).text_color(p.muted).child("gpui / gpui-kit").into_any_element(), p),
                row("gitloom-core", "Git operations, diff and model layer", div().text_size(px(11.)).text_color(p.muted).child(tr("local crate")).into_any_element(), p),
            ],
            p,
        ),
        text_note(
            "GitLoom stores its settings in ~/.gitloom/settings.toml. This build is an independent native rewrite.",
            p,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_uses_valid_opaque_hex_colors() {
        for preset in PRESETS {
            for color in [
                preset.accent,
                preset.background,
                preset.panel,
                preset.text,
                preset.button,
                preset.border,
            ] {
                assert!(
                    hex(color).is_some(),
                    "preset {} has invalid color {color}",
                    preset.id
                );
            }
        }
    }

    #[test]
    fn preset_ids_are_unique() {
        for (i, preset) in PRESETS.iter().enumerate() {
            for other in PRESETS.iter().skip(i + 1) {
                assert_ne!(preset.id, other.id);
            }
        }
    }

    #[test]
    fn unknown_preset_keeps_the_users_colors() {
        let mut ct = gitloom_core::settings::CustomTheme { accent: "#123456".into(), ..Default::default() };
        apply_preset(&mut ct, "removed-in-an-older-build");
        assert_eq!(ct.accent, "#123456");
    }

    #[test]
    fn shift_hex_clamps_each_channel_and_rejects_bad_input() {
        assert_eq!(shift_hex("#FF00AA", 16).as_deref(), Some("#FF10BA"));
        assert_eq!(shift_hex("#000000", -16).as_deref(), Some("#000000"));
        assert_eq!(shift_hex("#ffffff", 16).as_deref(), Some("#FFFFFF"));
        assert_eq!(shift_hex("not-a-color", 16), None);
        assert_eq!(shift_hex("#FFF", 16), None);
        assert_eq!(shift_hex("#aéaé", 16), None);
    }
}
