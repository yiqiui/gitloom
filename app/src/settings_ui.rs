//! Settings pages.
//!
//! The settings layout follows the same DESIGN.md rules as the workspace:
//! quiet surfaces, semantic color tokens, one accent, and dense but breathing
//! rows. Every control writes to the real `Settings` model immediately.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::gpui::{div, img, px, AnyElement, Context, FontWeight, SharedString};
use gpui_kit::prelude::*;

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
    ("languages", "Languages", IconName::Globe),
    ("keymap", "Keymap", IconName::Keyboard),
    ("hooks", "Hooks & Actions", IconName::SquareTerminal),
    ("about", "About", IconName::Github),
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
    let current = TABS
        .iter()
        .find(|(id, _, _)| *id == app.state.settings_tab)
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
        "languages" => language_blocks(app, cx, p),
        "keymap" => keymap_blocks(app, cx, p),
        "hooks" => hook_blocks(app, cx, p),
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
        .id("settings-scroll")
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
    for preset in PRESETS {
        let active = ct.preset == preset.id;
        let swatch = hex(preset.background).unwrap_or(p.bg);
        let accent = hex(preset.accent).unwrap_or(p.accent);
        preset_cards.push(
            Button::new(format!("preset-{}", preset.id))
                .label("")
                .ghost()
                .w(px(244.))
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
    card(
        "Color theme",
        Some("Curated palettes with the contrast tuned for long sessions."),
        vec![div()
            .flex()
            .flex_wrap()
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
            .on_click(cx.listener(|this, _, _, _| {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                {
                    this.state.settings.custom_theme.background_image =
                        Some(path.display().to_string());
                    this.state.pending_save = true;
                }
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

fn appearance_editor_card(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    card(
        "Editor & diff",
        Some("These switches take effect immediately in the commit and history views."),
        vec![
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
            row(
                "Editor font size",
                "10–20 pt. Applies to the interface and the diff viewer",
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("font-dec")
                            .label("−")
                            .ghost()
                            .compact()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded_md()
                            .border_1()
                            .border_color(p.border_soft)
                            .text_color(p.muted)
                            .on_click(cx.listener(|this, _, _, _| this.menu_action("font:-"))),
                    )
                    .child(
                        div()
                            .min_w(px(44.))
                            .text_center()
                            .text_size(px(12.))
                            .text_color(p.fg)
                            .child(format!("{:.0} px", app.state.settings.font_size)),
                    )
                    .child(
                        Button::new("font-inc")
                            .label("+")
                            .ghost()
                            .compact()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded_md()
                            .border_1()
                            .border_color(p.border_soft)
                            .text_color(p.muted)
                            .on_click(cx.listener(|this, _, _, _| this.menu_action("font:+"))),
                    )
                    .into_any_element(),
                p,
            ),
        ],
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

fn field_of<'a>(
    ct: &'a gitloom_core::settings::CustomTheme,
    field: ColorField,
) -> &'a str {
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
    let clone_dir = s.default_clone_dir.clone().unwrap_or_else(|| std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_else(|_| ".".into()));

    let mut blocks = vec![page_intro("Git", "Configure the Git executable, network access and update strategy.", p)];
    blocks.push(card(
        "Executable & environment",
        None,
        vec![
            row("Git executable", effective_path, outline_button("git-exe", "Change", "prompt:git_path", cx, p).into_any_element(), p),
            row("HTTP(S) proxy", proxy, outline_button("git-proxy", "Change", "prompt:proxy", cx, p).into_any_element(), p),
            row("SSH private key", key, outline_button("git-ssh", "Change", "prompt:ssh_key", cx, p).into_any_element(), p),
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
        ],
        p,
    ));

    blocks.push(card(
        "Commit signing",
        Some("Signing uses your repository's user.signingkey or gpg.ssh configuration."),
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
    let mut choices: Vec<AnyElement> = Vec::new();
    for lang in LANGS.iter().copied() {
        let active = lang == current;
        choices.push(
            Button::new(format!("lang-{}", lang_label(lang)))
                .label("")
                .ghost()
                .w(px(246.))
                .h(px(40.))
                .px_3()
                .rounded_md()
                .border_1()
                .border_color(if active { p.accent } else { p.border_soft })
                .when(active, |b| b.bg(p.accent_soft))
                .on_click(cx.listener(move |this, _, _, _| {
                    this.state.settings.lang = lang;
                    gitloom_core::i18n::set_lang(lang);
                    this.state.pending_save = true;
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .child(if active {
                            icon(IconName::Check, 14.).text_color(p.accent).into_any_element()
                        } else {
                            div().w(px(14.)).into_any_element()
                        })
                        .child(div().text_size(px(12.)).text_color(p.fg).child(lang_label(lang))),
                )
                .into_any_element(),
        );
    }
    vec![
        page_intro("Languages", "Choose the language for the GitLoom interface.", p),
        card(
            "Interface language",
            Some("Interface labels are translated by the project; some messages come from git itself and follow its own locale."),
            vec![div().flex().flex_wrap().gap_2().px_2().pb_2().children(choices).into_any_element()],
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
        let mut desc = action.to_string();
        if let Some(conflict) = conflicting_action(&app.state.settings.keymap, action, &binding) {
            desc = format!("{desc}  ·  {}", trf("conflicts with {conflict}", &[("conflict", &conflict)]));
        }
        let control = div()
            .flex()
            .items_center()
            .gap_2()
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
            "Click Edit and press the key combination you want to assign. Conflicts are rejected.",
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
// About
// ---------------------------------------------------------------------------

fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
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

fn about_blocks(_app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> Vec<AnyElement> {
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
        let mut ct = gitloom_core::settings::CustomTheme::default();
        ct.accent = "#123456".into();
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
