//! Consumer-grade settings pages (macOS System Settings / iOS / WeChat PC style).
//! Strict two-column alignment, uniform cards, clean typography, no debug text.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::Icon;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::gpui::{Context, Hsla, MouseButton, Window, div, px};
use gpui_kit::prelude::*;

use gitloom_core::i18n::tr;
use gitloom_core::settings::Lang;

use crate::{GitLoomApp, hex};

const SIDEBAR_W: f32 = 214.;
const CARD_W: f32 = 660.;
const LABEL_W: f32 = 190.;

fn icon(name: IconName) -> gpui_kit::component::Icon {
    Icon::new(name).size(px(16.))
}

fn card(title: impl Into<gpui_kit::gpui::SharedString>, body: gpui_kit::gpui::AnyElement, panel: Hsla, border: Hsla, fg: Hsla) -> gpui_kit::gpui::AnyElement {
    div().flex().flex_col().w(px(CARD_W)).rounded_lg()
        .bg(panel)
        .border_1().border_color(border.opacity(0.7))
        .child(
            div().px_4().pt_3().pb_2()
                .text_xs().text_color(fg.opacity(0.55))
                .child(title.into()),
        )
        .child(body)
        .into_any_element()
}

fn row(
    label: impl Into<gpui_kit::gpui::SharedString>,
    desc: Option<&str>,
    control: gpui_kit::gpui::AnyElement,
    last: bool,
    border: Hsla,
    fg: Hsla,
) -> gpui_kit::gpui::AnyElement {
    div().flex().items_center().gap_3().h(px(48.)).px_4()
        .when(!last, |d| d.border_b_1().border_color(border.opacity(0.45)))
        .child(
            div().w(px(LABEL_W)).flex_shrink_0().flex_col().gap_px()
                .child(div().text_xs().text_color(fg).child(label.into()))
                .when_some(desc, |d, s| {
                    d.child(div().text_xs().text_color(fg.opacity(0.45)).child(s.to_string()))
                }),
        )
        .child(div().flex_1().flex().justify_end().items_center().child(control))
        .into_any_element()
}

fn switch(id: &str, on: bool, cx: &Context<GitLoomApp>, f: impl Fn(&mut GitLoomApp) + 'static) -> gpui_kit::gpui::AnyElement {
    let track = if on { hex("#34C759").unwrap_or(Theme::global(cx).colors.primary) }
                else { Theme::global(cx).colors.border };
    let knob = if on { "#FFFFFF" } else { "#FFFFFF" };
    let _ = knob;
    div().w(px(38.)).h(px(22.)).rounded_full().bg(track)
        .flex().items_center().px_px()
        .when(!on, |d| d.justify_start())
        .when(on, |d| d.justify_end())
        .child(div().w(px(18.)).h(px(18.)).rounded_full().bg(hex("#FFFFFF").unwrap_or(Theme::global(cx).colors.foreground)))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| f(this)))
        .into_any_element()
}

fn segmented(
    id: &str,
    options: &[(&str, &str)],
    selected: usize,
    cx: &Context<GitLoomApp>,
    on_select: impl Fn(&mut GitLoomApp, usize) + 'static,
) -> gpui_kit::gpui::AnyElement {
    let on_select = std::rc::Rc::new(on_select);
    let mut items = Vec::new();
    for (i, (key, label)) in options.iter().enumerate() {
        let is_sel = i == selected;
        let sel_id = format!("seg-{id}-{key}");
        items.push(
            Button::new(sel_id)
                .label(label.to_string())
                .ghost()
                .h(px(26.))
                .px_3()
                .rounded_md()
                .text_xs()
                .when(is_sel, |b| b.bg(hex("#4A4D52").unwrap_or(Theme::global(cx).colors.primary)).text_color(hex("#FFFFFF").unwrap_or_default()))
                .on_click(cx.listener({
                    let f = on_select.clone();
                    move |this, _, _, _| f(this, i)
                }))
                .into_any_element(),
        );
    }
    div().flex().items_center().gap_px().h(px(32.)).px_px()
        .rounded_lg().bg(Theme::global(cx).colors.border.opacity(0.45))
        .children(items)
        .into_any_element()
}

pub fn render_settings(
    app: &GitLoomApp,
    _window: &mut Window,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let active = app.state.settings_tab.clone();
    let cats = [
        ("appearance", IconName::Paintbrush),
        ("general", IconName::Settings),
        ("keymap", IconName::Keyboard),
        ("languages", IconName::Globe),
        ("advanced", IconName::SlidersHorizontal),
        ("about", IconName::Info),
    ];
    let mut nav = Vec::new();
    for (id, ic) in cats {
        let is_active = active == id;
        let id_s = id.to_string();
        nav.push(
            Button::new(format!("set-nav-{id}"))
                .icon(icon(ic).text_color(if is_active { accent } else { fg.opacity(0.75) }))
                .label(tr(label_key(id)))
                .ghost()
                .justify_start()
                .w(px(186.))
                .h(px(34.))
                .text_xs()
                .when(is_active, |b| b.bg(accent.opacity(0.22)))
                .on_click(cx.listener(move |this, _, _, _| {
                    this.state.settings_tab = id_s.clone();
                    this.state.settings.settings_tab = id_s.clone();
                    this.state.pending_save = true;
                }))
                .into_any_element(),
        );
    }
    let sidebar = div().flex().flex_col().w(px(SIDEBAR_W)).flex_shrink_0()
        .gap_px().py_3().px_2().bg(panel).border_r_1().border_color(border.opacity(0.7))
        .children(nav)
        .into_any_element();
    let page = render_body(app, cx, &active, panel, border, fg, accent);
    div().flex().flex_1().min_h_0()
        .child(sidebar)
        .child(div().id("settings-scroll").flex_1().min_w_0().overflow_y_scroll().child(page))
        .into_any_element()
}

fn label_key(id: &str) -> &'static str {
    match id {
        "appearance" => "Appearance",
        "general" => "General",
        "languages" => "Language",
        "keymap" => "Keymap",
        "advanced" => "Advanced",
        _ => "About GitLoom",
    }
}

fn page_wrap(title: impl Into<gpui_kit::gpui::SharedString>, cards: Vec<gpui_kit::gpui::AnyElement>, fg: Hsla) -> gpui_kit::gpui::AnyElement {
    div().flex().flex_col().gap_4().p_5()
        .child(div().text_xl().text_color(fg).child(title.into()))
        .children(cards)
        .into_any_element()
}

fn render_body(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    active: &str,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    match active {
        "appearance" => render_appearance(app, cx, panel, border, fg, accent),
        "languages" => render_languages(app, cx, panel, border, fg, accent),
        "general" | "git" => render_general(app, cx, panel, border, fg),
        "keymap" => render_keymap(app, cx, panel, border, fg, accent),
        "advanced" | "hooks" => render_advanced(app, cx, panel, border, fg),
        _ => render_about(app, cx, panel, border, fg, accent),
    }
}

fn render_appearance(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let presets = [
        ("idea-dark", "IDEA Dark", "#2B2D30", "#3C3F41", "#4C8BF5", "#BBBBBB", "#4B4E51", false),
        ("idea-light", "IDEA Light", "#F7F8FA", "#FFFFFF", "#3574F0", "#1E1F22", "#D0D4DA", true),
        ("midnight", "Midnight", "#0F1B24", "#162733", "#2DD4BF", "#DCEAF0", "#2C4857", false),
        ("nord", "Nord", "#2E3440", "#3B4252", "#88C0D0", "#D8DEE9", "#4C566A", false),
        ("dracula", "Dracula", "#282A36", "#343746", "#BD93F9", "#F8F8F2", "#44475A", false),
        ("solarized", "Solarized", "#002B36", "#073642", "#2AA198", "#93A1A1", "#586E75", false),
        ("gruvbox", "Gruvbox", "#282828", "#32302F", "#FABD2F", "#EBDBB2", "#504945", false),
        ("github", "GitHub", "#0D1117", "#161B22", "#58A6FF", "#C9D1D9", "#30363D", false),
        ("monokai", "Monokai", "#272822", "#34352F", "#A6E22E", "#F8F8F2", "#49483E", false),
        ("tokyo", "Tokyo Night", "#1A1B26", "#24283B", "#7AA2F7", "#C0CAF5", "#3B4261", false),
        ("light", "Paper", "#FFFFFF", "#F5F6F8", "#2563EB", "#1F2328", "#D0D7DE", true),
        ("forest", "Forest", "#1B2B26", "#253B34", "#4ADE80", "#E2F5EB", "#3A5A4E", false),
    ];
    let current = app.state.settings.custom_theme.preset.clone();
    let mut cards_row: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    for (id, name, bg, pan, acc, txt, brd, is_light) in presets.iter() {
        let is_cur = current == *id;
        let label_fg = if *is_light { "#1E1F22" } else { "#E5E7EB" };
        let (id, bg, pan, acc, txt, brd) = (
            id.to_string(), bg.to_string(), pan.to_string(), acc.to_string(), txt.to_string(), brd.to_string(),
        );
        let (id_c, bg_c, acc_c) = (id.clone(), bg.clone(), acc.clone());
        let name_s = name.to_string();
        let light = *is_light;
        let _ = light;
        cards_row.push(
            div().flex().flex_col().w(px(140.)).flex_shrink_0().rounded_lg()
                .border_2().border_color(if is_cur { accent } else { hex(brd.as_str()).unwrap_or(border) })
                .bg(hex(&bg_c).unwrap_or(panel))
                .p_2().gap_2()
                .child(
                    div().flex().items_center().gap_2()
                        .child(div().w(px(12.)).h(px(12.)).rounded_full().bg(hex(&acc_c).unwrap_or(accent)).into_any_element())
                        .child(div().w(px(12.)).h(px(12.)).rounded_full().bg(hex(&pan).unwrap_or(border)).into_any_element())
                        .child(div().flex_1())
                        .when(is_cur, |d| d.child(icon(IconName::Check).size(px(12.))))
                        .into_any_element(),
                )
                .child(div().text_xs().text_color(hex(label_fg).unwrap_or(fg)).whitespace_nowrap().child(name_s))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| {
                    let t = &mut this.state.settings.custom_theme;
                    t.preset = id.clone(); t.background = bg.clone(); t.panel = pan.clone();
                    t.accent = acc.clone(); t.text = txt.clone(); t.button = pan.clone(); t.border = brd.clone();
                    this.state.save_settings();
                    this.pending_custom_theme = true;
                }))
                .into_any_element(),
        );
    }
    let mut grid_rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    let mut it = cards_row.into_iter();
    loop {
        let chunk: Vec<_> = it.by_ref().take(4).collect();
        if chunk.is_empty() { break; }
        grid_rows.push(div().flex().gap_3().children(chunk).into_any_element());
    }
    let theme_grid = div().px_4().pb_4().flex().flex_col().gap_3().children(grid_rows).into_any_element();

    let mode_selected = if app.theme.is_dark() { 1 } else { 0 };
    let mode_seg = segmented("appearance-mode", &[(tr("Light").as_str(), tr("Light").as_str()), (tr("Dark").as_str(), tr("Dark").as_str())],
        mode_selected, cx, |this, idx| {
            let m = if idx == 0 { ThemeMode::Light } else { ThemeMode::Dark };
            this.theme = m;
            this.pending_theme = Some(m);
        });

    let fs = app.state.settings.font_size;
    let stepper = div().flex().items_center().h(px(28.)).rounded_md().bg(border.opacity(0.4))
        .child(
            Button::new("font-dec").label("−").ghost().w(px(28.)).h(px(28.))
                .on_click(cx.listener(|this, _, _, _| {
                    this.state.settings.font_size = (this.state.settings.font_size - 1.0).max(10.0);
                    this.state.save_settings(); this.pending_font_size = true;
                })),
        )
        .child(div().w(px(52.)).text_xs().child(format!("{:.0} px", fs)))
        .child(
            Button::new("font-inc").label("+").ghost().w(px(28.)).h(px(28.))
                .on_click(cx.listener(|this, _, _, _| {
                    this.state.settings.font_size = (this.state.settings.font_size + 1.0).min(20.0);
                    this.state.save_settings(); this.pending_font_size = true;
                })),
        )
        .into_any_element();

    let general = card(tr("Appearance mode"), div().flex().flex_col()
        .child(row(&tr("Theme"), None, mode_seg, false, border, fg))
        .child(row(&tr("Font size"), None, stepper, true, border, fg))
        .into_any_element(), panel, border, fg);

    let t = &app.state.settings.custom_theme;
    let is_zh = app.state.settings.lang == Lang::Zh;
    let zh = |z: &str, en: &str| if is_zh { z.to_string() } else { tr(en) };
    let fields = [
        ("bg-color", zh("背景", "Background"), t.background.as_str()),
        ("panel-color", zh("面板", "Panel"), t.panel.as_str()),
        ("accent-color", zh("强调色", "Accent"), t.accent.as_str()),
        ("text-color", zh("文字", "Text"), t.text.as_str()),
        ("button-color", zh("按钮", "Button"), t.button.as_str()),
        ("border-color", zh("边框", "Border"), t.border.as_str()),
    ];
    let mut color_rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    for (i, (key, label, val)) in fields.iter().enumerate() {
        let k: &'static str = match *key {
            "bg-color" => "bg-color", "panel-color" => "panel-color", "accent-color" => "accent-color",
            "text-color" => "text-color", "button-color" => "button-color", _ => "border-color",
        };
        let label_s = label.to_string();
        let ctrl = color_control(k, val, cx, move |this, new_hex| {
            let t = &mut this.state.settings.custom_theme;
            match k {
                "bg-color" => t.background = new_hex,
                "panel-color" => t.panel = new_hex,
                "accent-color" => t.accent = new_hex,
                "text-color" => t.text = new_hex,
                "button-color" => t.button = new_hex,
                "border-color" => t.border = new_hex,
                _ => {}
            }
            this.state.save_settings();
            this.pending_custom_theme = true;
        });
        color_rows.push(row(&label_s, None, ctrl, i + 1 == fields.len(), border, fg));
    }
    let colors_card = card(tr("Custom RGB colors"), div().flex().flex_col().children(color_rows).into_any_element(), panel, border, fg);

    let bg_name = app.state.settings.custom_theme.background_image.clone()
        .and_then(|p| std::path::PathBuf::from(p).file_name().map(|s| s.to_string_lossy().to_string()))
        .unwrap_or_else(|| "—".to_string());
    let pick_ctrl = div().flex().items_center().gap_2()
        .child(div().w(px(160.)).text_xs().text_color(fg.opacity(0.65)).child(bg_name))
        .child(
            Button::new("bg-pick").label(tr("Choose...")).ghost().text_xs().h(px(26.))
                .on_click(cx.listener(|this, _, _, _| {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                    {
                        this.state.settings.custom_theme.background_image = Some(path.display().to_string());
                        this.state.save_settings();
                    }
                })),
        )
        .child(
            Button::new("bg-clear").label(tr("Clear")).ghost().text_xs().h(px(26.))
                .on_click(cx.listener(|this, _, _, _| {
                    this.state.settings.custom_theme.background_image = None;
                    this.state.save_settings();
                })),
        )
        .into_any_element();
    let op = app.state.settings.custom_theme.background_opacity;
    let op_ctrl = div().flex().items_center().gap_2()
        .child(
            Button::new("op-dec").label("−").ghost().w(px(28.)).h(px(28.))
                .on_click(cx.listener(|this, _, _, _| {
                    this.state.settings.custom_theme.background_opacity = (this.state.settings.custom_theme.background_opacity - 0.05).max(0.0);
                    this.state.save_settings();
                })),
        )
        .child(div().w(px(48.)).text_xs().child(format!("{:.0}%", op * 100.0)))
        .child(
            Button::new("op-inc").label("+").ghost().w(px(28.)).h(px(28.))
                .on_click(cx.listener(|this, _, _, _| {
                    this.state.settings.custom_theme.background_opacity = (this.state.settings.custom_theme.background_opacity + 0.05).min(1.0);
                    this.state.save_settings();
                })),
        )
        .into_any_element();
    let bg_label = zh("背景图片", "Background image");
    let op_label = tr("Opacity");
    let background_card = card(bg_label.clone(), div().flex().flex_col()
        .child(row(bg_label, None, pick_ctrl, false, border, fg))
        .child(row(op_label, None, op_ctrl, true, border, fg))
        .into_any_element(), panel, border, fg);

    page_wrap(tr("Appearance"), vec![general, card(tr("Theme"), theme_grid, panel, border, fg), background_card, colors_card], fg)
}

fn color_control(
    id: &str,
    value: &str,
    cx: &Context<GitLoomApp>,
    on_change: impl Fn(&mut GitLoomApp, String) + 'static,
) -> gpui_kit::gpui::AnyElement {
    let f = std::rc::Rc::new(on_change);
    let minus_v = value.to_string();
    let plus_v = value.to_string();
    let fm = f.clone();
    let fp = f.clone();
    div().flex().items_center().gap_2()
        .child(div().w(px(20.)).h(px(20.)).rounded_sm().border_1().border_color(hex("#555555").unwrap_or_default())
            .bg(hex(value).unwrap_or(hex("#000000").unwrap_or_default())))
        .child(div().w(px(68.)).text_xs().child(value.to_string()))
        .child(
            div().flex().items_center().h(px(24.)).rounded_md().bg(Theme::global(cx).colors.border.opacity(0.4))
                .child(
                    Button::new(format!("{id}-minus")).label("−").ghost().w(px(26.)).h(px(24.))
                        .on_click(cx.listener(move |this, _, _, _| {
                            if let Some(v) = shift_hex(&minus_v, -16) { fm(this, v); }
                        })),
                )
                .child(
                    Button::new(format!("{id}-plus")).label("+").ghost().w(px(26.)).h(px(24.))
                        .on_click(cx.listener(move |this, _, _, _| {
                            if let Some(v) = shift_hex(&plus_v, 16) { fp(this, v); }
                        })),
                ),
        )
        .into_any_element()
}

fn shift_hex(h: &str, delta: i32) -> Option<String> {
    let s = h.trim_start_matches('#');
    if s.len() != 6 { return None; }
    let out: String = [0, 2, 4].iter().map(|&i| {
        let c = u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(128) as i32;
        format!("{:02X}", (c + delta).clamp(0, 255))
    }).collect();
    Some(format!("#{out}"))
}

fn render_languages(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let langs = [
        (Lang::Zh, "简体中文"), (Lang::ZhTw, "繁體中文"), (Lang::En, "English"),
        (Lang::Ja, "日本語"), (Lang::Ko, "한국어"), (Lang::Fr, "Français"),
        (Lang::De, "Deutsch"), (Lang::Ru, "Русский"), (Lang::Es, "Español"), (Lang::Pt, "Português"),
    ];
    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    for (i, (l, name)) in langs.iter().enumerate() {
        let cur = app.state.settings.lang == *l;
        let lv = *l;
        rows.push(
            div().flex().items_center().gap_3().h(px(40.)).px_4()
                .when(i + 1 < langs.len(), |d| d.border_b_1().border_color(border.opacity(0.45)))
                .child(div().flex_1().text_xs().child(name.to_string()))
                .child(div().w(px(24.)).flex().justify_end()
                    .when(cur, |d| d.child(icon(IconName::Check).text_color(accent))))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| {
                    this.state.settings.lang = lv;
                    this.state.save_settings();
                }))
                .into_any_element(),
        );
    }
    page_wrap(tr("Language"), vec![card(tr("Language"), div().flex().flex_col().children(rows).into_any_element(), panel, border, fg)], fg)
}

fn render_general(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let t = &app.state.settings;
    let val_btn = |label: String, key: &'static str, tag: &str| -> gpui_kit::gpui::AnyElement {
        let key_s = key.to_string();
        div().flex().items_center().gap_2()
            .child(div().w(px(210.)).text_xs().text_color(fg.opacity(0.7)).child(label))
            .child(
                Button::new(format!("git-edit-{tag}")).label(tr("Edit")).ghost().text_xs().h(px(26.))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.action(&format!("prompt:{key_s}"));
                    })),
            )
            .into_any_element()
    };
    let net_card = card(tr("Git"), div().flex().flex_col()
        .child(row(&tr("Git executable:"), None, val_btn(t.git_path.clone().unwrap_or_else(|| "git".into()), "git_path", "path"), false, border, fg))
        .child(row(&tr("Proxy:"), None, val_btn(t.proxy.clone().unwrap_or_else(|| "—".into()), "proxy", "proxy"), false, border, fg))
        .child(row(&tr("SSH key:"), None, val_btn(t.ssh_key.clone().unwrap_or_else(|| "—".into()), "ssh_key", "ssh"), true, border, fg))
        .into_any_element(), panel, border, fg);
    let pref_card = card(tr("Commit"), div().flex().flex_col()
        .child(row("Sign-off", None, switch("signoff", t.sign_off, cx, |this| { this.state.action("toggle:sign_off") }), false, border, fg))
        .child(row("Credential prompt", None, switch("cred", t.credential_prompt, cx, |this| { this.state.action("toggle:credential_prompt") }), true, border, fg))
        .into_any_element(), panel, border, fg);
    page_wrap(tr("Git"), vec![net_card, pref_card], fg)
}

fn render_keymap(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let items: Vec<_> = app.state.settings.keymap.iter().collect();
    let n = items.len();
    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    for (i, (k, v)) in items.iter().enumerate() {
        let conflict = gitloom_core::settings::conflicting_action(&app.state.settings.keymap, k, v);
        let kc = (*k).clone();
        let vc = (*v).clone();
        let indicator: gpui_kit::gpui::AnyElement = if conflict.is_some() {
            icon(IconName::CircleX).size(px(15.)).text_color(hex("#EF4444").unwrap_or(accent)).into_any_element()
        } else {
            icon(IconName::CircleCheck).size(px(15.)).text_color(hex("#22C55E").unwrap_or(accent)).into_any_element()
        };
        rows.push(
            div().flex().items_center().gap_3().h(px(40.)).px_4()
                .when(i + 1 < n, |d| d.border_b_1().border_color(border.opacity(0.45)))
                .child(div().w(px(LABEL_W)).flex_shrink_0().text_xs().child(tr(&kc)))
                .child(div().flex_1().text_xs().text_color(accent).child(vc))
                .child(indicator)
                .into_any_element(),
        );
    }
    let add_btn = Button::new("km-edit").label(tr("Edit shortcut")).ghost().text_xs().h(px(28.))
        .on_click(cx.listener(|this, _, _, _| { this.state.action("prompt:keymap_edit"); }))
        .into_any_element();
    page_wrap(tr("Keymap"), vec![card(tr("Keymap"), div().flex().flex_col()
        .child(div().px_4().pb_2().flex().justify_end().child(add_btn))
        .children(rows).into_any_element(), panel, border, fg)], fg)
}

fn render_advanced(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let t = &app.state.settings;
    let hooks_card = card(tr("Hooks"), div().flex().flex_col()
        .child(row(tr("Pre-commit hook"), t.pre_commit_hook.as_deref(),
            Button::new("hk-pre").label(tr("Edit")).ghost().text_xs().h(px(26.))
                .on_click(cx.listener(|this, _, _, _| { this.state.action("prompt:hook_pre"); })).into_any_element(),
            false, border, fg))
        .child(row(tr("Post-commit hook"), t.post_commit_hook.as_deref(),
            Button::new("hk-post").label(tr("Edit")).ghost().text_xs().h(px(26.))
                .on_click(cx.listener(|this, _, _, _| { this.state.action("prompt:hook_post"); })).into_any_element(),
            true, border, fg))
        .into_any_element(), panel, border, fg);
    let opts_card = card(tr("Preferences"), div().flex().flex_col()
        .child(row(&tr("Staging area"), None, switch("staging", t.staging_area, cx, |this| { this.state.action("toggle:staging_area") }), false, border, fg))
        .child(row(tr("Syntax highlighting"), None, switch("syntax", t.syntax_highlight, cx, |this| { this.state.action("toggle:syntax_highlight") }), true, border, fg))
        .into_any_element(), panel, border, fg);
    let mut action_rows = Vec::new();
    let actions: Vec<_> = t.custom_actions.iter().collect();
    let an = actions.len();
    for (i, (k, v)) in actions.into_iter().enumerate() {
        let cmd = v.to_string();
        let desc_c = cmd.clone();
        let cmd_s = cmd.clone();
        action_rows.push(row(k, Some(&desc_c),
            Button::new(format!("run-act-{k}")).label(tr("Run")).ghost().text_xs().h(px(26.))
                .on_click(cx.listener(move |this, _, _, _| {
                    this.state.action(&format!("run_script:{cmd_s}"));
                })).into_any_element(),
            i + 1 == an, border, fg));
    }
    let add_btn = Button::new("add-act").label(format!("+ {}", tr("Add"))).ghost().text_xs().h(px(28.))
        .on_click(cx.listener(|this, _, _, _| { this.state.action("prompt:custom_action"); }))
        .into_any_element();
    let actions_card = card(tr("Custom actions"), div().flex().flex_col()
        .child(div().px_4().pb_2().flex().justify_end().child(add_btn))
        .children(action_rows).into_any_element(), panel, border, fg);
    page_wrap(tr("Hooks & Actions"), vec![hooks_card, actions_card, opts_card], fg)
}

fn render_about(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let _ = app;
    let hero = div().flex().flex_col().w(px(CARD_W)).rounded_lg().bg(panel).border_1().border_color(border.opacity(0.7))
        .p_6().items_center().gap_2()
        .child(div().w(px(56.)).h(px(56.)).rounded_lg().bg(accent.opacity(0.18))
            .flex().items_center().justify_center().child(icon(IconName::GitBranch).size(px(28.))))
        .child(div().text_xl().child("GitLoom"))
        .child(div().text_xs().text_color(fg.opacity(0.55)).child(format!("Version {}  ·  Apache-2.0", env!("CARGO_PKG_VERSION"))))
        .into_any_element();
    let links = card(tr("Links"), div().flex().flex_col()
        .child(row(tr("Source code"), Some("github.com/yiqiui/gitloom"),
            Button::new("ab-repo").label(tr("Open")).ghost().text_xs().h(px(26.))
                .on_click(cx.listener(|_, _, _, _| {
                    open_url("https://github.com/yiqiui/gitloom");
                })).into_any_element(), false, border, fg))
        .child(row(&tr("Releases"), Some("github.com/yiqiui/gitloom/releases"),
            Button::new("ab-rel").label(tr("Open")).ghost().text_xs().h(px(26.))
                .on_click(cx.listener(|_, _, _, _| {
                    open_url("https://github.com/yiqiui/gitloom/releases");
                })).into_any_element(), true, border, fg))
        .into_any_element(), panel, border, fg);
    page_wrap(tr("About GitLoom"), vec![hero, links], fg)
}

#[cfg(target_os = "windows")]
fn open_url(url: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let u: Vec<u16> = OsStr::new(url).encode_wide().chain(Some(0)).collect();
    unsafe {
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(hwnd: isize, lpOperation: *const u16, lpFile: *const u16,
                lpParameters: *const u16, lpDirectory: *const u16, nShowCmd: i32) -> isize;
        }
        ShellExecuteW(0, wide.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
    }
}
#[cfg(not(target_os = "windows"))]
fn open_url(url: &str) {
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}
