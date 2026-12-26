//! GitLoom workspace view.
//!
//! Visual language: IntelliJ IDEA New UI for information density and Zed for
//! a quiet, low-chrome surface. This module owns layout and rendering only;
//! every Git operation still goes through `state.action` / `GitLoomState`.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use gitloom_core::diff::{side_by_side, FileDiff, Hunk, LineKind, SideLine};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{format_date_time, format_log_date, ChangeEntry, InProgress, MergeSegment};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::Icon;
use gpui_kit::gpui::{MouseButton,MouseDownEvent,
    div, hsla, img, px, relative, AnyElement, Context, FontWeight, HighlightStyle, Hsla, Image,
    ImageFormat, ImageSource, IntoElement, KeyDownEvent, ObjectFit, SharedString, StyledText,
    Window,
};
use gpui_kit::prelude::*;

use crate::state::Tab;
use crate::GitLoomApp;

// ---------------------------------------------------------------------------
// Design tokens
// ---------------------------------------------------------------------------

/// A small, semantic token set on top of the active theme colors. Keeping it
/// semantic keeps the views free of one-off hex values.
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub bg: Hsla,
    pub panel: Hsla,
    pub raised: Hsla,
    pub field: Hsla,
    pub border: Hsla,
    pub border_soft: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub hover: Hsla,
    pub selection: Hsla,
    pub add_bg: Hsla,
    pub del_bg: Hsla,
    pub add_fg: Hsla,
    pub del_fg: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub ok: Hsla,
    pub dark: bool,
}

pub(crate) fn palette(t: &Theme) -> Palette {
    let bg = t.colors.background;
    let panel = t.colors.group_box;
    let fg = t.colors.foreground;
    let accent = t.colors.primary;
    let dark = bg.l < 0.5;

    let add_fg = if dark { hsla(146., 0.48, 0.72, 1.) } else { hsla(146., 0.55, 0.33, 1.) };
    let del_fg = if dark { hsla(2., 0.78, 0.77, 1.) } else { hsla(2., 0.68, 0.42, 1.) };
    let warning = if dark { hsla(38., 0.88, 0.66, 1.) } else { hsla(32., 0.82, 0.40, 1.) };
    let ok = add_fg;
    let danger = if dark { hsla(2., 0.78, 0.70, 1.) } else { hsla(2., 0.68, 0.44, 1.) };

    Palette {
        bg,
        panel,
        raised: mix(panel, fg, if dark { 0.07 } else { 0.05 }),
        field: mix(panel, fg, if dark { 0.075 } else { 0.045 }),
        border: t.colors.border,
        border_soft: mix(bg, t.colors.border, 0.50),
        fg,
        muted: mix(bg, fg, 0.64),
        faint: mix(bg, fg, 0.42),
        accent,
        accent_soft: mix(panel, accent, if dark { 0.22 } else { 0.16 }),
        hover: mix(panel, fg, if dark { 0.08 } else { 0.06 }),
        selection: mix(panel, accent, if dark { 0.26 } else { 0.20 }),
        add_bg: mix(bg, add_fg, if dark { 0.15 } else { 0.14 }),
        del_bg: mix(bg, del_fg, if dark { 0.15 } else { 0.13 }),
        add_fg,
        del_fg,
        warning,
        danger,
        ok,
        dark,
    }
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    hsla(
        a.h + (b.h - a.h) * t,
        a.s + (b.s - a.s) * t,
        a.l + (b.l - a.l) * t,
        a.a + (b.a - a.a) * t,
    )
}

// ---------------------------------------------------------------------------
// Small builders
// ---------------------------------------------------------------------------

pub(crate) fn icon(name: IconName, size: f32) -> Icon {
    if let Some(glyph) = crate::icon_art::glyph_for(&name) {
        return glyph.icon(size);
    }
    Icon::new(name).size(px(size))
}

fn action_btn(
    id: impl Into<gpui_kit::gpui::ElementId>,
    label: impl Into<SharedString>,
    action: &'static str,
    cx: &Context<GitLoomApp>,
) -> Button {
    let label: SharedString = label.into();
    Button::new(id)
        .label(tr(&label))
        .ghost()
        .h(px(26.))
        .px_2()
        .text_xs()
        .on_click(cx.listener(move |this, _, _, _| this.state.action(action)))
}

fn action_icon(
    id: impl Into<gpui_kit::gpui::ElementId>,
    name: IconName,
    action: &'static str,
    cx: &Context<GitLoomApp>,
) -> Button {
    icon_button(id, name, cx, action, 26.)
}

fn icon_button(
    id: impl Into<gpui_kit::gpui::ElementId>,
    name: IconName,
    cx: &Context<GitLoomApp>,
    action: &'static str,
    size: f32,
) -> Button {
    Button::new(id)
        .icon(icon(name, if size <= 28. { 15. } else { 17. }))
        .ghost()
        .compact()
        .w(px(size))
        .h(px(size))
        .on_click(cx.listener(move |this, _, _, _| this.state.action(action)))
}

fn pill(label: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> AnyElement {
    div()
        .px(px(6.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded_md()
        .text_size(px(10.))
        .text_color(fg)
        .bg(bg)
        .child(label.into())
        .into_any_element()
}

fn empty_state(ic: IconName, title: impl Into<SharedString>, hint: impl Into<SharedString>, p: &Palette) -> AnyElement {
    let title: SharedString = title.into();
    let hint: SharedString = hint.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .py(px(48.))
        .px_4()
        .child(
            div()
                .w(px(44.))
                .h(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(p.field)
                .child(icon(ic, 21.).text_color(p.muted)),
        )
        .child(div().text_sm().text_color(p.fg).child(tr(&title)))
        .child(div().text_xs().text_color(p.muted).child(tr(&hint)))
        .into_any_element()
}

pub(crate) fn logo_image() -> Arc<Image> {
    static LOGO: OnceLock<Arc<Image>> = OnceLock::new();
    LOGO.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../assets/logo.svg").to_vec(),
        ))
    })
    .clone()
}

fn tab_title(tab: Tab) -> String {
    match tab {
        Tab::Commit => tr("Commit"),
        Tab::Log => tr("History"),
        Tab::Blame => tr("Blame"),
        Tab::Branches => tr("Branches"),
        Tab::Worktree => tr("Worktrees"),
        Tab::Stashes => tr("Stashes"),
        Tab::Tags => tr("Tags"),
        Tab::Remotes => tr("Remotes"),
        Tab::Submodules => tr("Submodules"),
        Tab::PullRequests => tr("Pull requests"),
        Tab::Console => tr("Console"),
        Tab::Settings => tr("Settings"),
    }
}

fn status_badge(status: char, p: &Palette) -> AnyElement {
    let (label, color) = match status.to_ascii_uppercase() {
        'A' => ("A", p.ok),
        'D' => ("D", p.del_fg),
        'R' | 'C' => ("R", p.accent),
        '!' | 'U' => ("!", p.warning),
        _ => ("M", p.warning),
    };
    div()
        .w(px(17.))
        .h(px(17.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .bg(color.opacity(0.16))
        .text_size(px(10.))
        .text_color(color)
        .child(label)
        .into_any_element()
}

fn change_status(c: &ChangeEntry) -> char {
    if c.conflicted {
        '!'
    } else if c.added || c.untracked {
        'A'
    } else if c.deleted {
        'D'
    } else if c.renamed {
        'R'
    } else {
        'M'
    }
}

// ---------------------------------------------------------------------------
// Shell: header, tool rail, status bar, overlays
// ---------------------------------------------------------------------------

pub(crate) fn render_shell(
    app: &GitLoomApp,
    _window: &mut Window,
    cx: &mut Context<GitLoomApp>,
) -> AnyElement {
    let p = palette(Theme::global(cx));
    let header = render_header(app, cx, &p);
    let body = if app.state.repo.is_some() {
        div()
            .flex()
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .child(render_rail(app, cx, &p))
            .child(render_workspace(app, cx, &p))
            .into_any_element()
    } else {
        render_welcome(app, cx, &p)
    };
    let bg_image = app
        .state
        .settings
        .custom_theme
        .background_image
        .clone()
        .filter(|s| !s.trim().is_empty());
    let mut root = div()
        .id("gitloom-root")
        .track_focus(&app.root_focus)
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .min_w_0()
        .min_h_0()
        .bg(p.bg)
        .text_color(p.fg)
        .text_size(px(12.))
        .font_family(Theme::global(cx).font_family.clone())
        ;
    if let Some(path) = bg_image {
        // A quiet image wash above the surfaces keeps text legible while the
        // optional background image setting still has a visible effect. It
        // must sit *under* the panels, never over the text.
        root = root.child(
            img(ImageSource::from(path))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover)
                .opacity((app.state.settings.custom_theme.background_opacity * 0.20).clamp(0.0, 0.20)),
        );
    }
    root = root
        .child(header)
        .child(body)
        .child(render_status(app, cx, &p))
        .when(app.state.conflict_resolver_open, |d| d.child(crate::review_ui::render_resolver(app, cx, &p)))
        .when(app.state.prompt.is_some() || app.state.confirm.is_some(), |d| {
            d.child(render_dialog(app, cx, &p))
        })
        .when(!app.state.rebase_plan.is_empty(), |d| d.child(render_rebase_dialog(app, cx, &p)))
        .when(app.state.context_menu.is_some(), |d| d.child(crate::review_ui::render_history_menu(app, cx, &p)))
        .when(app.state.menu.is_some(), |d| d.child(render_menu(app, cx, &p)));
    root.on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
        let ks = &event.keystroke;
        let mut parts: Vec<String> = Vec::new();
        if ks.modifiers.control || ks.modifiers.platform {
            parts.push("Ctrl".to_string());
        }
        if ks.modifiers.shift {
            parts.push("Shift".to_string());
        }
        if ks.modifiers.alt {
            parts.push("Alt".to_string());
        }
        parts.push(ks.key.to_uppercase());
        let pressed = gitloom_core::settings::normalize_binding(&parts.join("+"));
        if review_ui_key(this, event, _window, cx) { return; }
        let action = this
            .state
            .settings
            .keymap
            .iter()
            .find(|(_, binding)| {
                gitloom_core::settings::normalize_binding(binding) == pressed
            })
            .map(|(action, _)| action.clone());
        if let Some(action) = action {
            if action.starts_with("history_") {
                // Commit actions are contextual: the user records only the
                // command (e.g. history_reword) in Settings, and dispatch binds
                // it to the currently selected commit here.
                let selected = this
                    .state
                    .selected_commit
                    .as_ref()
                    .filter(|c| this.state.commits.iter().any(|x| x.hash == c.hash))
                    .map(|c| c.hash.clone());
                match selected {
                    Some(hash) => this.run_commit_command(&format!("{action}:{hash}"), cx),
                    None => {
                        this.state.error = Some(tr("Select a commit first"));
                        cx.notify();
                    }
                }
            } else {
                this.menu_action(&action, cx);
            }
        }
    }))
    .into_any_element()
}

fn review_ui_key(app: &mut GitLoomApp, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<GitLoomApp>) -> bool {
    let key = event.keystroke.key.to_ascii_lowercase();
    if key == "escape" {
        if !app.state.rebase_plan.is_empty() {
            app.state.action("rebase_cancel");
        }
        app.state.confirm = None;
        if app.state.rebase_plan.is_empty() && !app.state.conflict_resolver_open {
            app.state.prompt = None;
            app.state.menu = None;
        }
        app.state.close_context_menu();
        cx.notify();
        return true;
    }
    if key == "enter" && app.state.confirm.is_some() {
        app.state.confirm_yes();
        cx.notify();
        return true;
    }
    if app.state.editing_line.is_some() {
        return key == "enter" || key == "escape";
    }
    if app.state.menu.is_some() || app.state.confirm.is_some() || !app.state.rebase_plan.is_empty() { return true; }
    if app.state.conflict_resolver_open {
        if let Some(file) = app.state.conflict_file.as_ref() {
            if let Some(i) = file.selected_line {
                if key == "enter" {
                    app.state.conflict_save_custom(app.inline_input_value.clone());
                    cx.notify();
                    return true;
                }
                if key == "down" || key == "up" {
                    let mut next = i;
                    for _ in 0..file.segments.len() {
                        next = if key == "down" { (next + 1) % file.segments.len() } else { (next + file.segments.len() - 1) % file.segments.len() };
                        if matches!(file.segments[next], MergeSegment::Conflict { .. }) {
                            app.state.conflict_choose_line(next);
                            cx.notify();
                            return true;
                        }
                    }
                }
            }
        }
        return key == "tab";
    }
    if app.state.prompt.is_some() { return true; }
    // Context-menu shortcuts are recorded in Settings and dispatched by the
    // shared key handler on the currently selected commit.
    let _ = (event, window);
    false
}

fn render_header(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let repo_name = app.state.repo.as_ref().map(|r| r.name()).unwrap_or_default();
    let branch = app.state.status.branch.clone();
    let menu = |id: &'static str, label: &'static str, key: &'static str| {
        Button::new(id)
            .label(tr(label))
            .ghost()
            .h(px(26.))
            .px_2()
            .text_size(px(12.))
            .text_color(p.muted)
            .on_click(cx.listener(move |this, _, _, cx| this.menu_action(key.as_ref(), cx)))
    };

    let mut right: Vec<AnyElement> = Vec::new();
    if let Some(name) = branch {
        right.push(
            div()
                .flex()
                .items_center()
                .gap_1()
                .h(px(24.))
                .px_2()
                .rounded_md()
                .text_size(px(11.))
                .text_color(p.fg)
                .child(icon(IconName::GitBranch, 13.).text_color(p.muted))
                .child(name)
                .when(app.state.status.ahead > 0, |d| {
                    d.child(div().text_color(p.add_fg).child(format!("↑{}", app.state.status.ahead)))
                })
                .when(app.state.status.behind > 0, |d| {
                    d.child(div().text_color(p.warning).child(format!("↓{}", app.state.status.behind)))
                })
                .into_any_element(),
        );
    }
    right.push(action_icon("hdr-refresh", IconName::RefreshCw, "refresh", cx).into_any_element());
    right.push(action_icon("hdr-settings", IconName::Settings, "tab:settings", cx).into_any_element());

    div()
        .flex()
        .items_center()
        .gap_1()
        .h(px(34.))
        .px(px(10.))
        .flex_shrink_0()
        .bg(p.panel)
        .border_b_1()
        .border_color(p.border_soft)
        .child(div().w(px(1.)).h(px(15.)).mx_1().bg(p.border_soft))
        .child(menu("menu-git", "Git", "menu:git"))
        .child(menu("menu-view", "View", "menu:view"))
        .child(menu("menu-help", "Help", "menu:help"))
        .child(div().flex_1())
        .when(app.state.repo.is_some(), |d| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(11.))
                    .text_color(p.muted)
                    .child(icon(IconName::FolderOpen, 13.))
                    .child(repo_name),
            )
        })
        .children(right)
        .into_any_element()
}

fn render_rail(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    use crate::icon_art::Glyph;
    let top: [(Tab, Glyph); 10] = [
        (Tab::Commit, Glyph::Commit),
        (Tab::Log, Glyph::History),
        (Tab::Branches, Glyph::Branches),
        (Tab::Worktree, Glyph::Worktree),
        (Tab::Stashes, Glyph::Stashes),
        (Tab::Tags, Glyph::Tags),
        (Tab::Remotes, Glyph::Remotes),
        (Tab::Submodules, Glyph::Submodules),
        (Tab::PullRequests, Glyph::PullRequests),
        (Tab::Console, Glyph::Console),
    ];
    let mut items: Vec<AnyElement> = Vec::new();
    for (tab, ic) in top {
        let active = app.state.active_tab == tab && app.state.active_tab != Tab::Settings;
        items.push(rail_button(tab, ic, active, cx, p));
    }
    let settings_active = app.state.active_tab == Tab::Settings;
    div()
        .flex()
        .flex_col()
        .items_center()
        .w(px(52.))
        .h_full()
        .flex_shrink_0()
        .py_2()
        .gap_1()
        .bg(p.panel)
        .border_r_1()
        .border_color(p.border_soft)
        .children(items)
        .child(div().flex_1())
        .child(rail_button(Tab::Settings, Glyph::Settings, settings_active, cx, p))
        .into_any_element()
}

fn rail_button(
    tab: Tab,
    ic: crate::icon_art::Glyph,
    active: bool,
    cx: &Context<GitLoomApp>,
    p: &Palette,
) -> AnyElement {
    Button::new(format!("rail-{}", tab as u8))
        .child(ic.coloured(23., if active { p.accent } else { p.muted }))
        .ghost()
        .compact()
        .w(px(46.))
        .h(px(40.))
        .rounded_md()
        .accessibility_label(tab_title(tab))
        .when(active, |b| {
            b.bg(p.accent_soft)
                .border_1()
                .border_color(p.accent.opacity(0.35))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            if tab == Tab::Commit {
                this.menu_action("open_commit", cx);
            } else if tab == Tab::Settings {
                this.menu_action("tab:settings", cx);
            } else {
                this.state.set_tab(tab);
            }
        }))
        .into_any_element()
}

fn render_status(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let s = &app.state;
    let in_progress = s.status.in_progress;
    let mut bar = div()
        .flex()
        .items_center()
        .gap_3()
        .h(px(24.))
        .px_3()
        .flex_shrink_0()
        .bg(p.panel)
        .border_t_1()
        .border_color(p.border_soft)
        .text_size(px(11.))
        .text_color(p.muted)
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_color(p.fg)
                .child(icon(IconName::GitBranch, 12.).text_color(p.muted))
                .child(if s.repo.is_some() { s.status_text() } else { tr("No repository") }),
        )
        .when(s.loading, |d| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_color(p.accent)
                    .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(p.accent))
                    .child(tr("Refreshing...")),
            )
        })
        .child(div().flex_1());
    if s.loading {
        bar = bar.child(div().text_color(p.accent).child(tr("working…")));
    }
    if let Some(err) = &s.error {
        bar = bar.child(
            div()
                .max_w(px(520.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_color(p.danger)
                .child(err.clone()),
        );
    } else if let Some(notice) = &s.notice {
        bar = bar.child(div().text_color(p.ok).child(notice.clone()));
    }
    if let Some(kind) = in_progress {
        let label = match kind {
            InProgress::Merge => tr("Merge in progress"),
            InProgress::Rebase => tr("Rebase in progress"),
            InProgress::CherryPick => tr("Cherry-pick in progress"),
            InProgress::Revert => tr("Revert in progress"),
        };
        bar = bar
            .child(div().text_color(p.warning).child(label))
            .child(action_btn("stat-continue", "Continue", "continue", cx));
        if kind.can_skip() {
            bar = bar.child(action_btn("stat-skip", "Skip", "skip", cx));
        }
        bar = bar.child(action_btn("stat-abort", "Abort", "abort", cx));
    }
    bar.child(div().text_color(p.faint).child("Ctrl+Shift+A").into_any_element()).into_any_element()
}

fn render_menu(app: &GitLoomApp, cx: &mut Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let kind = app.state.menu.clone().unwrap_or_default();
    let items: Vec<(String, &'static str)> = match kind.as_str() {
        "git" => vec![
            ("Open Commit".into(), "open_commit"),
            ("Pull".into(), "pull"),
            ("Push".into(), "push"),
            ("Fetch".into(), "fetch"),
            ("Update Project".into(), "update"),
            ("Sync".into(), "sync"),
            (tr("New Branch"), "prompt:new_branch"),
            (tr("New Tag"), "prompt:new_tag"),
            (tr("Stash"), "prompt:stash"),
            ("Refresh".into(), "refresh"),
            (tr("Settings"), "tab:settings"),
        ],
        "view" => vec![
            ("Light theme".into(), "theme:light"),
            ("Dark theme".into(), "theme:dark"),
            ("Increase font".into(), "font:+"),
            ("Decrease font".into(), "font:-"),
            ("Focus commit message".into(), "open_commit"),
            ("Find Action".into(), "prompt:find_action"),
            ("Toggle side-by-side diff".into(), "toggle:side_by_side"),
            ("Toggle syntax highlighting".into(), "toggle:syntax_highlight"),
            ("Inline blame in diffs".into(), "toggle:inline_blame"),
        ],
        _ => vec![
            (format!("GitLoom {}", env!("CARGO_PKG_VERSION")), "none"),
            ("Apache-2.0".into(), "none"),
            ("github.com/yiqiui/gitloom".into(), "none"),
        ],
    };
    let mut rows: Vec<AnyElement> = Vec::new();
    for (label, action) in items {
        let action = action.to_string();
        let disabled = action == "none";
        rows.push(
            Button::new(format!("menu-item-{}-{label}", kind))
                .label(tr(&label))
                .ghost()
                .justify_start()
                .w_full()
                .h(px(28.))
                .px_2()
                .text_xs()
                .when(disabled, |b| b.text_color(p.faint))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.menu = None;
                    if !disabled {
                        this.menu_action(&action, cx);
                    }
                }))
                .into_any_element(),
        );
    }
    div()
        .absolute()
        .top(px(32.))
        .left(if kind == "git" { px(82.) } else if kind == "view" { px(123.) } else { px(165.) })
        .w(px(255.))
        .rounded_lg()
        .border_1()
        .border_color(p.border)
        .bg(p.raised)
        .p(px(4.))
        .flex()
        .flex_col()
        .gap(px(1.))
        .shadow_lg()
        .children(rows)
        .into_any_element()
}

fn render_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let overlay = div().absolute().inset_0().flex().items_center().justify_center().bg(Hsla { a: 0.56, ..p.bg });
    if let Some((title, _, _)) = &app.state.prompt {
        overlay
            .child(
                div()
                    .w(px(460.))
                    .rounded_lg()
                    .border_1()
                    .border_color(p.border)
                    .bg(p.raised)
                    .shadow_lg()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title.clone()))
                            .child(
                                Button::new("prompt-x")
                                    .icon(icon(IconName::X, 14.))
                                    .ghost()
                                    .compact()
                                    .w(px(26.))
                                    .h(px(26.))
                                    .on_click(cx.listener(|this, _, _, _| this.state.prompt = None)),
                            ),
                    )
                    .child(
                        gpui_kit::component::input::Input::new(&app.prompt_input)
                            .bordered(true)
                            .into_any_element(),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("prompt-cancel")
                                    .label(tr("Cancel"))
                                    .ghost()
                                    .h(px(28.))
                                    .px_3()
                                    .text_xs()
                                    .on_click(cx.listener(|this, _, _, _| this.state.prompt = None)),
                            )
                            .child(
                                Button::new("prompt-ok")
                                    .label(tr("OK"))
                                    .primary()
                                    .h(px(28.))
                                    .px_4()
                                    .text_xs()
                                    .on_click(cx.listener(|this, _, _, _| this.state.submit_prompt())),
                            ),
                    ),
            )
            .into_any_element()
    } else if let Some((title, body, _)) = &app.state.confirm {
        overlay
            .child(
                div()
                    .w(px(460.))
                    .rounded_lg()
                    .border_1()
                    .border_color(p.border)
                    .bg(p.raised)
                    .shadow_lg()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title.clone()))
                            .child(
                                Button::new("confirm-x")
                                    .icon(icon(IconName::X, 14.))
                                    .ghost()
                                    .compact()
                                    .w(px(26.))
                                    .h(px(26.))
                                    .on_click(cx.listener(|this, _, _, _| this.state.confirm = None)),
                            ),
                    )
                    .child(div().text_sm().text_color(p.muted).child(body.clone()))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("confirm-cancel")
                                    .label(tr("Cancel"))
                                    .ghost()
                                    .h(px(28.))
                                    .px_3()
                                    .text_xs()
                                    .on_click(cx.listener(|this, _, _, _| this.state.confirm = None)),
                            )
                            .child(
                                Button::new("confirm-ok")
                                    .label(tr("Confirm"))
                                    .danger()
                                    .h(px(28.))
                                    .px_4()
                                    .text_xs()
                                    .on_click(cx.listener(|this, _, _, _| this.state.confirm_yes())),
                            ),
                    ),
            )
            .into_any_element()
    } else {
        overlay.into_any_element()
    }
}

// ---------------------------------------------------------------------------
// Welcome / empty workspace
// ---------------------------------------------------------------------------

fn render_welcome(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut recent: Vec<AnyElement> = Vec::new();
    for path in app.state.settings.open_repos.iter().take(6) {
        let path = path.clone();
        let path_for_click = path.clone();
        recent.push(
            Button::new(format!("recent-{path}"))
                .ghost()
                .w_full()
                .h(px(38.))
                .justify_start()
                .px_2()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.open_repo(std::path::PathBuf::from(&path_for_click))
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(icon(IconName::FolderOpen, 15.).text_color(p.muted))
                        .child(div().text_size(px(12.)).text_color(p.fg).overflow_hidden().whitespace_nowrap().child(path)),
                )
                .into_any_element(),
        );
    }
    let recent_panel: AnyElement = if recent.is_empty() {
        div()
            .text_size(px(12.))
            .text_color(p.muted)
            .child(tr("No recent repositories. Open a folder to get started."))
            .into_any_element()
    } else {
        div().flex().flex_col().gap_1().children(recent).into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .id("welcome-scroll")
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .w(px(540.))
                .max_w_full()
                .p_6()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(img(logo_image()).w(px(46.)).h(px(46.)).flex_none())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child("GitLoom"))
                                .child(div().text_size(px(12.)).text_color(p.muted).child(tr("A fast, keyboard-first Git client"))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .rounded_lg()
                        .bg(p.panel)
                        .border_1()
                        .border_color(p.border_soft)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_size(px(12.)).text_color(p.muted).child(tr("Start")))
                                .child(
                                    Button::new("welcome-refresh")
                                        .icon(icon(IconName::RefreshCw, 14.))
                                        .ghost()
                                        .compact()
                                        .w(px(26.))
                                        .h(px(26.))
                                        .on_click(cx.listener(|this, _, _, _| this.state.action("refresh"))),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    Button::new("welcome-open")
                                        .label(tr("Open repository…"))
                                        .primary()
                                        .h(px(32.))
                                        .px_4()
                                        .text_xs()
                                        .on_click(cx.listener(|this, _, _, _| this.state.action("prompt:open_repo"))),
                                )
                                .child(
                                    Button::new("welcome-clone")
                                        .label(tr("Clone repository…"))
                                        .ghost()
                                        .h(px(32.))
                                        .px_3()
                                        .text_xs()
                                        .on_click(cx.listener(|this, _, _, _| this.state.action("prompt:clone_url"))),
                                ),
                        )
                        .child(div().border_t_1().border_color(p.border_soft).pt_3().child(recent_panel)),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.faint)
                        .child(tr("Tip: Ctrl+Shift+A opens Find Action from anywhere.")),
                ),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Workspace: page header + pages
// ---------------------------------------------------------------------------

fn render_workspace(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let tab = app.state.active_tab;
    let mut tools: Vec<AnyElement> = Vec::new();
    match tab {
        Tab::Commit => {
            tools.push(action_btn("tab-pull", "Pull", "pull", cx).into_any_element());
            tools.push(action_btn("tab-push", "Push", "push", cx).into_any_element());
            tools.push(action_btn("tab-fetch", "Fetch", "fetch", cx).into_any_element());
        }
        Tab::Log => {
            let scope_label: SharedString = if app.state.log_all_branches {
                tr("All branches").into()
            } else {
                "HEAD".into()
            };
            tools.push(
                Button::new("tab-log-all-branches")
                    .label(scope_label)
                    .ghost()
                    .h(px(26.))
                    .px_2()
                    .text_xs()
                    .when(app.state.log_all_branches, |b| {
                        b.bg(p.accent_soft)
                            .border_1()
                            .border_color(p.accent.opacity(0.35))
                    })
                    .on_click(cx.listener(|this, _, _, _| this.state.action("log_all_toggle")))
                    .into_any_element(),
            );
            tools.push(action_btn("tab-log-fetch", "Fetch", "fetch", cx).into_any_element());
            tools.push(action_btn("tab-log-sync", "Sync", "sync", cx).into_any_element());
            tools.push(action_btn("tab-log-search", "Search", "prompt:log_filter", cx).into_any_element());
        }
        Tab::Blame => {
            tools.push(action_btn("tab-blame-log", tr("History"), "tab:log", cx).into_any_element());
        }
        Tab::Branches => {
            tools.push(action_btn("tab-new-branch", "New Branch", "prompt:new_branch", cx).into_any_element());
        }
        Tab::Tags => {
            tools.push(action_btn("tab-new-tag", "New Tag", "prompt:new_tag", cx).into_any_element());
        }
        Tab::Stashes => {
            tools.push(action_btn("tab-stash", "Stash", "prompt:stash", cx).into_any_element());
        }
        Tab::Worktree => {
            tools.push(action_btn("tab-new-wt", "New Worktree", "prompt:worktree_add", cx).into_any_element());
        }
        Tab::Remotes => {
            tools.push(action_btn("tab-new-remote", "Add Remote", "prompt:remote_add", cx).into_any_element());
        }
        _ => {}
    }
    let subtitle = match tab {
        Tab::Commit => trf("{} changed files", &[("{}", &app.state.changes.len().to_string())]),
        Tab::Log => trf("{} commits", &[("{}", &app.state.commits.len().to_string())]),
        Tab::Blame => trf("{} lines", &[("{}", &app.state.blame.len().to_string())]),
        Tab::Branches => trf("{} branches", &[("{}", &app.state.branches.len().to_string())]),
        Tab::Stashes | Tab::Tags | Tab::Remotes | Tab::Worktree | Tab::Submodules => String::new(),
        _ => String::new(),
    };
    let header = div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(40.))
        .px_4()
        .flex_shrink_0()
        .border_b_1()
        .border_color(p.border_soft)
        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(tab_title(tab)))
        .when(!subtitle.is_empty(), |d| {
            d.child(div().text_size(px(11.)).text_color(p.muted).child(subtitle))
        })
        .child(div().flex_1())
        .children(tools);
    let content = match tab {
        Tab::Commit => render_commit_page(app, cx, p),
        Tab::Log => render_log_page(app, cx, p),
        Tab::Blame => render_blame_page(app, cx, p),
        Tab::Branches => render_sidebar_group_page(app, cx, "branches", p),
        Tab::Stashes => render_sidebar_group_page(app, cx, "stashes", p),
        Tab::Tags => render_sidebar_group_page(app, cx, "tags", p),
        Tab::Worktree => render_list_page(app, cx, "worktrees", p),
        Tab::Remotes => render_list_page(app, cx, "remotes", p),
        Tab::Submodules => render_list_page(app, cx, "submodules", p),
        Tab::PullRequests => render_prs_page(app, cx, p),
        Tab::Console => render_console_page(app, cx, p),
        Tab::Settings => crate::settings_ui::render_settings(app, cx, p),
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .w_full()
        .min_w_0()
        .min_h_0()
        .bg(p.bg)
        .child(header)
        .when(!app.state.conflicts.is_empty(), |d| d.child(render_conflict_strip(app, cx, p)))
        .child(content)
        .into_any_element()
}

fn render_conflict_strip(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let path = app.state.conflicts.first().cloned().unwrap_or_default();
    div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_4()
        .flex_shrink_0()
        .bg(p.danger.opacity(0.12))
        .border_b_1()
        .border_color(p.danger.opacity(0.3))
        .text_size(px(11.))
        .child(icon(IconName::CircleX, 13.).text_color(p.danger))
        .child(div().text_color(p.danger).child(trf("Conflict in {path}", &[("path", &path)])))
        .child(div().flex_1())
        .child(action_btn("res-ours", "Accept Yours", "resolve:ours", cx))
        .child(action_btn("res-theirs", "Accept Theirs", "resolve:theirs", cx))
        .child(action_btn("res-both", "Accept Both", "resolve:both", cx))
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Commit / changes page
// ---------------------------------------------------------------------------

fn render_commit_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let staged: Vec<&ChangeEntry> = app.state.changes.iter().filter(|c| c.staged).collect();
    let unstaged: Vec<&ChangeEntry> = app.state.changes.iter().filter(|c| !c.staged).collect();

    let mut rows: Vec<AnyElement> = Vec::new();
    if app.state.settings.staging_area {
        if !staged.is_empty() {
            rows.push(group_header("Staged Changes", staged.len(), "unstage_all", cx, p));
            for c in &staged {
                rows.push(change_row(c, app, cx, p));
            }
        }
        if !unstaged.is_empty() {
            rows.push(group_header("Unstaged Changes", unstaged.len(), "stage_all", cx, p));
            for c in &unstaged {
                rows.push(change_row(c, app, cx, p));
            }
        }
    } else if !app.state.changes.is_empty() {
        rows.push(group_header("Changes", app.state.changes.len(), "stage_all", cx, p));
        for c in &app.state.changes {
            rows.push(change_row(c, app, cx, p));
        }
    }
    if rows.is_empty() {
        rows.push(empty_state(
            IconName::Check,
            tr("No local changes"),
            tr("Your working tree is clean."),
            p,
        ));
    }
    let mut list_bg: Vec<AnyElement> = Vec::new();
    let names = app.state.settings.changelists.clone();
    if names.len() > 1 || names.first().is_some_and(|n| n != "Default") {
        list_bg.push(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .h(px(28.))
                .border_b_1()
                .border_color(p.border_soft)
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr("Changelist"))
                .child(div().flex_1())
                .child(action_btn("cl-move", "Move", "prompt:changelist_move", cx))
                .child(action_btn("cl-new", "New", "prompt:new_changelist", cx))
                .into_any_element(),
        );
        for name in &names {
            if name == "Default" {
                continue;
            }
            let count = app.state.changelists.values().filter(|v| *v == name).count();
            let key = format!("changelist_commit:{name}");
            list_bg.push(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(26.))
                    .px_4()
                    .text_size(px(11.))
                    .text_color(p.muted)
                    .child(icon(IconName::List, 12.))
                    .child(div().flex_1().child(format!("{name} ({count})")))
                    .child(
                        Button::new(format!("cl-commit-{name}"))
                            .label(tr("Commit"))
                            .ghost()
                            .h(px(24.))
                            .text_xs()
                            .on_click(cx.listener(move |this, _, _, _| this.state.action(&key))),
                    )
                    .into_any_element(),
            );
        }
    }

    let message_pane = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_2()
        .p_3()
        .border_t_1()
        .border_color(p.border_soft)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(10.)).text_color(p.muted).child(tr("COMMIT MESSAGE")))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("msg-amend")
                                .label(tr("Amend commit"))
                                .ghost()
                                .h(px(22.))
                                .px_1()
                                .text_xs()
                                .text_color(if app.state.amend { p.accent } else { p.muted })
                                .on_click(cx.listener(|this, _, _, _| this.state.action("toggle:amend"))),
                        )
                        .child(
                            Button::new("msg-signoff")
                                .label(tr("Sign off"))
                                .ghost()
                                .h(px(22.))
                                .px_1()
                                .text_xs()
                                .text_color(if app.state.settings.sign_off { p.accent } else { p.muted })
                                .on_click(cx.listener(|this, _, _, _| this.state.action("toggle:sign_off"))),
                        ),
                ),
        )
        .child(Textarea::new(&app.commit_input).bordered(true).h(px(88.)))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("btn-commit")
                        .label(tr("Commit"))
                        .primary()
                        .h(px(30.))
                        .px_4()
                        .text_xs()
                        .on_click(cx.listener(|this, _, _, _| this.state.action("commit"))),
                )
                .child(action_btn("btn-commit-push", "Commit and Push", "commit_push", cx))
                .child(div().flex_1())
                .child(div().text_size(px(10.)).text_color(p.faint).child(if app.state.loading { tr("working…") } else { "Ctrl+Enter".to_string() })),
        );

    let list_header = div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_3()
        .border_b_1()
        .border_color(p.border_soft)
        .child(div().text_size(px(10.)).text_color(p.muted).child(tr("CHANGES")))
        .child(pill(app.state.changes.len().to_string(), p.muted, p.field))
        .child(div().flex_1())
        .when(app.state.settings.side_by_side, |d| {
            d.child(
                Button::new("btn-sbs")
                    .label(tr("Side by side"))
                    .ghost()
                    .h(px(23.))
                    .px_1()
                    .text_xs()
                    .text_color(p.muted)
                    .on_click(cx.listener(|this, _, _, _| this.state.action("toggle:side_by_side"))),
            )
        });

    let left = div()
        .flex()
        .flex_col()
        .w(px(380.))
        .h_full()
        .flex_shrink_0()
        .bg(p.panel)
        .border_r_1()
        .border_color(p.border_soft)
        .child(list_header)
        .children(list_bg)
        .child(
            div()
                .id("commit-list-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_1()
                .child(div().flex().flex_col().children(rows)),
        )
        .child(message_pane)
        .into_any_element();

    let selected_title = app
        .state
        .selected_change
        .as_ref()
        .map(|c| c.display_path())
        .unwrap_or_else(|| tr("Diff"));
    let right_header = div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_3()
        .border_b_1()
        .border_color(p.border_soft)
        .child(icon(IconName::FileDiff, 14.).text_color(p.muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(11.))
                .text_color(p.fg)
                .overflow_hidden()
                .whitespace_nowrap()
                .child(selected_title),
        )
        .child(
            Button::new("diff-prev")
                .icon(icon(IconName::ChevronDown, 13.))
                .ghost()
                .compact()
                .w(px(24.))
                .h(px(24.))
                .on_click(cx.listener(|this, _, _, _| this.state.cycle_selection(-1))),
        )
        .child(
            Button::new("diff-next")
                .icon(icon(IconName::ChevronDown, 13.))
                .ghost()
                .compact()
                .w(px(24.))
                .h(px(24.))
                .on_click(cx.listener(|this, _, _, _| this.state.cycle_selection(1))),
        )
        .when_some(app.state.selected_change.clone(), |d, c| {
            d.child(dynamic_btn(
                "diff-follow",
                tr("Follow history"),
                format!("follow_history:{}", c.path),
                cx,
            ))
            .child(dynamic_btn(
                "diff-blame",
                tr("Blame"),
                format!("blame:{}", c.path),
                cx,
            ))
        })
        .child(action_btn("diff-stage", "Stage", "stage", cx))
        .child(action_btn("diff-unstage", "Unstage", "unstage", cx));

    div()
        .flex()
        .flex_1()
        .w_full()
        .min_w_0()
        .min_h_0()
        .child(left)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .w_full()
                .min_w_0()
                .min_h_0()
                .child(right_header)
                .child(render_diff(app, cx, p)),
        )
        .into_any_element()
}

fn group_header(title: &str, count: usize, action: &'static str, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let title = tr(title);
    div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.))
        .px_2()
        .mt_1()
        .text_size(px(10.))
        .text_color(p.muted)
        .child(icon(IconName::ChevronDown, 11.).text_color(p.faint))
        .child(format!("{title} ({count})"))
        .child(div().flex_1())
        .child(action_btn(format!("grp-{action}"), tr(if action == "stage_all" { "Stage All" } else { "Unstage All" }), action, cx))
        .into_any_element()
}

fn change_row(c: &ChangeEntry, app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let selected = app
        .state
        .selected_change
        .as_ref()
        .is_some_and(|s| s.key() == c.key());
    let cc = c.clone();
    let badge = status_badge(change_status(c), p);
    let file_icon = crate::icon_art::file_glyph(&c.path, 16.);
    let name = c.file_name().to_string();
    let dir = c.parent_dir().to_string();
    Button::new(format!("change-{}-{}-{}-{}", c.path, c.staged, c.untracked, c.conflicted))
        .label("")
        .ghost()
        .w_full()
        .h(px(34.))
        .px_1()
        .rounded_md()
        .justify_start()
        .when(selected, |b| b.bg(p.selection))
        .on_click(cx.listener(move |this, _, _, _| this.state.select_change(cc.clone())))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .w_full()
                .min_w_0()
                .px_1()
                .child(file_icon)
                .child(badge)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .gap(px(1.))
                        .child(div().text_size(px(12.)).text_color(p.fg).overflow_hidden().whitespace_nowrap().child(name))
                        .when(!dir.is_empty(), |d| {
                            d.child(div().text_size(px(10.)).text_color(p.muted).overflow_hidden().whitespace_nowrap().child(dir))
                        }),
                ),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// History page
// ---------------------------------------------------------------------------

fn graph_lane_color(lane: usize) -> gpui_kit::gpui::Rgba {
    let hex = gitloom_core::graph::LANE_COLORS[lane % gitloom_core::graph::LANE_COLORS.len()]
        .trim_start_matches('#');
    gpui_kit::gpui::rgb(u32::from_str_radix(hex, 16).unwrap_or(0x888888))
}

/// One row of the IDEA-style commit lane diagram. Vertical rails are shown for
/// every live lane; parent lanes split out horizontally from the commit dot.
fn render_commit_graph(
    row: &gitloom_core::graph::GraphRow,
    lanes: usize,
    p: &Palette,
) -> AnyElement {
    const LANE_W: f32 = 14.;
    const DOT_X: f32 = 7.;
    // The row is 52px tall, but the two text lines only need 36px. Keep the
    // graph in that 36px layout box and let its rails overflow into the row's
    // 8px top/bottom padding, so the date line is not pushed out of the button.
    const CONTENT_H: f32 = 36.;
    const MID: f32 = CONTENT_H / 2.;
    const PAD_Y: f32 = 8.;
    let lanes = lanes.max(1);
    let own = row.pos.min(lanes - 1);
    let x = |lane: usize| DOT_X + lane as f32 * LANE_W;
    let width = DOT_X * 2. + LANE_W * (lanes - 1) as f32;
    let mut parts: Vec<AnyElement> = Vec::new();
    for lane in 0..lanes {
        let color = graph_lane_color(lane);
        let xl = x(lane) - 1.;
        if row.lanes_in.get(lane).is_some_and(Option::is_some) {
            parts.push(
                div()
                    .absolute()
                    .left(px(xl))
                    .top(px(-PAD_Y))
                    .w(px(2.))
                    .h(px(MID + 1. + PAD_Y))
                    .bg(color)
                    .into_any_element(),
            );
        }
        if row.lanes_out.get(lane).is_some_and(Option::is_some) {
            parts.push(
                div()
                    .absolute()
                    .left(px(xl))
                    .top(px(MID))
                    .w(px(2.))
                    .h(px(CONTENT_H - MID + PAD_Y))
                    .bg(color)
                    .into_any_element(),
            );
        }
    }
    for &parent_lane in &row.parent_lanes {
        if parent_lane >= lanes || parent_lane == own {
            continue;
        }
        let color = graph_lane_color(parent_lane);
        let (left, right) = (x(own).min(x(parent_lane)), x(own).max(x(parent_lane)));
        parts.push(
            div()
                .absolute()
                .left(px(left - 1.))
                .top(px(MID - 1.))
                .w(px(right - left + 2.))
                .h(px(2.))
                .bg(color)
                .into_any_element(),
        );
    }
    parts.push(
        div()
            .absolute()
            .left(px(x(own) - 5.))
            .top(px(MID - 5.))
            .w(px(10.))
            .h(px(10.))
            .rounded_full()
            .bg(graph_lane_color(own))
            .border_2()
            .border_color(p.panel)
            .into_any_element(),
    );
    div()
        .relative()
        .flex_shrink_0()
        .w(px(width))
        .h(px(CONTENT_H))
        .children(parts)
        .into_any_element()
}

fn render_log_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let selected = app.state.selected_commit.as_ref().map(|c| c.hash.clone());
    let visible = &app.state.commits[..app.state.commits.len().min(200)];
    let graph_index: HashMap<&str, usize> = visible
        .iter()
        .enumerate()
        .map(|(i, c)| (c.hash.as_str(), i))
        .collect();
    let graph = gitloom_core::graph::build_graph(visible, &graph_index);
    let graph_lanes = graph
        .iter()
        .map(|r| r.lanes_in.len().max(r.lanes_out.len()))
        .max()
        .unwrap_or(1)
        .clamp(1, 8);
    let mut rows: Vec<AnyElement> = Vec::new();
    for (row_index, c) in visible.iter().enumerate() {
        let sel = selected.as_deref() == Some(c.hash.as_str());
        let cc = c.clone();
        let hash = c.hash.clone();
        let graph_cell = render_commit_graph(&graph[row_index], graph_lanes, p);
        rows.push(
            Button::new(format!("commit-row-{hash}"))
                .label("")
                .ghost()
                .w_full()
                .h(px(52.))
                .px_2()
                .rounded_md()
                .justify_start()
                .when(sel, |b| b.bg(p.selection))
                .on_click(cx.listener(move |this, _, _, _| this.state.select_commit(cc.clone())))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .min_w_0()
                        .gap_1()
                        .on_mouse_down(MouseButton::Right, cx.listener({
                            let commit = c.clone();
                            move |this, event: &MouseDownEvent, _, cx| {
                                this.state.show_context_menu(commit.clone(), event.position, cx);
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(graph_cell)
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(Theme::global(cx).mono_font_family.clone())
                                        .text_color(p.accent)
                                        .child(c.short_hash().to_string()),
                                )
                                .when(!c.refs.is_empty(), |d| {
                                    d.child(pill(c.refs.first().cloned().unwrap_or_default(), p.accent, p.accent_soft))
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.))
                                        .text_color(p.fg)
                                        .truncate()
                                        .child(c.subject.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(p.muted)
                                .truncate()
                                .child(format!(
                                    "{}  ·  {}",
                                    c.author_name,
                                    format_log_date(c.author_time)
                                )),
                        ),
                )
                .into_any_element(),
        );
    }
    if rows.is_empty() {
        rows.push(empty_state(IconName::GitCommitHorizontal, tr("No commits"), "Commits will appear here.", p));
    }
    let mut filter_bar: Vec<AnyElement> = Vec::new();
    if let Some(path) = &app.state.follow_path {
        filter_bar.push(
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(28.))
                .px_3()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr("Follow history"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.accent)
                        .child(path.clone()),
                )
                .child(action_btn("log-filter-clear", "Clear", "log_filter_clear", cx))
                .into_any_element(),
        );
    } else if !app.state.log_filter.is_empty() {
        filter_bar.push(
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(28.))
                .px_3()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(trf("Filter: {}", &[("{}", &app.state.log_filter)]))
                .child(div().flex_1())
                .child(action_btn("log-filter-clear", "Clear", "log_filter_clear", cx))
                .into_any_element(),
        );
    }
    let left = div()
        .flex()
        .flex_col()
        .w(px(540.))
        .h_full()
        .flex_shrink_0()
        .bg(p.panel)
        .border_r_1()
        .border_color(p.border_soft)
        .children(filter_bar)
        .child(
            div()
                .id("log-list-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_1()
                .child(div().flex().flex_col().gap(px(1.)).children(rows)),
        )
        .into_any_element();

    let detail: AnyElement = match &app.state.selected_commit {
        None => div()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .items_center()
            .justify_center()
            .child(empty_state(
                IconName::GitCommitHorizontal,
                tr("Select a commit to see details"),
                "Pick a commit on the left.",
                p,
            ))
            .into_any_element(),
        Some(c) => {
            let mut files: Vec<AnyElement> = Vec::new();
            for fc in &app.state.commit_files {
                let path = fc.path.clone();
                let old_path = fc.old_path.clone();
                let status = fc.status;
                let hash = c.hash.clone();
                let path_for_click = path.clone();
                files.push(
                    Button::new(format!("cf-{hash}-{path}"))
                        .ghost()
                        .w_full()
                        .h(px(26.))
                        .px_2()
                        .justify_start()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.select_commit_file(
                                hash.clone(),
                                path_for_click.clone(),
                                old_path.clone(),
                                status,
                            );
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .w_full()
                                .min_w_0()
                                .child(crate::icon_art::file_glyph(&path, 15.))
                                .child(status_badge(status, p))
                                .child(div().text_size(px(11.)).text_color(p.fg).overflow_hidden().whitespace_nowrap().child(path)),
                        )
                        .into_any_element(),
                );
            }
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_4()
                        .bg(p.panel)
                        .border_b_1()
                        .border_color(p.border_soft)
                        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(c.subject.clone()))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child(format!("{} <{}>", c.author_name, c.author_email))
                                .child(format_date_time(c.author_time))
                                .child(
                                    div()
                                        .font_family(Theme::global(cx).mono_font_family.clone())
                                        .text_color(p.accent)
                                    .child(c.hash.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .pt_1()
                                .child(dynamic_btn(
                                    format!("log-cherry-{}", c.hash),
                                    tr("Cherry-pick"),
                                    format!("cherry_pick:{}", c.hash),
                                    cx,
                                ))
                                .child(dynamic_btn(
                                    format!("log-revert-{}", c.hash),
                                    tr("Revert"),
                                    format!("revert:{}", c.hash),
                                    cx,
                                ))
                                .child(dynamic_btn(
                                    format!("log-reword-{}", c.hash),
                                    tr("Reword…"),
                                    format!("reword:{}", c.hash),
                                    cx,
                                ))
                                .child(dynamic_btn(
                                    format!("log-drop-{}", c.hash),
                                    tr("Drop…"),
                                    format!("drop_commit:{}", c.hash),
                                    cx,
                                ))
                                .child(dynamic_btn(
                                    format!("log-plan-{}", c.hash),
                                    tr("Interactive Rebase…"),
                                    "rebase_plan".to_string(),
                                    cx,
                                )),
                        )
                        .when(!c.body.trim().is_empty(), |d| {
                            d.child(div().text_size(px(12.)).text_color(p.muted).child(c.body.clone()))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(26.))
                        .px_4()
                        .border_b_1()
                        .border_color(p.border_soft)
                        .text_size(px(10.))
                        .text_color(p.muted)
                        .child(trf("{} files changed", &[("{}", &app.state.commit_files.len().to_string())])),
                )
                .child(
                    div()
                        .id("commit-files-scroll")
                        .h(px(126.))
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .p_1()
                        .bg(p.panel)
                        .border_b_1()
                        .border_color(p.border_soft)
                        .child(div().flex().flex_col().gap(px(1.)).children(files)),
                )
                .child(render_diff(app, cx, p))
                .into_any_element()
        }
    };
    div().flex().flex_1().min_w_0().min_h_0().child(left).child(detail).into_any_element()
}

fn render_blame_page(app: &GitLoomApp, _cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mono = Theme::global(_cx).mono_font_family.clone();
    let header = div()
        .flex()
        .flex_col()
        .gap_1()
        .px_4()
        .py_3()
        .bg(p.panel)
        .border_b_1()
        .border_color(p.border_soft)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(IconName::FileDiff, 14.).text_color(p.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.fg)
                        .child(app.state.blame_path.clone().unwrap_or_default()),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(p.muted)
                        .child(format!("{}", app.state.blame.len())),
                ),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr("Each line is attributed to the last commit that changed it.")),
        );
    if app.state.blame.is_empty() {
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(empty_state(
                IconName::FileDiff,
                tr("No blame information"),
                tr("The file may be untracked or binary."),
                p,
            ))
            .into_any_element();
    }
    let column = |text, w| {
        div()
            .w(px(w))
            .pr_2()
            .flex_shrink_0()
            .text_size(px(9.))
            .text_color(p.faint)
            .child(text)
    };
    let column_header = div()
        .flex()
        .items_center()
        .h(px(24.))
        .px_4()
        .bg(p.panel)
        .border_b_1()
        .border_color(p.border_soft)
        .child(column(tr("Line"), 46.))
        .child(column(tr("Commit"), 86.))
        .child(column(tr("Author"), 110.))
        .child(column(tr("Date"), 92.))
        .child(div().flex_1().text_size(px(9.)).text_color(p.faint).child(tr("Code")));
    let mut rows: Vec<AnyElement> = Vec::new();
    for line in app.state.blame.iter().take(5000) {
        rows.push(
            div()
                .flex()
                .items_center()
                .h(px(23.))
                .px_4()
                .min_w_0()
                .font_family(mono.clone())
                .text_size(px(11.))
                .child(
                    div()
                        .w(px(46.))
                        .flex_shrink_0()
                        .text_color(p.faint)
                        .child(line.line_no.to_string()),
                )
                .child(
                    div()
                        .w(px(86.))
                        .flex_shrink_0()
                        .text_color(p.accent)
                        .child(line.short_hash().to_string()),
                )
                .child(
                    div()
                        .w(px(110.))
                        .flex_shrink_0()
                        .pr_2()
                        .truncate()
                        .text_color(p.muted)
                        .child(line.author.clone()),
                )
                .child(
                    div()
                        .w(px(92.))
                        .flex_shrink_0()
                        .truncate()
                        .text_color(p.faint)
                        .child(format_log_date(line.time)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.fg)
                        .child(line.content.clone()),
                )
                .into_any_element(),
        );
    }
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(header)
        .child(column_header)
        .child(
            div()
                .id("blame-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(rows),
        )
        .into_any_element()
}

fn render_rebase_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let overlay = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Hsla { a: 0.56, ..p.bg });
    let mono = Theme::global(cx).mono_font_family.clone();
    let mut rows: Vec<AnyElement> = Vec::new();
    for (idx, step) in app.state.rebase_plan.iter().enumerate() {
        let subject = app
            .state
            .commits
            .iter()
            .find(|c| c.hash == step.hash)
            .map(|c| c.subject.clone())
            .unwrap_or_else(|| step.hash.chars().take(7).collect());
        let verb = step.action.verb();
        let drop = verb == "drop";
        let color = if drop { p.danger } else { p.muted };
        rows.push(
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(28.))
                .px_2()
                .rounded_md()
                .when(drop, |d| d.bg(p.danger.opacity(0.10)))
                .child(
                    Button::new(format!("rebase-action-{idx}"))
                        .label(tr(verb).to_uppercase())
                        .ghost()
                        .h(px(22.))
                        .px_2()
                        .text_xs()
                        .text_color(color)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("rebase_cycle:{idx}"));
                        })),
                )
                .child(
                    div()
                        .w(px(64.))
                        .font_family(mono.clone())
                        .text_size(px(10.))
                        .text_color(p.faint)
                        .child(step.hash.chars().take(7).collect::<String>()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(p.fg)
                        .child(subject),
                )
                .into_any_element(),
        );
    }
    overlay
        .child(
            div()
                .w(px(680.))
                .max_h(px(600.))
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.raised)
                .shadow_lg()
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("Interactive Rebase")),
                        )
                        .child(
                            Button::new("rebase-x")
                                .icon(icon(IconName::X, 14.))
                                .ghost()
                                .compact()
                                .w(px(26.))
                                .h(px(26.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.state.action("rebase_cancel");
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child(trf(
                            "Rewrite {count} commits, oldest first. Click an action to cycle through pick, reword, squash, fixup, drop and edit.",
                            &[("count", &app.state.rebase_plan.len().to_string())],
                        )),
                )
                .child(
                    div()
                        .id("rebase-plan-scroll")
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .max_h(px(420.))
                        .overflow_y_scroll()
                        .children(rows),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(10.))
                                .text_color(p.faint)
                                .child(tr("Git will stop if a step needs your attention.")),
                        )
                        .child(
                            Button::new("rebase-cancel")
                                .label(tr("Cancel"))
                                .ghost()
                                .h(px(28.))
                                .px_3()
                                .text_xs()
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.state.action("rebase_cancel");
                                })),
                        )
                        .child(
                            Button::new("rebase-run")
                                .label(tr("Start Rebase"))
                                .primary()
                                .h(px(28.))
                                .px_4()
                                .text_xs()
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.state.action("rebase_run");
                                })),
                        ),
                ),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Diff view
// ---------------------------------------------------------------------------

fn render_diff(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mono = Theme::global(cx).mono_font_family.clone();
    if app.state.selected_change.is_none() && app.state.selected_commit.is_none() {
        return empty_state(IconName::FileDiff, "No file selected", "Select a file to view its diff", p);
    }
    if app.state.diff.is_none() {
        if app.state.diff_empty {
            return empty_state(IconName::FileDiff, tr("No differences"), "This file has no changes.", p);
        }
        if !app.state.diff_loading {
            return empty_state(
                IconName::FileDiff,
                tr("Select a file to view its diff"),
                "",
                p,
            );
        }
        return div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(p.muted)
            .child(tr("Loading..."))
            .into_any_element();
    }
    let diff = app.state.diff.as_ref().unwrap();
    if diff.binary {
        return empty_state(IconName::FileDiff, "Binary file", "Binary files cannot be shown as a diff.", p);
    }
    if diff.too_large {
        return empty_state(IconName::FileDiff, "Diff too large", "This file is too large to render here.", p);
    }
    let total: usize = diff.hunks.iter().map(|h| h.lines.len()).sum();
    if total > 5000 {
        return empty_state(
            IconName::FileDiff,
            trf("Diff too large: {total} lines", &[("total", &total.to_string())]),
            "Open the file in your editor for the complete diff.",
            p,
        );
    }
    if diff.hunks.is_empty() {
        return empty_state(IconName::FileDiff, tr("No differences"), "This file has no changes.", p);
    }
    let lang = language_for(&diff.path);
    let side_by_side = app.state.settings.side_by_side;
    let content = if side_by_side {
        render_side_by_side(app, diff, lang, p, &mono, app.state.settings.syntax_highlight, cx)
    } else {
        render_unified(app, diff, lang, p, &mono, app.state.settings.syntax_highlight, cx)
    };
    let mut scroll = div()
        .id("diff-scroll")
        .flex_1()
        .w_full()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll();
    // Side-by-side must keep both columns visible at once, so long lines are
    // clipped at their column edge. Unified diffs scroll horizontally instead.
    scroll = if side_by_side {
        scroll.overflow_x_hidden()
    } else {
        scroll.overflow_x_scroll()
    };
    scroll.child(content).into_any_element()
}

fn hunk_header(h: &Hunk, p: &Palette, mono: &SharedString) -> AnyElement {
    div()
        .flex()
        .items_center()
        .h(px(26.))
        .px_3()
        .my(px(3.))
        .mx_2()
        .rounded_md()
        .bg(p.accent.opacity(0.10))
        .font_family(mono.clone())
        .text_size(px(11.))
        .text_color(p.accent)
        .child(format!(
            "@@ -{},{} +{},{} @@",
            h.old_start, h.old_lines, h.new_start, h.new_lines
        ))
        .into_any_element()
}

fn render_unified(
    app: &GitLoomApp,
    diff: &FileDiff,
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    cx: &Context<GitLoomApp>,
) -> AnyElement {
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut row_id: usize = 0;
    for h in &diff.hunks {
        rows.push(hunk_header(h, p, mono));
        for l in &h.lines {
            let (bg, sign, sign_color) = match l.kind {
                LineKind::Add => (p.add_bg, "+", p.add_fg),
                LineKind::Delete => (p.del_bg, "-", p.del_fg),
                LineKind::Context => (p.bg, " ", p.faint),
            };
            let selected = app.state.settings.inline_blame
                && l.new_no.is_some()
                && app.state.diff_blame_line == l.new_no;
            let bg = if selected { mix(bg, p.accent, 0.16) } else { bg };
            let new_no = l.new_no;
            let num = l.old_no.map(|n| n.to_string()).unwrap_or_default();
            let num2 = l.new_no.map(|n| n.to_string()).unwrap_or_default();
            let code = code_text(&l.text, lang, p, mono, syntax, l.kind != LineKind::Context);
            let row = div()
                .id(format!("diff-line-{row_id}"))
                .flex()
                .items_start()
                .w_full()
                .min_h(px(20.))
                .bg(bg)
                .text_size(px(12.))
                .font_family(mono.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(no) = new_no {
                        this.state.select_diff_blame_line(no);
                    }
                }))
                .child(
                    div()
                        .w(px(44.))
                        .flex_shrink_0()
                        .text_right()
                        .pr_2()
                        .text_color(p.faint)
                        .child(num),
                )
                .child(
                    div()
                        .w(px(44.))
                        .flex_shrink_0()
                        .text_right()
                        .pr_2()
                        .text_color(p.faint)
                        .child(num2),
                )
                .child(
                    div()
                        .w(px(18.))
                        .flex_shrink_0()
                        .text_center()
                        .text_color(sign_color)
                        .child(sign),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pr_3()
                        .whitespace_nowrap()
                        .text_color(p.fg)
                        .child(code),
                );
            rows.push(row.into_any_element());
            if selected {
                if let Some(blame) = app.state.blame_annotation(new_no, &l.text) {
                    rows.push(diff_blame_bar(blame, p));
                }
            }
            row_id += 1;
        }
    }
    div().flex().flex_col().w_full().children(rows).into_any_element()
}

/// A full-width annotation strip below the active diff line. Putting the blame
/// in the row itself stole space from the code (and long lines painted over
/// the chip) in side-by-side view; the strip stays readable at any width.
fn diff_blame_bar(blame: &gitloom_core::model::BlameLine, p: &Palette) -> AnyElement {
    let when = format_date_time(blame.time);
    let label = if blame.summary.trim().is_empty() {
        format!("{} · {}", blame.author, when)
    } else {
        format!("{} · {} · {}", blame.author, when, blame.summary)
    };
    div()
        .flex()
        .items_center()
        .w_full()
        .min_h(px(24.))
        .gap_2()
        .pl(px(68.))
        .pr_3()
        .bg(p.accent.opacity(0.07))
        .overflow_hidden()
        .border_b_1()
        .border_color(p.border_soft)
        .text_size(px(10.))
        .text_color(p.muted)
        .whitespace_nowrap()
        .child(div().w(px(2.)).h(px(12.)).flex_shrink_0().rounded_full().bg(p.accent))
        .child(label)
        .into_any_element()
}

fn side_blame<'a>(
    app: &'a GitLoomApp,
    right: &Option<SideLine>,
) -> Option<&'a gitloom_core::model::BlameLine> {
    if !app.state.settings.inline_blame {
        return None;
    }
    let line = right.as_ref()?;
    let no = line.no?;
    if app.state.diff_blame_line != Some(no) {
        return None;
    }
    app.state.blame_annotation(Some(no), &line.text)
}

fn render_side_by_side(
    app: &GitLoomApp,
    diff: &FileDiff,
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    cx: &Context<GitLoomApp>,
) -> AnyElement {
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut row_id: usize = 0;
    let cached = &app.state.diff_side_rows;
    let use_cache = cached.len() == diff.hunks.len();
    for (hi, h) in diff.hunks.iter().enumerate() {
        rows.push(hunk_header(h, p, mono));
        if use_cache {
            for row in &cached[hi] {
                let blame = side_blame(app, &row.right);
                rows.push(side_row(
                    app, &row.left, &row.right, lang, p, mono, syntax, cx, row_id,
                ));
                row_id += 1;
                if let Some(blame) = blame {
                    rows.push(diff_blame_bar(blame, p));
                }
            }
        } else {
            // Defensive fallback for unusual states (e.g. before the first
            // diff event has populated the cache).
            for row in side_by_side(std::slice::from_ref(h)) {
                let blame = side_blame(app, &row.right);
                rows.push(side_row(
                    app, &row.left, &row.right, lang, p, mono, syntax, cx, row_id,
                ));
                row_id += 1;
                if let Some(blame) = blame {
                    rows.push(diff_blame_bar(blame, p));
                }
            }
        }
    }
    if rows.is_empty() {
        rows.push(
            div()
                .text_xs()
                .text_color(p.faint)
                .child(tr("No differences"))
                .into_any_element(),
        );
    }
    div().flex().flex_col().w_full().children(rows).into_any_element()
}

fn side_row(
    app: &GitLoomApp,
    left: &Option<SideLine>,
    right: &Option<SideLine>,
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    cx: &Context<GitLoomApp>,
    row_id: usize,
) -> AnyElement {
    let selected_no = right.as_ref().and_then(|line| line.no);
    let selected = app.state.settings.inline_blame
        && selected_no.is_some()
        && app.state.diff_blame_line == selected_no;
    div()
        .id(format!("diff-side-line-{row_id}"))
        .flex()
        .w_full()
        .min_h(px(21.))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(no) = selected_no {
                this.state.select_diff_blame_line(no);
            }
        }))
        .child(side_cell(left, lang, p, mono, syntax, false))
        .child(div().w(px(1.)).flex_shrink_0().bg(p.border_soft))
        .child(side_cell(right, lang, p, mono, syntax, selected))
        .into_any_element()
}

fn side_cell(
    line: &Option<SideLine>,
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    selected: bool,
) -> AnyElement {
    let Some(line) = line else {
        return div()
            .flex_1()
            .w(relative(0.5))
            .min_w_0()
            .h(px(21.))
            .bg(p.bg)
            .into_any_element();
    };
    let bg = match line.kind {
        LineKind::Add => p.add_bg,
        LineKind::Delete => p.del_bg,
        LineKind::Context => p.bg,
    };
    let bg = if selected { mix(bg, p.accent, 0.16) } else { bg };
    let sign = match line.kind {
        LineKind::Add => "+",
        LineKind::Delete => "-",
        LineKind::Context => " ",
    };
    let sign_color = match line.kind {
        LineKind::Add => p.add_fg,
        LineKind::Delete => p.del_fg,
        LineKind::Context => p.faint,
    };
    let code = code_text(&line.text, lang, p, mono, syntax, line.kind != LineKind::Context);
    let cell = div()
        .flex()
        .items_start()
        .flex_1()
        .w(relative(0.5))
        .min_w_0()
        .min_h(px(21.))
        .overflow_hidden()
        .bg(bg)
        .text_size(px(12.))
        .font_family(mono.clone())
        .child(
            div()
                .w(px(40.))
                .flex_shrink_0()
                .text_right()
                .pr_2()
                .text_color(p.faint)
                .child(line.no.map(|n| n.to_string()).unwrap_or_default()),
        )
        .child(
            div()
                .w(px(16.))
                .flex_shrink_0()
                .text_center()
                .text_color(sign_color)
                .child(sign),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pr_2()
                .whitespace_nowrap()
                .text_color(p.fg)
                .child(code),
        );
    cell.into_any_element()
}

fn code_text(
    text: &str,
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    changed: bool,
) -> AnyElement {
    let base = if changed { p.fg } else { p.fg };
    if !syntax || text.is_empty() || lang == "plain" {
        return div()
            .font_family(mono.clone())
            .text_size(px(12.))
            .text_color(base)
            .child(text.to_string())
            .into_any_element();
    }
    let highlights = syntax_highlights(text, lang, p);
    let styled = StyledText::new(text.to_string()).with_highlights(highlights.into_iter());
    div()
        .font_family(mono.clone())
        .text_size(px(12.))
        .text_color(base)
        .child(styled)
        .into_any_element()
}

fn language_for(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "rust",
        "py" | "pyi" => "python",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "ts" | "tsx" | "mts" => "typescript",
        "json" | "jsonc" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "sh" | "bash" | "zsh" | "ps1" => "shell",
        "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" => "cpp",
        "go" => "go",
        "java" | "kt" | "kts" => "java",
        "cs" => "csharp",
        "css" | "scss" | "less" => "css",
        "html" | "htm" | "xml" | "svg" => "html",
        "sql" => "sql",
        "md" | "markdown" => "plain",
        _ => "plain",
    }
}

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "case", "catch", "chan", "class", "const", "continue", "def",
    "default", "defer", "delete", "do", "else", "enum", "export", "extends", "extern", "false",
    "fn", "for", "from", "func", "function", "if", "impl", "implements", "import", "in",
    "instanceof", "interface", "let", "loop", "map", "match", "mod", "move", "mut", "namespace",
    "new", "nil", "none", "null", "or", "package", "private", "protected", "pub", "public",
    "range", "ref", "return", "select", "self", "static", "struct", "super", "switch", "this",
    "throw", "trait", "true", "try", "type", "typeof", "undefined", "unsafe", "use", "var",
    "void", "where", "while", "yield", "int", "long", "bool", "char", "string",
];

fn syntax_highlights(text: &str, lang: &str, p: &Palette) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut out: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let key_color = if p.dark { hsla(270., 0.58, 0.78, 1.) } else { hsla(270., 0.58, 0.42, 1.) };
    let type_color = if p.dark { hsla(190., 0.55, 0.72, 1.) } else { hsla(190., 0.62, 0.33, 1.) };
    let str_color = if p.dark { hsla(92., 0.42, 0.70, 1.) } else { hsla(92., 0.50, 0.32, 1.) };
    let num_color = if p.dark { hsla(28., 0.78, 0.70, 1.) } else { hsla(28., 0.78, 0.40, 1.) };
    let comment_color = p.faint;

    // Keywords and type names.
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let lower = word.to_ascii_lowercase();
            if KEYWORDS.contains(&lower.as_str()) {
                out.push((start..i, HighlightStyle { color: Some(key_color), ..Default::default() }));
            } else if word.chars().next().is_some_and(|c| c.is_uppercase()) {
                out.push((start..i, HighlightStyle { color: Some(type_color), ..Default::default() }));
            }
        } else if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.') {
                i += 1;
            }
            out.push((start..i, HighlightStyle { color: Some(num_color), ..Default::default() }));
        } else {
            i += 1;
        }
    }

    // Quoted strings (double quotes and backticks).
    let mut start: Option<(usize, char)> = None;
    for (idx, ch) in text.char_indices() {
        match (start, ch) {
            (None, '"' | '`') => start = Some((idx, ch)),
            (Some((s, q)), c) if c == q && idx > s => {
                out.push((s..idx + c.len_utf8(), HighlightStyle { color: Some(str_color), ..Default::default() }));
                start = None;
            }
            _ => {}
        }
    }

    // Comments (line comments only).
    let comment = if matches!(lang, "python" | "shell" | "toml" | "yaml") {
        text.find('#')
    } else {
        text.find("//")
    };
    if let Some(idx) = comment {
        out.push((
            idx..text.len(),
            HighlightStyle {
                color: Some(comment_color),
                font_style: Some(gpui_kit::gpui::FontStyle::Italic),
                ..Default::default()
            },
        ));
    }
    // StyledText turns this iterator into consecutive TextRuns and assumes the
    // ranges are sorted and non-overlapping. Overlapping highlight ranges used
    // to inflate the runs past the text length, which panicked inside GPUI's
    // DirectWrite layout (most visibly on lines containing non-ASCII text).
    out.sort_by(|a, b| a.0.start.cmp(&b.0.start).then(b.0.end.cmp(&a.0.end)));
    let mut cursor = 0usize;
    let mut resolved: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(out.len());
    for (range, style) in out {
        if range.end <= cursor {
            continue;
        }
        let start = range.start.max(cursor);
        if start >= range.end || !text.is_char_boundary(start) || !text.is_char_boundary(range.end) {
            continue;
        }
        resolved.push((start..range.end, style));
        cursor = range.end;
    }
    resolved
}

// ---------------------------------------------------------------------------
// Branch / tag / stash page
// ---------------------------------------------------------------------------

fn row_shell(label: String, secondary: Option<String>, active: bool, actions: Vec<AnyElement>, p: &Palette) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .min_h(px(38.))
        .px_2()
        .rounded_md()
        .when(active, |d| d.bg(p.selection))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(1.))
                .child(div().text_size(px(12.)).text_color(p.fg).overflow_hidden().whitespace_nowrap().child(label))
                .when_some(secondary, |d, s| {
                    d.child(div().text_size(px(10.)).text_color(p.muted).overflow_hidden().whitespace_nowrap().child(s))
                }),
        )
        .children(actions)
        .into_any_element()
}

fn render_sidebar_group_page(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    group: &str,
    p: &Palette,
) -> AnyElement {
    let mut rows: Vec<AnyElement> = Vec::new();
    match group {
        "branches" => {
            let favs = app.state.settings.favorite_branches.clone();
            let mut bs: Vec<_> = app.state.branches.iter().collect();
            bs.sort_by_key(|b| (!favs.contains(&b.name), b.name.clone()));
            for b in bs {
                let name = b.name.clone();
                let cur = b.current;
                let fav = favs.contains(&b.name);
                let remote = b.is_remote;
                let mut actions: Vec<AnyElement> = Vec::new();
                if !cur {
                    actions.push(dynamic_btn(
                        format!("br-co-{name}"),
                        "Checkout",
                        format!("checkout:{name}"),
                        cx,
                    ));
                    if !remote {
                        actions.push(dynamic_btn(format!("br-mg-{name}"), "Merge", format!("merge_branch:{name}"), cx));
                        actions.push(dynamic_btn(format!("br-rb-{name}"), "Rebase", format!("rebase_onto:{name}"), cx));
                        actions.push(dynamic_btn(format!("br-del-{name}"), "Delete", format!("delete_branch:{name}"), cx));
                    }
                }
                actions.push(dynamic_btn(
                    format!("br-fav-{name}"),
                    if fav { "★" } else { "☆" },
                    format!("favorite_branch:{name}"),
                    cx,
                ));
                let mut secondary = b.short_head().to_string();
                if b.ahead > 0 || b.behind > 0 {
                    secondary.push_str(&format!("   ↑{} ↓{}", b.ahead, b.behind));
                }
                if let Some(up) = &b.upstream {
                    secondary.push_str(&format!("   → {}", up));
                }
                let label = format!("{}{name}", if cur { "● " } else { "" });
                rows.push(row_shell(label, Some(secondary), cur, actions, p));
            }
        }
        "tags" => {
            for t in &app.state.tags {
                let name = t.name.clone();
                let secondary = format!(
                    "{}  ·  {}",
                    t.short_commit(),
                    tr(if t.annotated { "annotated" } else { "lightweight" })
                );
                rows.push(row_shell(
                    name.clone(),
                    Some(secondary),
                    false,
                    vec![dynamic_btn(format!("tag-del-{name}"), "Delete", format!("delete_tag:{name}"), cx)],
                    p,
                ));
            }
        }
        _ => {
            for s in &app.state.stashes {
                let spec = s.spec();
                let secondary = format!("{}  ·  {}", s.short_hash(), s.author);
                rows.push(row_shell(
                    format!("{spec}   {}", s.message),
                    Some(secondary),
                    false,
                    vec![
                        dynamic_btn(format!("st-ap-{}", s.index), "Apply", format!("stash_apply:{}", s.index), cx),
                        dynamic_btn(format!("st-pp-{}", s.index), "Pop", format!("stash_pop:{}", s.index), cx),
                        dynamic_btn(format!("st-dp-{}", s.index), "Drop", format!("stash_drop:{}", s.index), cx),
                    ],
                    p,
                ));
            }
        }
    }
    if rows.is_empty() {
        let (ic, title, hint) = match group {
            "branches" => (IconName::GitBranch, "No branches", "Create a branch from the toolbar."),
            "tags" => (IconName::Tag, "No tags", "Tags mark important revisions."),
            _ => (IconName::Archive, "No stashes", "Save uncommitted work for later."),
        };
        rows.push(empty_state(ic, title, hint, p));
    }
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .id("grp-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_2()
                .child(div().flex().flex_col().gap(px(1.)).children(rows)),
        )
        .into_any_element()
}

fn dynamic_btn(
    id: impl Into<gpui_kit::gpui::ElementId>,
    label: impl Into<SharedString>,
    action: String,
    cx: &Context<GitLoomApp>,
) -> AnyElement {
    let label: SharedString = label.into();
    Button::new(id)
        .label(tr(&label))
        .ghost()
        .h(px(25.))
        .px_2()
        .text_xs()
        .on_click(cx.listener(move |this, _, _, _| this.state.action(&action)))
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Simple list pages
// ---------------------------------------------------------------------------

fn render_list_page(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    which: &str,
    p: &Palette,
) -> AnyElement {
    let mut rows: Vec<AnyElement> = Vec::new();
    match which {
        "worktrees" => {
            for w in &app.state.worktrees {
                let path = w.path.clone();
                let secondary = w.branch.clone().unwrap_or_else(|| {
                    if w.detached { tr("detached HEAD") } else { w.head.clone() }
                });
                rows.push(row_shell(
                    format!("{}{}", if w.main { "main   " } else { "" }, w.path),
                    Some(format!(
                        "{}  ·  {}",
                        w.head.chars().take(8).collect::<String>(),
                        secondary
                    )),
                    w.main,
                    vec![
                        dynamic_btn(format!("wt-open-{path}"), "Open", format!("prompt:open_repo"), cx),
                        dynamic_btn(format!("wt-rm-{path}"), "Remove", format!("worktree_remove:{path}"), cx),
                    ],
                    p,
                ));
            }
        }
        "remotes" => {
            for r in &app.state.remotes {
                let name = r.name.clone();
                rows.push(row_shell(
                    name.clone(),
                    Some(format!("{}  →  {}", r.fetch_url, r.push_url)),
                    false,
                    vec![
                        dynamic_btn(format!("rm-f-{name}"), "Fetch", format!("remote_fetch:{name}"), cx),
                        dynamic_btn(format!("rm-d-{name}"), "Remove", format!("remote_remove:{name}"), cx),
                    ],
                    p,
                ));
            }
        }
        _ => {
            for s in &app.state.submodules {
                let path = s.path.clone();
                rows.push(row_shell(
                    path.clone(),
                    Some(format!("{}  ·  {}", s.state, s.sha.chars().take(10).collect::<String>())),
                    false,
                    vec![
                        dynamic_btn(format!("sm-u-{path}"), "Update", format!("submodule_update:{path}"), cx),
                        dynamic_btn(format!("sm-i-{path}"), "Init", format!("submodule_init:{path}"), cx),
                    ],
                    p,
                ));
            }
        }
    }
    if rows.is_empty() {
        let (ic, title, hint) = match which {
            "worktrees" => (IconName::Folder, "No worktrees", "Create a worktree from the toolbar."),
            "remotes" => (IconName::Globe, "No remotes", "Add a remote to push and fetch."),
            _ => (IconName::Boxes, "No submodules", "Submodules of this repository will appear here."),
        };
        rows.push(empty_state(ic, title, hint, p));
    }
    div()
        .id("list-page-scroll")
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .p_2()
        .child(div().flex().flex_col().gap(px(1.)).children(rows))
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Pull requests and console
// ---------------------------------------------------------------------------

fn render_prs_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let body = if app.state.pr_list.trim().is_empty() {
        empty_state(
            IconName::GitPullRequest,
            tr("No pull requests"),
            "Pull request information from your remote will appear here.",
            p,
        )
    } else {
        div()
            .flex()
            .flex_col()
            .p_4()
            .text_size(px(12.))
            .children(
                app.state
                    .pr_list
                    .lines()
                    .map(|l| div().py_1().text_color(p.fg).child(l.to_string()).into_any_element())
                    .collect::<Vec<_>>(),
            )
            .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(action_btn("pr-refresh", tr("Refresh"), "refresh", cx))
        .child(div().id("prs-scroll").flex_1().min_h_0().overflow_y_scroll().child(body))
        .into_any_element()
}

fn render_console_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mono = Theme::global(cx).mono_font_family.clone();
    let rows: Vec<AnyElement> = app
        .state
        .console
        .iter()
        .rev()
        .take(500)
        .map(|(is_cmd, line)| {
            div()
                .flex()
                .gap_2()
                .px_4()
                .py(px(2.))
                .font_family(mono.clone())
                .text_size(px(12.))
                .text_color(if *is_cmd { p.accent } else { p.fg.opacity(0.86) })
                .child(if *is_cmd { "$" } else { " " })
                .child(div().min_w_0().whitespace_nowrap().child(line.clone()))
                .into_any_element()
        })
        .collect();
    let body: AnyElement = if rows.is_empty() {
        empty_state(IconName::Terminal, tr("No commands executed yet"), "Git commands and output will appear here.", p)
    } else {
        div().flex().flex_col().py_2().children(rows).into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .flex()
                .justify_end()
                .px_2()
                .py_1()
                .child(
                    Button::new("console-clear")
                        .label(tr("Clear"))
                        .ghost()
                        .h(px(24.))
                        .text_xs()
                        .on_click(cx.listener(|this, _, _, _| this.state.console.clear())),
                ),
        )
        .child(div().id("console-scroll").flex_1().min_h_0().overflow_y_scroll().child(body))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlight_ranges_are_sorted_inside_the_text_and_never_overlap() {
        let p = palette(&Theme::default());
        for (text, lang) in [
            ("let s = \"Привет // not a comment\"; // 注释 with 中文", "rust"),
            ("const msg = \"let in string\"; const n = 0xFF; // let", "javascript"),
            ("fn main() { let t = \"héllo\"; } // trailing", "rust"),
            ("print(\"# not a comment\")  # 注释", "python"),
        ] {
            let ranges = syntax_highlights(text, lang, &p);
            let mut cursor = 0;
            for (range, _) in &ranges {
                assert!(range.start >= cursor, "ranges overlap or are unsorted in {text:?}");
                assert!(range.end <= text.len(), "range past end of text in {text:?}");
                assert!(text.is_char_boundary(range.start));
                assert!(text.is_char_boundary(range.end));
                assert!(range.start < range.end, "empty highlight in {text:?}");
                cursor = range.end;
            }
            assert!(!ranges.is_empty(), "expected some highlighting in {text:?}");
        }
    }

    #[test]
    fn keywords_inside_strings_do_not_produce_overlapping_runs() {
        let p = palette(&Theme::default());
        let ranges = syntax_highlights("\"let\" let", "rust", &p);
        for (i, (a, _)) in ranges.iter().enumerate() {
            for (b, _) in ranges.iter().skip(i + 1) {
                assert!(a.end <= b.start || b.end <= a.start);
            }
        }
    }

    #[test]
    fn language_detection_covers_common_repository_files() {
        assert_eq!(language_for("src/main.rs"), "rust");
        assert_eq!(language_for("app/App.TSX"), "typescript");
        assert_eq!(language_for("README.md"), "plain");
        assert_eq!(language_for("no-extension"), "plain");
    }
}
