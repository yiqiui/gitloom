//! GitLoom workspace view.
//!
//! Visual language: IntelliJ IDEA New UI for information density and Zed for
//! a quiet, low-chrome surface. This module owns layout and rendering only;
//! every Git operation still goes through `state.action` / `GitLoomState`.

use std::collections::HashMap;
use std::cell::Cell as StdCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gitloom_core::diff::{
    line_highlights, side_by_side, FileDiff, Hunk, LineKind, SideLine, SideRow,
};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{format_date_time, format_log_date, ChangeEntry, InProgress, MergeSegment};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::Icon;
use gpui_kit::gpui::{MouseButton,MouseDownEvent, ClickEvent, MouseMoveEvent,
    canvas, div, fill, hsla, img, point, px, relative, size, AnyElement, Bounds, Context, FontWeight,
    HighlightStyle, Hsla, Image, PaintQuad, BorderStyle, ScrollHandle,
    ImageFormat, ImageSource, IntoElement, KeyDownEvent, ObjectFit, SharedString, StyledText, Div,
    Role, Window, WindowControlArea, rgb,
};
use gpui_kit::prelude::*;

use crate::state::{GitLoomState, MinimapHover, Tab};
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

    let add_fg = if dark { hsla(146. / 360., 0.48, 0.72, 1.) } else { hsla(146. / 360., 0.55, 0.33, 1.) };
    let del_fg = if dark { hsla(2. / 360., 0.78, 0.77, 1.) } else { hsla(2. / 360., 0.68, 0.42, 1.) };
    let warning = if dark { hsla(38. / 360., 0.88, 0.66, 1.) } else { hsla(32. / 360., 0.82, 0.40, 1.) };
    let ok = add_fg;
    let danger = if dark { hsla(2. / 360., 0.78, 0.70, 1.) } else { hsla(2. / 360., 0.68, 0.44, 1.) };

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
    action: impl Into<String>,
    cx: &Context<GitLoomApp>,
) -> Button {
    let label: SharedString = label.into();
    let action: String = action.into();
    Button::new(id)
        .label(tr(&label))
        .ghost()
        .h(px(26.))
        .px_2()
        .text_xs()
        .on_click(cx.listener(move |this, _, _, _| this.state.action(&action)))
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
        Tab::Lfs => tr("Git LFS"),
        Tab::LocalHistory => tr("Local History"),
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
    window: &mut Window,
    cx: &mut Context<GitLoomApp>,
) -> AnyElement {
    let p = palette(Theme::global(cx));
    let header = render_header(app, cx, &p, window.is_maximized());
    let viewport_width: f32 = window.viewport_size().width.into();
    let viewport_height: f32 = window.viewport_size().height.into();
    let body = if app.state.repo.is_some() {
        div()
            .flex()
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .child(render_rail(app, cx, &p))
            .child(render_workspace(app, cx, &p, viewport_width))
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
        .when(app.state.msg_history_open, |d| d.child(render_msg_history_dialog(app, cx, &p)))
        .when(app.state.reflog_open, |d| d.child(render_reflog_dialog(app, cx, &p)))
        .when(app.state.push_dialog, |d| d.child(render_push_dialog(app, cx, &p)))
        .when(app.state.push_commits_dialog, |d| d.child(render_push_commits_dialog(app, cx, &p)))
        .when(app.state.local_history_dialog, |d| d.child(render_local_history_dialog(app, cx, &p)))
        .when(app.state.pull_dialog, |d| d.child(render_pull_dialog(app, cx, &p)))
        .when(app.state.merge_dialog.is_some(), |d| d.child(render_merge_dialog(app, cx, &p)))
        .when(app.state.submodule_update_dialog, |d| d.child(render_submodule_update_dialog(app, cx, &p)))
        .when(app.state.split_loading || app.state.split_plan.is_some(), |d| d.child(render_split_dialog(app, cx, &p)))
        .when(app.state.context_menu.is_some(), |d| d.child(crate::review_ui::render_history_menu(app, cx, &p, window.viewport_size())))
        .when(app.state.change_menu.is_some(), |d| d.child(crate::review_ui::render_change_menu(app, cx, &p)))
        .when(app.state.branch_menu.is_some(), |d| d.child(crate::review_ui::render_branch_menu(app, cx, &p)))
        .when(app.state.menu.is_some(), |d| d.child(render_menu(app, cx, &p, viewport_width, viewport_height)))
        .when(app.font_family_picker_open, |d| {
            d.child(crate::settings_ui::render_font_family_dropdown(app, cx, &p, window.viewport_size()))
        })
        .when(app.font_size_picker_open, |d| {
            d.child(crate::settings_ui::render_font_size_dropdown(app, cx, &p, window.viewport_size()))
        });
    root.capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.handle_keyboard(event, window, cx))).into_any_element()
}


impl GitLoomApp {
    fn handle_keyboard(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let lower_key = event.keystroke.key.to_ascii_lowercase();
        if lower_key == "escape" {
            if self.font_family_picker_open || self.font_size_picker_open {
                self.font_family_picker_open = false;
                self.font_size_picker_open = false;
                cx.stop_propagation();
                cx.notify();
                return;
            }
            let _ = review_ui_key(self, event, _window, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.state.prompt.is_some() {
            return;
        }
        if self.state.confirm.is_some() {
            if lower_key == "enter" {
                self.state.confirm_yes();
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if self.state.editing_line.is_some() || self.state.conflict_resolver_open || !self.state.rebase_plan.is_empty() {
            if review_ui_key(self, event, _window, cx) {
                cx.stop_propagation();
            }
            return;
        }
        if self.state.msg_history_open {
            cx.stop_propagation();
            return;
        }
        if self.state.reflog_open {
            cx.stop_propagation();
            return;
        }
        if self.state.push_dialog
            || self.state.pull_dialog
            || self.state.merge_dialog.is_some()
            || self.state.push_commits_dialog
            || self.state.local_history_dialog
            || self.state.submodule_update_dialog
        {
            cx.stop_propagation();
            return;
        }
        if self.state.split_loading || self.state.split_plan.is_some() {
            cx.stop_propagation();
            return;
        }
        if matches!(lower_key.as_str(), "control" | "shift" | "alt" | "meta" | "super" | "fn") {
            return;
        }
        let mut parts: Vec<String> = Vec::new();
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.platform { parts.push("Ctrl".into()); }
        if ks.modifiers.shift { parts.push("Shift".into()); }
        if ks.modifiers.alt { parts.push("Alt".into()); }
        parts.push(ks.key.to_uppercase());
        let pressed = gitloom_core::settings::normalize_binding(&parts.join("+"));
        let selected_action = self.state.settings.keymap.iter()
            .find(|(_, binding)| gitloom_core::settings::normalize_binding(binding) == pressed)
            .map(|(action, _)| action.clone())
            .or_else(|| gitloom_core::settings::default_keymap().into_iter()
                .find(|(_, binding)| gitloom_core::settings::normalize_binding(binding) == pressed)
                .map(|(action, _)| action));
        if let Some(action) = selected_action {
            self.state.menu = None;
            if action.starts_with("history_") {
                if self.state.selected_commit.is_none() { self.state.error = Some(tr("Select a commit first")); cx.notify(); return; }
                let Some(hash) = self.state.selected_commit.as_ref().map(|c| c.hash.clone()) else { return; };
                if self.state.pending_operations() && !self.state.history_still_available(&format!("{action}:{hash}")) {
                    self.state.defer_keyboard_history(format!("{action}:{hash}"));
                    cx.stop_propagation();
                    return;
                }
                self.run_commit_command(&format!("{action}:{hash}"), cx);
            } else {
                self.menu_action(&action, cx);
            }
            cx.stop_propagation();
            cx.notify();
        }
    }
}

fn review_ui_key(app: &mut GitLoomApp, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<GitLoomApp>) -> bool {
    // "menu_close" had no arm in menu_action, so ESC never dismissed the
    // menu bar dropdown; close it directly instead.
    if app.state.menu.is_some() { app.state.menu = None; cx.notify(); return true; }
    let key = event.keystroke.key.to_ascii_lowercase();
    if key == "escape" {
        if !app.state.rebase_plan.is_empty() {
            app.state.action("rebase_cancel");
        }
        app.state.msg_history_open = false;
        app.state.reflog_open = false;
        app.state.push_dialog = false;
        app.state.pull_dialog = false;
        app.state.merge_dialog = None;
        if app.state.push_commits_dialog {
            app.state.action("push_commits_cancel");
        }
        if app.state.local_history_dialog {
            app.state.action("local_history_cancel");
        }
        app.state.submodule_update_dialog = false;
        app.state.confirm = None;
        let had_prompt = app.state.prompt.is_some();
        if app.state.rebase_plan.is_empty() && !app.state.conflict_resolver_open {
            app.state.prompt = None;
            app.state.menu = None;
        }
        if !had_prompt && app.state.split_plan.is_some() {
            app.state.split_plan = None;
            app.state.split_hash.clear();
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
    if app.state.branch_menu.is_some() { return true; }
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

fn render_header(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette, maximized: bool) -> AnyElement {
    let repo_name = app.state.repo.as_ref().map(|r| r.name()).unwrap_or_default();
    let branch = app.state.status.branch.clone();
    // `half_w` approximates half the trigger's rendered width so a click can
    // anchor the dropdown at the trigger's left edge, like IDEA does.
    let menu = |id: &'static str, label: &'static str, key: &'static str, open: bool, half_w: f32| {
        let kind = key.strip_prefix("menu:").unwrap_or(key).to_string();
        let kind_hover = kind.clone();
        // Stop mouse-downs from bubbling to the header, whose listener closes
        // the open dropdown. The trigger's own click handler already toggles
        // (same menu) or switches (another menu) while a dropdown is open.
        // The open menu's trigger gets the accent wash on the wrapper: the
        // Button's own style pipeline is off-limits for bg/hover (it installs
        // its own hover style and a duplicate panics at render).
        div()
            .when(open, |d| d.bg(p.accent_soft).rounded_md())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            // IDEA's menu bar switches the open dropdown when the pointer
            // moves onto another trigger; the panel re-anchors under it.
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if this.state.menu.is_some() && this.state.menu.as_deref() != Some(kind_hover.as_str()) {
                    // The pointer has just entered this trigger's hitbox, so
                    // its position is (approximately) the trigger's left edge
                    // — exactly what the panel should align to.
                    this.menu_anchor = f32::from(event.position.x);
                    this.state.menu = Some(kind_hover.clone());
                    cx.notify();
                }
            }))
            .child(
                Button::new(id)
                    .label(tr(label))
                    .ghost()
                    .h(px(26.))
                    .px_2()
                    .text_size(px(12.))
                    // The open menu's trigger stays highlighted, like IDEA.
                    .text_color(if open { p.fg } else { p.muted })
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        // The dropdown anchors at the clicked trigger's left
                        // edge; keyboard-triggered opens keep the last anchor.
                        if let ClickEvent::Mouse(click) = event {
                            this.menu_anchor = f32::from(click.up.position.x) - half_w;
                        }
                        this.menu_action(key, cx);
                    })),
            )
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

    let window_buttons = [
        CaptionButton {
            id: "win-min",
            label: "Minimize",
            glyph: IconName::Minus,
            area: WindowControlArea::Min,
            danger: false,
        },
        CaptionButton {
            id: "win-max",
            label: if maximized { "Restore" } else { "Maximize" },
            glyph: if maximized { IconName::Copy } else { IconName::Square },
            area: WindowControlArea::Max,
            danger: false,
        },
        CaptionButton {
            id: "win-close",
            label: "Close",
            glyph: IconName::X,
            area: WindowControlArea::Close,
            danger: true,
        },
    ]
    .into_iter()
    .map(|spec| {
        let action: fn(&mut Window) = match spec.area {
            WindowControlArea::Min => |window| window.minimize_window(),
            WindowControlArea::Max if maximized => restore_window,
            WindowControlArea::Max => |window| window.zoom_window(),
            _ => |window| window.remove_window(),
        };
        caption_button(spec, p, cx, action)
    })
    .collect::<Vec<_>>();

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
        // Any click on the header that is not caught by a dropdown trigger
        // (blank header space, caption buttons, toolbar icons) dismisses the
        // open menu.
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
            if this.state.menu.is_some() {
                this.state.menu = None;
                cx.notify();
            }
        }))
        .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
            if this.state.menu.is_some() {
                this.state.menu = None;
                cx.notify();
            }
        }))
        .child(div().w(px(1.)).h(px(15.)).mx_1().bg(p.border_soft))
        .child(crate::icon_art::Glyph::Git.coloured(16., p.fg))
        .child(menu("menu-git", "Git", "menu:git", app.state.menu.as_deref() == Some("git"), 17.))
        .child(menu("menu-view", "View", "menu:view", app.state.menu.as_deref() == Some("view"), 22.))
        .child(menu("menu-help", "Help", "menu:help", app.state.menu.as_deref() == Some("help"), 22.))
        // Empty space between the menus and the right-hand icons drags the
        // window. Keep interactive children OUT of this container: the platform
        // hit test also sees ancestor hitboxes, so a button inside a drag area
        // would be treated as the caption and never receive its click.
        .child(
            div()
                .flex_1()
                // Without this the flex item keeps its min-content width and
                // the right-hand controls (refresh/settings/window buttons)
                // are pushed past the window edge on narrow viewports.
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .justify_end()
                .pr_2()
                // While a dropdown is open the header strip must receive
                // clicks (to dismiss the menu) instead of starting a window
                // drag through the native hit test.
                .when(app.state.menu.is_none(), |d| d.window_control_area(WindowControlArea::Drag))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child(icon(IconName::FolderOpen, 13.))
                        .child(repo_name),
                ),
        )
        .child(div().flex().items_center().gap_1().pr_2().children(right))
        .children(window_buttons)
        .into_any_element()
}

/// A Windows-style caption button. The marked control area is handled by the
/// platform (native snap layouts on Windows); `on_click` covers platforms
/// without control-area hit testing.
struct CaptionButton {
    id: &'static str,
    label: &'static str,
    glyph: IconName,
    area: WindowControlArea,
    danger: bool,
}

/// GPUI's `zoom_window` sends `SW_MAXIMIZE` unconditionally on Windows, so
/// restoring a maximized window needs an explicit `SW_RESTORE` on our HWND.
fn restore_window(_window: &mut Window) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible, ShowWindowAsync, SW_RESTORE,
        };
        unsafe extern "system" fn find_main(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == std::process::id() && IsWindowVisible(hwnd) != 0 {
                unsafe { *(lparam as *mut HWND) = hwnd };
                return 0;
            }
            1
        }
        let mut hwnd: HWND = std::ptr::null_mut();
        unsafe { EnumWindows(Some(find_main), &mut hwnd as *mut HWND as LPARAM) };
        if !hwnd.is_null() {
            unsafe { ShowWindowAsync(hwnd, SW_RESTORE) };
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        _window.zoom_window();
    }
}

fn caption_button(
    spec: CaptionButton,
    p: &Palette,
    cx: &Context<GitLoomApp>,
    action: impl Fn(&mut Window) + 'static,
) -> AnyElement {
    div()
        .id(spec.id)
        .role(Role::Button)
        .accessibility_id(spec.id)
        .aria_label(tr(spec.label))
        .window_control_area(spec.area)
        .on_click(cx.listener(move |_, _, window, _| action(window)))
        .flex()
        .items_center()
        .justify_center()
        .w(px(44.))
        .h_full()
        .flex_shrink_0()
        .text_color(p.muted)
        .hover(move |s| {
            if spec.danger {
                s.bg(rgb(0xe81123)).text_color(rgb(0xffffff))
            } else {
                s.bg(mix(p.panel, p.fg, 0.08))
            }
        })
        .child(icon(spec.glyph, 13.))
        .into_any_element()
}

fn render_rail(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    use crate::icon_art::Glyph;
    let top: [(Tab, Glyph); 12] = [
        (Tab::Commit, Glyph::Commit),
        (Tab::Log, Glyph::History),
        (Tab::Branches, Glyph::Branches),
        (Tab::Worktree, Glyph::Worktree),
        (Tab::Stashes, Glyph::Stashes),
        (Tab::Tags, Glyph::Tags),
        (Tab::Remotes, Glyph::Remotes),
        (Tab::Submodules, Glyph::Submodules),
        (Tab::PullRequests, Glyph::PullRequests),
        (Tab::Lfs, Glyph::Lfs),
        (Tab::LocalHistory, Glyph::LocalHistory),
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
        .child(ic.icon(19.).text_color(if active { p.accent } else { p.muted }))
        .ghost()
        .compact()
        .w(px(46.))
        .h(px(40.))
        .rounded_md()
        .accessibility_label(tab_title(tab))
        .when(active, |b| {
            b.bg(p.accent_soft)
                .border_l_2()
                .border_color(p.accent)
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
    bar.child(
        Button::new("status-find-action")
            .label(format!("{} Ctrl+Shift+A", tr("Find Action")))
            .ghost()
            .h(px(22.))
            .px_1()
            .text_xs()
            .text_color(p.faint)
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.action("prompt:find_action");
                cx.notify();
            }))
            .into_any_element(),
    )
    .into_any_element()
}

fn render_menu(app: &GitLoomApp, cx: &mut Context<GitLoomApp>, p: &Palette, viewport_width: f32, viewport_height: f32) -> AnyElement {
    let kind = app.state.menu.clone().unwrap_or_default();
    let in_progress = app.state.status.in_progress.is_some();
    let items: Vec<(String, &'static str)> = match kind.as_str() {
        "git" => vec![
            (tr("Open Commit"), "open_commit"),
            ("---".into(), "---"),
            (tr("Update Project"), "update"),
            (tr("Pull"), "pull"),
            (tr("Pull (Rebase)"), "pull_rebase"),
            (tr("Pull Options…"), "pull_options"),
            (tr("Fetch"), "fetch"),
            (tr("Push"), "push"),
            (tr("Force Push"), "push_force"),
            (tr("Push Options…"), "push_options"),
            (tr("Sync"), "sync"),
            (tr("Fast-forward"), "fast_forward"),
            ("---".into(), "---"),
            (tr("New Branch"), "prompt:new_branch"),
            (tr("New Tag"), "prompt:new_tag"),
            (tr("Stash"), "prompt:stash"),
            (tr("Stash Pop"), "stash_pop"),
            (tr("Shelve…"), "shelve"),
            (tr("Ignore"), "ignore"),
            (tr("Clean…"), "clean"),
            (tr("Apply Patch…"), "apply_patch"),
            (tr("Create Patch…"), "create_patch"),
            ("---".into(), "---"),
            (tr("Interactive Rebase…"), "rebase_plan"),
            (tr("Checkout Revision…"), "prompt:checkout_rev"),
            (tr("Show Reflog…"), "show_reflog"),
            (tr("Bisect…"), "bisect_start"),
            ("---".into(), "---"),
            (tr("Clone repository…"), "prompt:clone_url"),
            (tr("Open repository…"), "prompt:open_repo"),
            (tr("Commit Template"), "prompt:commit_template"),
            (tr("Undo Last Commit"), "undo_last_commit"),
            (tr("Refresh"), "refresh"),
            (tr("Open Terminal"), "open_terminal"),
            (tr("Git Settings"), "tab:settings"),
        ],
        "view" => vec![
            (tr("Light theme"), "theme:light"),
            (tr("Dark theme"), "theme:dark"),
            ("---".into(), "---"),
            (tr("Increase font"), "font:+"),
            (tr("Decrease font"), "font:-"),
            ("---".into(), "---"),
            (tr("Focus commit message"), "open_commit"),
            (tr("Find Action"), "prompt:find_action"),
            ("---".into(), "---"),
            ("Toggle side-by-side diff".into(), "toggle:side_by_side"),
            ("Toggle syntax highlighting".into(), "toggle:syntax_highlight"),
            ("Inline blame in diffs".into(), "toggle:inline_blame"),
        ],
        _ => vec![
            (format!("GitLoom {}", env!("CARGO_PKG_VERSION")), "none"),
            ("Apache-2.0".into(), "none"),
            ("github.com/yiqiui/gitloom".into(), "url:github"),
        ],
    };
    let mut rows: Vec<AnyElement> = Vec::new();
    for (idx, (label, action)) in items.into_iter().enumerate() {
        let action = action.to_string();
        if action == "---" {
            rows.push(div().h(px(1.)).my_1().bg(p.border_soft).into_any_element());
            continue;
        }
        let disabled = action == "none"
            || matches!(action.as_str(), "continue" | "skip" | "abort") && !in_progress;
        let shortcut = if disabled { String::new() } else { app.state.menu_shortcut(&action) };
        // IDEA marks toggleable entries with a leading check; `checked`
        // mirrors the live setting so the menu reflects the current state.
        let toggleable = matches!(action.as_str(), "toggle:side_by_side" | "toggle:syntax_highlight" | "toggle:inline_blame");
        let checked = match action.as_str() {
            "toggle:side_by_side" => app.state.settings.side_by_side,
            "toggle:syntax_highlight" => app.state.settings.syntax_highlight,
            "toggle:inline_blame" => app.state.settings.inline_blame,
            _ => false,
        };
        rows.push(
            Button::new(format!("menu-item-{kind}-{idx}"))
                .ghost()
                .justify_start()
                .w_full()
                .h(px(26.))
                .px_2()
                .rounded_md()
                .when(disabled, |b| b.text_color(p.faint))
                // NOTE: no custom `.hover()` here — gpui-kit's Button already
                // installs one and a second hover style panics at render.
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(16.))
                                .flex_shrink_0()
                                .text_size(px(12.))
                                .text_color(p.accent)
                                .child(if toggleable && checked { "✓".to_string() } else { String::new() }),
                        )
                        .child(div().min_w_0().truncate().text_size(px(12.)).text_color(if disabled { p.faint } else { p.fg }).child(label.clone()))
                        .child(div().flex_1())
                        .when(!shortcut.is_empty(), |d| {
                            d.child(div().flex_shrink_0().text_size(px(11.)).text_color(p.faint).child(shortcut))
                        }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.menu = None;
                    if !disabled {
                        this.menu_action(&action, cx);
                    }
                }))
                .into_any_element(),
        );
    }
    if in_progress {
        for (label, action) in [
            (tr("Continue"), "continue"),
            (tr("Abort"), "abort"),
        ] {
            rows.push(
                Button::new(format!("menu-item-progress-{label}"))
                    .ghost()
                    .justify_start()
                    .w_full()
                    .h(px(26.))
                    .px_3()
                    .child(div().text_size(px(12.)).child(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.menu = None;
                        this.menu_action(action, cx);
                    }))
                    .into_any_element(),
            );
        }
    }
    let panel = div()
        .id("app-menu-list")
        .occlude()
        .overflow_y_scroll()
        .max_h(px((viewport_height - 44.).max(120.)))
        .absolute()
        // Flush under the menu bar: the backdrop already starts at the
        // header's bottom edge, so the panel's own top offset must be 0 —
        // any extra offset shows the page underneath as a gap.
        .top(px(0.))
        // Anchor at the trigger's left edge (IDEA): the trigger stores its
        // own left-edge estimate, clamped so the panel stays inside view.
        .left(px(app.menu_anchor.clamp(4., (viewport_width - 292.).max(4.))))
        .w(px(280.))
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
        // Swallow mouse-downs inside the panel so they never reach the
        // backdrop below; items still receive their mouse-up clicks.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
    // Clicking anywhere outside the dropdown dismisses it — the expected
    // menu-bar behavior, matching the context menus' backdrops.
    div()
        .id("app-menu-backdrop")
        .absolute()
        .top(px(34.))
        .left(px(0.))
        .right(px(0.))
        .bottom(px(0.))
        // Below the header: the menu triggers stay live so re-clicking the
        // open menu's trigger toggles it closed and another trigger switches.
        // `occlude` stops the click from also reaching the UI underneath.
        .occlude()
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
            this.state.menu = None;
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
            this.state.menu = None;
            cx.notify();
        }))
        .child(panel)
        .into_any_element()
}

fn commit_hard(key: &str) -> bool { key.starts_with("history_reset_hard:") }
fn commit_keep(key: &str) -> bool { key.starts_with("history_reset_keep:") }
fn commit_mixed(key: &str) -> bool { key.starts_with("history_reset_mixed:") }
fn render_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let overlay = div().absolute().inset_0().flex().items_center().justify_center().bg(Hsla { a: 0.56, ..p.bg }).occlude();
    if let Some((title, _, what)) = &app.state.prompt {
        let (title, what) = (title.clone(), what.clone());
        return match what.as_str() {
            "open_repo" => render_open_repo_dialog(app, cx, p, overlay, title),
            "clone_url" => render_clone_dialog(app, cx, p, overlay, title),
            _ => render_simple_prompt(app, cx, p, overlay, title),
        };
    }
    if let Some((title, body, key)) = &app.state.confirm {
        let reset = app.state.reset_preview();
        let stale = key.starts_with("history_") && !app.state.history_still_available(key);
        let mut rows = div().flex().flex_col().gap_2();
        if let Some(impact) = &reset {
            let info = format!("{} {}  ·  {} {}  ·  {} {}", tr("Staged"), impact.staged, tr("Working tree changes"), impact.dirty, tr("Untracked"), impact.untracked);
            rows = rows.child(div().p_3().rounded_md().bg(p.bg).flex().flex_col().gap_1()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(info))
                .when(impact.conflict > 0, |d| d.child(div().text_xs().text_color(p.warning).child(format!("{} {}", tr("Conflicted files"), impact.conflict))))
                .when(impact.partial || app.state.status.in_progress.is_some(), |d| d.child(div().text_xs().text_color(p.warning).child(tr("Read-only files are included. Check the Index and Working Tree precisely with git status."))))
                .child(div().text_xs().text_color(p.muted).child(if commit_hard(key) { tr("Hard reset discards staged and tracked working-tree changes. Untracked files are kept.") } else if commit_keep(key) { tr("Keep reset moves HEAD only when uncommitted changes do not overlap. It refuses instead of overwriting them.") } else if commit_mixed(key) { tr("Mixed reset clears staged changes and keeps your working-tree edits. Untracked files are kept.") } else { tr("Soft reset moves HEAD only. Staged and working-tree changes are kept.") })));
        }
        if stale {
            rows = rows.child(div().text_sm().text_color(p.warning).child(tr("This action is no longer available. Refresh or right-click the commit again.")));
        }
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
                    .child(rows)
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
                                    .on_click(cx.listener(move |this, _, _, _| if !stale { this.state.confirm_yes(); }))
                                    .h(px(28.))
                                    .px_4()
                                    .text_xs(),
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

fn dialog_header(title: String, cx: &Context<GitLoomApp>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(
            Button::new("prompt-x")
                .icon(icon(IconName::X, 14.))
                .ghost()
                .compact()
                .w(px(26.))
                .h(px(26.))
                .on_click(cx.listener(|this, _, _, _| this.state.prompt = None)),
        )
        .into_any_element()
}

fn dialog_footer(cx: &Context<GitLoomApp>, ok_label: String) -> AnyElement {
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
                .label(ok_label)
                .primary()
                .h(px(28.))
                .px_4()
                .text_xs()
                .on_click(cx.listener(|this, _, _, _| this.state.submit_prompt())),
        )
        .into_any_element()
}

fn render_simple_prompt(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    p: &Palette,
    overlay: Div,
    title: String,
) -> AnyElement {
    let what = app
        .state
        .prompt
        .as_ref()
        .map(|(_, _, what)| what.clone())
        .unwrap_or_default();
    let find_action = app
        .state
        .prompt
        .as_ref()
        .is_some_and(|(_, _, what)| what == "find_action");
    let mut candidates: Vec<AnyElement> = Vec::new();
    if find_action {
        // IDEA-like find action: list every match for the typed query instead
        // of silently running the first substring hit.
        let matches = GitLoomState::find_action_matches(&app.state.input);
        for (key, label) in matches.iter().take(10) {
            let key = *key;
            candidates.push(
                Button::new(format!("find-action-result-{key}"))
                    .label(tr(label))
                    .ghost()
                    .w_full()
                    .h(px(30.))
                    .justify_start()
                    .text_sm()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.prompt = None;
                        this.state.action(key);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        if matches.is_empty() {
            candidates.push(
                div()
                    .px_2()
                    .py_2()
                    .text_sm()
                    .text_color(p.muted)
                    .child(tr("No matching actions"))
                    .into_any_element(),
            );
        }
    }
    let mut card = div()
        .w(px(500.))
        .rounded_lg()
        .border_1()
        .border_color(p.border)
        .bg(p.raised)
        .shadow_lg()
        .p_5()
        .flex()
        .flex_col()
        .gap_3()
        .child(dialog_header(title, cx));
    // Path-like fields get a native picker; every field gets a one-line hint
    // so the expected format is visible without leaving the dialog.
    let browse: Option<bool> = prompt_browse(&what);
    let input_row = div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            gpui_kit::component::input::Input::new(&app.prompt_input)
                .bordered(true)
                .flex_1()
                .into_any_element(),
        )
        .when_some(browse, |row, pick_folder_dialog| {
            row.child(
                Button::new("prompt-browse")
                    .label(tr("Browse…"))
                    .ghost()
                    .h(px(28.))
                    .px_3()
                    .text_xs()
                    .on_click(cx.listener(move |_, _, window, cx| {
                        let on_pick = |app: &mut GitLoomApp,
                                       path: std::path::PathBuf,
                                       window: &mut Window,
                                       cx: &mut Context<GitLoomApp>| {
                            let value = path.display().to_string();
                            app.state.input = value.clone();
                            app.prompt_input.update(cx, |input, cx| {
                                input.set_value(value, window, cx)
                            });
                            cx.notify();
                        };
                        if pick_folder_dialog {
                            pick_folder(cx, window, on_pick);
                        } else {
                            pick_file(cx, window, on_pick);
                        }
                    })),
            )
        });
    card = card.child(input_row);
    if let Some(hint) = prompt_hint(&what) {
        card = card.child(div().text_xs().text_color(p.muted).child(tr(&hint)));
    }
    if find_action {
        card = card.child(div().flex().flex_col().gap(px(2.)).children(candidates));
    }
    overlay
        .child(card.child(dialog_footer(cx, tr("OK"))))
        .into_any_element()
}

/// One-line format hint shown under a prompt input, keyed by prompt action.
fn prompt_hint(what: &str) -> Option<String> {
    Some(match what {
        "git_path" => tr("Empty = git from PATH"),
        "proxy" => tr("Example: http://127.0.0.1:7890 (empty = no proxy)"),
        "ssh_key" => tr("Path to a private key, e.g. C:\\Users\\me\\.ssh\\id_ed25519"),
        "external_editor" => tr("Command line, e.g. code -g"),
        "external_terminal" => tr("Command line, e.g. wt -d"),
        "clone_dir" => tr("Folder for new clones"),
        "commit_template" => tr("Template file path"),
        "pre_hook" | "hook_pre" | "post_hook" | "hook_post" => {
            tr("Shell command; empty disables the hook")
        }
        "keymap_edit" => tr("Press a key combination, or type a binding like Ctrl+K"),
        "lfs_track" => tr("Pattern like *.psd or assets/**/*.bin"),
        _ => return None,
    })
}

/// `Some(true)` = pick a folder, `Some(false)` = pick a file, `None` = text only.
fn prompt_browse(what: &str) -> Option<bool> {
    match what {
        "clone_dir" => Some(true),
        "git_path" | "ssh_key" | "commit_template" => Some(false),
        _ => None,
    }
}

/// Open the native folder picker off the UI thread.
///
/// `rfd`'s blocking dialogs run a nested Win32 message loop; calling them
/// directly from a GPUI click handler lets input timers re-borrow the entity
/// while it is still mutably borrowed and panics. Running the picker on the
/// background executor and applying the result with `update_in` keeps the UI
/// loop free.
fn pick_folder(
    cx: &mut Context<GitLoomApp>,
    window: &Window,
    on_pick: impl FnOnce(&mut GitLoomApp, std::path::PathBuf, &mut Window, &mut Context<GitLoomApp>) + 'static,
) {
    let task = cx.background_spawn(async move { rfd::FileDialog::new().pick_folder() });
    cx.spawn_in(window, async move |this, cx| {
        if let Some(path) = task.await {
            let _ = this.update_in(cx, |app, window, cx| on_pick(app, path, window, cx));
        }
    })
    .detach();
}

/// Same pattern as [`pick_folder`] but for choosing a single existing file
/// (git executable, SSH key, commit template, …).
fn pick_file(
    cx: &mut Context<GitLoomApp>,
    window: &Window,
    on_pick: impl FnOnce(&mut GitLoomApp, std::path::PathBuf, &mut Window, &mut Context<GitLoomApp>) + 'static,
) {
    let task = cx.background_spawn(async move { rfd::FileDialog::new().pick_file() });
    cx.spawn_in(window, async move |this, cx| {
        if let Some(path) = task.await {
            let _ = this.update_in(cx, |app, window, cx| on_pick(app, path, window, cx));
        }
    })
    .detach();
}

/// IDEA-style "Open Repository" dialog: directory input, native folder picker
/// and a clickable list of recently opened repositories.
fn render_open_repo_dialog(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    p: &Palette,
    overlay: Div,
    title: String,
) -> AnyElement {
    let mut recent: Vec<AnyElement> = Vec::new();
    for path in app.state.settings.open_repos.iter().take(6) {
        let path_for_click = path.clone();
        recent.push(
            Button::new(format!("open-recent-{path}"))
                .ghost()
                .w_full()
                .h(px(34.))
                .justify_start()
                .px_2()
                .text_xs()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.state.input = path_for_click.clone();
                    this.prompt_input
                        .update(cx, |input, cx| input.set_value(path_for_click.clone(), window, cx));
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(icon(IconName::FolderOpen, 14.).flex_shrink_0().text_color(p.muted))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.fg)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(path.clone()),
                        ),
                )
                .into_any_element(),
        );
    }
    let recent_panel: AnyElement = if recent.is_empty() {
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(tr("No recent repositories. Open a folder to get started."))
            .into_any_element()
    } else {
        div().flex().flex_col().gap_1().children(recent).into_any_element()
    };
    overlay
        .child(
            div()
                .w(px(560.))
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.raised)
                .shadow_lg()
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .child(dialog_header(title, cx))
                .child(div().text_size(px(11.)).text_color(p.muted).child(tr("Directory:")))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div().flex_1().min_w_0().child(
                                gpui_kit::component::input::Input::new(&app.prompt_input)
                                    .bordered(true)
                                    .h(px(32.)),
                            ),
                        )
                        .child(
                            Button::new("open-repo-browse")
                                .label(tr("Browse..."))
                                .ghost()
                                .h(px(32.))
                                .px_3()
                                .text_xs()
                                .flex_shrink_0()
                                .on_click(cx.listener(|_this, _, window, cx| {
                                    pick_folder(cx, window, |this, path, window, cx| {
                                        let value = path.display().to_string();
                                        this.state.input = value.clone();
                                        this.prompt_input
                                            .update(cx, |input, cx| input.set_value(value, window, cx));
                                        cx.notify();
                                    });
                                })),
                        ),
                )
                .child(
                    div()
                        .border_t_1()
                        .border_color(p.border_soft)
                        .pt_3()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_size(px(11.)).text_color(p.muted).child(tr("Recent Repositories")))
                        .child(recent_panel),
                )
                .child(dialog_footer(cx, tr("Open"))),
        )
        .into_any_element()
}

/// IDEA-style "Get from VCS" dialog: Git URL, parent directory with a native
/// folder picker and a live preview of the clone destination.
fn render_clone_dialog(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    p: &Palette,
    overlay: Div,
    title: String,
) -> AnyElement {
    let repo_name = app
        .state
        .input
        .trim()
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .map(|n| n.trim_end_matches(".git"))
        .filter(|n| !n.is_empty())
        .unwrap_or("");
    let destination = if app.state.clone_dir.trim().is_empty() {
        repo_name.to_string()
    } else {
        std::path::Path::new(app.state.clone_dir.trim())
            .join(repo_name)
            .display()
            .to_string()
    };
    overlay
        .child(
            div()
                .w(px(560.))
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.raised)
                .shadow_lg()
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .child(dialog_header(title, cx))
                .child(div().text_size(px(11.)).text_color(p.muted).child(tr("Git Repository URL")))
                .child(
                    gpui_kit::component::input::Input::new(&app.prompt_input)
                        .bordered(true)
                        .h(px(32.)),
                )
                .child(div().text_size(px(11.)).text_color(p.muted).child(tr("Parent directory:")))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div().flex_1().min_w_0().child(
                                gpui_kit::component::input::Input::new(&app.clone_dir_input)
                                    .bordered(true)
                                    .h(px(32.)),
                            ),
                        )
                        .child(
                            Button::new("clone-dir-browse")
                                .label(tr("Browse..."))
                                .ghost()
                                .h(px(32.))
                                .px_3()
                                .text_xs()
                                .flex_shrink_0()
                                .on_click(cx.listener(|_this, _, window, cx| {
                                    pick_folder(cx, window, |this, path, window, cx| {
                                        let value = path.display().to_string();
                                        this.state.clone_dir = value.clone();
                                        this.clone_dir_input
                                            .update(cx, |input, cx| input.set_value(value, window, cx));
                                        cx.notify();
                                    });
                                })),
                        ),
                )
                .when(!repo_name.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(p.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(format!("{} {}", tr("Clone destination:"), destination)),
                    )
                })
                .child(dialog_footer(cx, tr("Clone"))),
        )
        .into_any_element()
}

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
                .on_click(cx.listener(move |this, _, _, _cx| {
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

fn render_workspace(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    p: &Palette,
    viewport_width: f32,
) -> AnyElement {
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
            if app.state.bisect_active {
                tools.push(action_btn("tab-log-bisect-good", "Good", "bisect_mark:good", cx).into_any_element());
                tools.push(action_btn("tab-log-bisect-bad", "Bad", "bisect_mark:bad", cx).into_any_element());
                tools.push(action_btn("tab-log-bisect-log", "Bisect Log", "bisect_log", cx).into_any_element());
                tools.push(action_btn("tab-log-bisect-reset", "Reset", "bisect_reset", cx).into_any_element());
            } else {
                tools.push(action_btn("tab-log-bisect", "Bisect", "bisect_start", cx).into_any_element());
            }
        }
        Tab::Blame => {
            tools.push(action_btn("tab-blame-log", tr("History"), "tab:log", cx).into_any_element());
        }
        Tab::Branches => {
            tools.push(action_btn("tab-new-branch", "New Branch", "prompt:new_branch", cx).into_any_element());
            tools.push(action_btn("tab-stack-branch", "New Stack Branch", "stack_new_branch", cx).into_any_element());
            tools.push(action_btn("tab-ff", "Fast-forward", "fast_forward", cx).into_any_element());
        }
        Tab::Tags => {
            tools.push(action_btn("tab-new-tag", "New Tag", "prompt:new_tag", cx).into_any_element());
            let remote = app.state.default_remote();
            tools.push(action_btn("tab-push-tags", "Push Tags", format!("tag_push:{remote}"), cx).into_any_element());
        }
        Tab::Stashes => {
            tools.push(action_btn("tab-stash", "Stash", "prompt:stash", cx).into_any_element());
            tools.push(action_btn("tab-shelve", "Shelve", "shelve", cx).into_any_element());
            tools.push(action_btn("tab-stash-clear", "Clear", "stash_clear", cx).into_any_element());
        }
        Tab::Worktree => {
            tools.push(action_btn("tab-new-wt", "New Worktree", "prompt:worktree_add", cx).into_any_element());
            tools.push(action_btn("tab-wt-prune", "Prune", "worktree_prune", cx).into_any_element());
        }
        Tab::Remotes => {
            tools.push(action_btn("tab-new-remote", "Add Remote", "prompt:remote_add", cx).into_any_element());
        }
        Tab::Submodules => {
            tools.push(action_btn("tab-add-sm", "Add Submodule", "submodule_add", cx).into_any_element());
        }
        Tab::Lfs => {
            let refresh = action_btn("tab-lfs-refresh", "Refresh", "lfs_refresh", cx).into_any_element();
            tools.push(refresh);
            tools.push(action_btn("tab-lfs-pull", "Pull", "lfs_pull", cx).into_any_element());
            tools.push(action_btn("tab-lfs-fetch", "Fetch", "lfs_fetch", cx).into_any_element());
            tools.push(action_btn("tab-lfs-prune", "Prune", "lfs_prune", cx).into_any_element());
            tools.push(action_btn("tab-lfs-track", "Track Pattern", "lfs_track", cx).into_any_element());
            tools.push(action_btn("tab-lfs-install", "Install", "lfs_install", cx).into_any_element());
        }
        Tab::LocalHistory => {
            tools.push(action_btn("tab-lh-refresh", "Refresh", "lh_refresh", cx).into_any_element());
            tools.push(action_btn("tab-lh-record", tr("Snapshot"), "local_history_record", cx).into_any_element());
            tools.push(action_btn("tab-lh-restore", tr("Restore"), "local_history_restore", cx).into_any_element());
            tools.push(action_btn("tab-lh-clear", tr("Clear"), "lh_clear", cx).into_any_element());
        }
        _ => {}
    }
    let subtitle = match tab {
        Tab::Commit => trf("{} changed files", &[("{}", &app.state.changes.len().to_string())]),
        Tab::Log => trf("{} commits", &[("{}", &app.state.commits.len().to_string())]),
        Tab::Blame => trf("{} lines", &[("{}", &app.state.blame.len().to_string())]),
        Tab::Branches => trf("{} branches", &[("{}", &app.state.branches.len().to_string())]),
        Tab::Lfs => trf("{} LFS files", &[("{}", &app.state.lfs.as_ref().map(|s| s.files.len()).unwrap_or(0).to_string())]),
        Tab::LocalHistory => trf("{} files", &[("{}", &app.state.local_history_paths.len().to_string())]),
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
        Tab::Commit => render_commit_page(app, cx, p, viewport_width),
        Tab::Log => render_log_page(app, cx, p),
        Tab::Blame => render_blame_page(app, cx, p),
        Tab::Branches => render_sidebar_group_page(app, cx, "branches", p),
        Tab::Stashes => render_sidebar_group_page(app, cx, "stashes", p),
        Tab::Tags => render_sidebar_group_page(app, cx, "tags", p),
        Tab::Worktree => render_list_page(app, cx, "worktrees", p),
        Tab::Remotes => render_list_page(app, cx, "remotes", p),
        Tab::Submodules => render_list_page(app, cx, "submodules", p),
        Tab::PullRequests => render_prs_page(app, cx, p),
        Tab::Lfs => render_lfs_page(app, cx, p),
        Tab::LocalHistory => render_local_history_page(app, cx, p),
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

fn commit_message_pane(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_2()
        .p_3()
        .border_t_1()
        .border_color(p.border_soft)
        .min_w_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_1()
                .min_w_0()
                .overflow_hidden()
                .child(div().flex_shrink_0().text_size(px(10.)).text_color(p.muted).child(tr("COMMIT MESSAGE")))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .flex_wrap()
                        .gap_1()
                        .min_w_0()
                        .child(
                            Button::new("msg-amend")
                                .label(tr("Amend commit"))
                                .ghost()
                                .h(px(22.))
                                .px_1()
                                .text_xs()
                                .flex_shrink_0()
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
                                .flex_shrink_0()
                                .text_color(if app.state.settings.sign_off { p.accent } else { p.muted })
                                .on_click(cx.listener(|this, _, _, _| this.state.action("toggle:sign_off"))),
                        )
                        .child(
                            Button::new("msg-ai-generate")
                                .label(if app.state.ai_busy { tr("Generating…") } else { tr("Generate with AI") })
                                .icon(IconName::WandSparkles)
                                .ghost()
                                .h(px(22.))
                                .px_1()
                                .text_xs()
                                .flex_shrink_0()
                                .text_color(if app.state.ai_busy { p.faint } else { p.accent })
                                .tooltip(tr("Generate commit message from staged diff (local offline by default)"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.action("commit_generate_message");
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("msg-template")
                                .label(tr("Template"))
                                .ghost()
                                .h(px(22.))
                                .px_1()
                                .text_xs()
                                .flex_shrink_0()
                                .text_color(p.muted)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.action("commit_apply_template");
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("msg-history")
                                .icon(crate::icon_art::Glyph::History.icon(13.))
                                .ghost()
                                .compact()
                                .w(px(24.))
                                .h(px(24.))
                                .flex_shrink_0()
                                .tooltip(tr("Commit message history"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.action("commit_show_history");
                                    cx.notify();
                                })),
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
        ).into_any_element()
}


fn render_commit_page(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    p: &Palette,
    viewport_width: f32,
) -> AnyElement {
    // Narrow windows have less room for the two-pane workbench: keep the
    // commit actions inside the left column and hide secondary diff actions
    // instead of letting their labels collapse into a vertical glyph strip.
    let compact = viewport_width < 900.;
    let ultra_compact = viewport_width < 720.;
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

    let message_pane = commit_message_pane(app, cx, p);

    let list_header = div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_3()
        .border_b_1()
        .border_color(p.border_soft)
        .min_w_0()
        .overflow_hidden()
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
        .w(if ultra_compact { px(300.) } else if compact { px(340.) } else { px(380.) })
        .h_full()
        .flex_shrink_0()
        .min_w_0()
        .overflow_hidden()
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
        .min_w_0()
        .overflow_hidden()
        .child(icon(IconName::FileDiff, 14.).flex_shrink_0().text_color(p.muted))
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
        .when(!compact, |d| {
            d.child(
                Button::new("diff-prev")
                    .icon(icon(IconName::ChevronUp, 13.))
                    .ghost()
                    .compact()
                    .w(px(24.))
                    .h(px(24.))
                    .flex_shrink_0()
                    .tooltip(tr("Previous Change"))
                    .on_click(cx.listener(|this, _, _, _| this.state.cycle_selection(-1))),
            )
            .child(
                Button::new("diff-next")
                    .icon(icon(IconName::ChevronDown, 13.))
                    .ghost()
                    .compact()
                    .w(px(24.))
                    .h(px(24.))
                    .flex_shrink_0()
                    .tooltip(tr("Next Change"))
                    .on_click(cx.listener(|this, _, _, _| this.state.cycle_selection(1))),
            )
            .when_some(app.state.selected_change.clone(), |d, c| {
                let follow = format!("follow_history:{}", c.path);
                let blame = format!("blame:{}", c.path);
                let editor = format!("open_editor:{}", c.path);
                let local_history = format!("change_local_history:{}", c.path);
                d.child(
                    Button::new("diff-editor")
                        .icon(icon(IconName::FileCode, 13.))
                        .ghost()
                        .compact()
                        .w(px(24.))
                        .h(px(24.))
                        .flex_shrink_0()
                        .tooltip(tr("Open in Editor"))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.state.action(&editor)
                        })),
                )
                .child(
                    Button::new("diff-follow")
                        .icon(icon(IconName::ScrollText, 13.))
                        .ghost()
                        .compact()
                        .w(px(24.))
                        .h(px(24.))
                        .flex_shrink_0()
                        .tooltip(tr("Follow history"))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.state.action(&follow)
                        })),
                )
                .child(
                    Button::new("diff-blame")
                        .icon(icon(IconName::UserRound, 13.))
                        .ghost()
                        .compact()
                        .w(px(24.))
                        .h(px(24.))
                        .flex_shrink_0()
                        .tooltip(tr("Blame"))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.state.action(&blame)
                        })),
                )
                .child(
                    Button::new("diff-local-history")
                        .icon(icon(IconName::Archive, 13.))
                        .ghost()
                        .compact()
                        .w(px(24.))
                        .h(px(24.))
                        .flex_shrink_0()
                        .tooltip(tr("Local History"))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.state.action(&local_history)
                        })),
                )
            })
        })
        .when(
            app.state.diff_actions_available() && !app.state.diff_sel.is_empty(),
            |d| {
                let n = app.state.diff_sel.len().to_string();
                let mut d = d.child(
                    Button::new("diff-sel-clear")
                        .icon(icon(IconName::X, 12.))
                        .ghost()
                        .compact()
                        .w(px(22.))
                        .h(px(22.))
                        .flex_shrink_0()
                        .on_click(cx.listener(|this, _, _, _| {
                            this.state.action("diff_sel_clear")
                        })),
                );
                if app.state.diff_staged_view() {
                    d = d.child(
                        Button::new("diff-sel-unstage")
                            .label(trf("Unstage {n} lines", &[("n", n.as_str())]))
                            .ghost()
                            .h(px(26.))
                            .px_2()
                            .text_xs()
                            .flex_shrink_0()
                            .on_click(cx.listener(|this, _, _, _| {
                                this.state.action("diff_sel_unstage")
                            })),
                    );
                } else {
                    d = d.child(
                        Button::new("diff-sel-stage")
                            .label(trf("Stage {n} lines", &[("n", n.as_str())]))
                            .ghost()
                            .h(px(26.))
                            .px_2()
                            .text_xs()
                            .flex_shrink_0()
                            .on_click(cx.listener(|this, _, _, _| {
                                this.state.action("diff_sel_stage")
                            })),
                    );
                    d = d.child(
                        Button::new("diff-sel-discard")
                            .label(trf("Discard {n} lines", &[("n", n.as_str())]))
                            .ghost()
                            .h(px(26.))
                            .px_2()
                            .text_xs()
                            .text_color(p.danger)
                            .flex_shrink_0()
                            .on_click(cx.listener(|this, _, _, _| {
                                this.state.action("diff_sel_discard")
                            })),
                    );
                }
                d
            },
        )
        .when(
            !(app.state.diff_actions_available() && !app.state.diff_sel.is_empty()),
            |d| {
                d.child(
                    Button::new("diff-stage")
                        .icon(icon(IconName::CirclePlus, 13.))
                        .ghost()
                        .compact()
                        .w(px(24.))
                        .h(px(24.))
                        .flex_shrink_0()
                        .tooltip(tr("Stage"))
                        .on_click(cx.listener(|this, _, _, _| this.state.action("stage"))),
                )
                .child(
                    Button::new("diff-unstage")
                        .icon(icon(IconName::CircleMinus, 13.))
                        .ghost()
                        .compact()
                        .w(px(24.))
                        .h(px(24.))
                        .flex_shrink_0()
                        .tooltip(tr("Unstage"))
                        .on_click(cx.listener(|this, _, _, _| this.state.action("unstage"))),
                )
            },
        );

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
                .overflow_hidden()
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
        .on_mouse_down(MouseButton::Right, cx.listener({
            let path = c.path.clone();
            move |this, event: &MouseDownEvent, _, cx| {
                this.state.show_change_menu(path.clone(), event.position, cx);
            }
        }))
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

/// IDEA-style continuous commit rails: every lane runs unbroken from the top
/// edge of a row to the bottom edge, and parent links curve out of the commit
/// dot into the lane that holds the next commit.
fn render_commit_graph(
    row: &gitloom_core::graph::GraphRow,
    lanes: usize,
    p: &Palette,
) -> AnyElement {
    use gpui_kit::gpui::{canvas, fill, point, Window};

    let lanes = lanes.max(1);
    let row = row.clone();
    let panel = p.panel;
    canvas(|_, _, _| {}, move |bounds, (), window, _| {
        let own = row.pos.min(lanes.saturating_sub(1));
        let x = |lane: usize| 9. + lane as f32 * 16.;
        let top = bounds.top();
        let bottom = bounds.bottom();
        let mid = bounds.top() + px(26.);
        let color = |lane: usize| graph_lane_color(lane);
        let quad = |window: &mut Window, left, y, w, h, c: gpui_kit::gpui::Background| {
            window.paint_quad(fill(gpui_kit::gpui::Bounds {
                origin: point(bounds.left() + left, y),
                size: gpui_kit::gpui::size(w, h),
            }, c));
        };

        // Straight pass-through rails: lane has a line coming in from above and
        // still carries a line below this row. No artificial gaps at row edges.
        for lane in 0..lanes {
            let incoming = row.lanes_in.get(lane).copied().flatten().is_some();
            let outgoing = row.lanes_below.get(lane).copied().flatten().is_some();
            if incoming && outgoing {
                quad(window, px(x(lane) - 1.2), top, px(2.4), bottom - top, color(lane).into());
            } else if incoming {
                // The rail terminates at this row (root commit or last commit
                // of a branch inside the loaded window).
                let end = if lane == own { mid } else { bottom };
                quad(window, px(x(lane) - 1.2), top, px(2.4), end - top, color(lane).into());
            }
        }

        // Commit -> parent edges as crisp elbows: horizontal at the dot, then
        // vertical down the destination lane to the bottom edge of the row.
        let mut used: Vec<usize> = Vec::new();
        for &parent in &row.parent_lanes {
            if parent >= lanes || used.contains(&parent) {
                continue;
            }
            used.push(parent);
            let sx = bounds.left() + px(x(own));
            let ex = bounds.left() + px(x(parent));
            if parent == own {
                quad(window, px(x(own) - 1.2), mid, px(2.4), bottom - mid, color(own).into());
            } else {
                let left = sx.min(ex) - bounds.left();
                let width = (ex - sx).abs() + px(2.4);
                quad(window, left - px(1.2), mid - px(1.2), width, px(2.4), color(parent).into());
                quad(window, px(x(parent) - 1.2), mid, px(2.4), bottom - mid, color(parent).into());
            }
        }

        // Node: square on merge commits, circle elsewhere. A surface mask keeps
        // the node crisp where several lanes cross.
        let merge = row.parent_lanes.len() > 1;
        let r: f32 = if merge || row.parent_lanes.is_empty() { 4.6 } else { 4.0 };
        let cx = x(own);
        let d = r * 2.;
        quad(window, px(cx - r - 1.5), mid - px(r + 1.5), px(d + 3.), px(d + 3.), panel.into());
        if merge {
            quad(window, px(cx - r), mid - px(r), px(d), px(d), color(own).into());
        } else {
            // Three overlapping plain quads approximate a round node.
            quad(window, px(cx - r), mid - px(r * 0.55), px(d), px(r * 1.1), color(own).into());
            quad(window, px(cx - r * 0.55), mid - px(r), px(r * 1.1), px(d), color(own).into());
            quad(window, px(cx - r * 0.78), mid - px(r * 0.78), px(r * 1.56), px(r * 1.56), color(own).into());
        }
    })
    .flex_shrink_0()
    .w(px(9. * 2. + 16. * (lanes - 1) as f32))
    .h_full()
    .into_any_element()
}

/// Shorten full object ids for the comparison header; refs keep their names.
fn short_revision(rev: &str) -> &str {
    if rev.len() > 10 && rev.bytes().all(|b| b.is_ascii_hexdigit()) {
        &rev[..10]
    } else {
        rev
    }
}

fn render_log_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let selected = app.state.selected_commit.as_ref().map(|c| c.hash.clone());
    let visible = &app.state.commits[..];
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
        let sel = selected.as_deref() == Some(c.hash.as_str())
            || app
                .state
                .compare_selection
                .iter()
                .any(|marked| marked.hash == c.hash);
        let cc = c.clone();
        let hash = c.hash.clone();
        let graph_cell = render_commit_graph(&graph[row_index], graph_lanes, p);
        rows.push(
            div()
                .id(format!("commit-row-{hash}"))
                .cursor_pointer()
                .w_full()
                .h(px(52.))
                .rounded_md()
                .flex()
                .items_center()
                .when(sel, |b| b.bg(p.selection))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, _| {
                    this.state.select_commit_with_modifiers(cc.clone(), event.modifiers().control)
                }))
                .child(graph_cell)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .h_full()
                        .justify_center()
                        .min_w_0()
                        .gap(px(1.))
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
                                .pl(px(9. * 2. + 16. * (graph_lanes - 1) as f32 + 8.))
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
    // Never let a capped history look complete: say how many are on screen and
    // offer to fetch the next page when the last query hit the limit.
    if app.state.log_has_more && !app.state.follow_path.is_some() {
        rows.push(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .py_2()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(trf("Showing the latest {n} commits", &[("n", &app.state.commits.len().to_string())]))
                .child(action_btn("log-load-more", "Load more commits", "log_more", cx))
                .into_any_element(),
        );
    } else if app.state.commits.len() >= app.state.log_limit && !app.state.follow_path.is_some() {
        rows.push(
            div()
                .flex()
                .items_center()
                .justify_center()
                .py_2()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(trf("Showing the latest {n} commits", &[("n", &app.state.commits.len().to_string())]))
                .into_any_element(),
        );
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
    } else if !app.state.log_query_text().is_empty() {
        filter_bar.push(
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(28.))
                .px_3()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(trf("Filter: {}", &[("{}", &app.state.log_query_text())]))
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
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(p.border_soft)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(10.))
                        .text_color(p.muted)
                        .child(if app.state.compare_selection.len() == 2 {
                            tr("Two commits selected — compare their changes")
                        } else {
                            tr("Ctrl-click another commit to compare")
                        }),
                )
                .child(if app.state.compare_selection.len() == 2 {
                    action_btn("compare-marked", "Compare selected", "compare_marked", cx)
                } else {
                    action_btn("compare-revisions", "Compare revisions…", "compare", cx)
                })
                .child(action_btn("show-reflog", "Show Reflog…", "show_reflog", cx)),
        )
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

    let detail: AnyElement = if let Some(compare) = &app.state.compare {
        let mut files: Vec<AnyElement> = Vec::new();
        for fc in &compare.files {
            let path = fc.path.clone();
            let old_path = fc.old_path.clone();
            let status = fc.status;
            let selected = compare.selected.as_deref() == Some(path.as_str());
            let click_path = path.clone();
            files.push(
                Button::new(format!("compare-file-{path}"))
                    .ghost()
                    .w_full()
                    .h(px(26.))
                    .px_2()
                    .justify_start()
                    .when(selected, |b| b.bg(p.selection))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.state.select_compare_file(
                            click_path.clone(),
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
                            .child(div().text_size(px(11.)).text_color(p.fg).truncate().child(path)),
                    )
                    .into_any_element(),
            );
        }
        if files.is_empty() && !compare.loading {
            files.push(
                div()
                    .px_3()
                    .py_2()
                    .text_size(px(11.))
                    .text_color(p.muted)
                    .child(tr("No files changed between these revisions"))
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
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .p_3()
                    .bg(p.panel)
                    .border_b_1()
                    .border_color(p.border_soft)
                    .child(icon(IconName::FileDiff, 14.).text_color(p.accent))
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child(tr("Compare revisions")))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(Theme::global(cx).mono_font_family.clone())
                            .text_size(px(10.))
                            .text_color(p.muted)
                            .truncate()
                            .child(format!(
                                "{} → {}",
                                short_revision(&compare.from),
                                short_revision(&compare.to)
                            )),
                    )
                    .child(action_btn("compare-again", "Change revisions…", "compare", cx))
                    .child(action_btn("compare-close", "Close comparison", "compare_close", cx)),
            )
            .child(if compare.loading {
                div().px_3().py_2().text_size(px(11.)).text_color(p.muted).child(tr("Loading changed files…")).into_any_element()
            } else {
                div()
                    .text_size(px(10.))
                    .text_color(p.muted)
                    .px_3()
                    .pt_2()
                    .child(trf("{n} changed files", &[("n", &compare.files.len().to_string())]))
                    .into_any_element()
            })
            .child(
                div()
                    .id("compare-files-scroll")
                    .h(px(130.))
                    .overflow_y_scroll()
                    .border_b_1()
                    .border_color(p.border_soft)
                    .child(div().flex().flex_col().p_1().children(files)),
            )
            .child(render_diff(app, cx, p))
            .into_any_element()
    } else {
        match &app.state.selected_commit {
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
                let is_selected = app.state.selected_commit_file.as_deref() == Some(path.as_str());
                files.push(
                    Button::new(format!("cf-{hash}-{path}"))
                        .ghost()
                        .w_full()
                        .h(px(26.))
                        .px_2()
                        .justify_start()
                        .when(is_selected, |b| b.bg(p.selection))
                        .on_click(cx.listener(move |this, _, _, _cx| {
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
        }
    };
    div().flex().flex_1().min_w_0().min_h_0().child(left).child(detail).into_any_element()
}

fn render_blame_page(app: &GitLoomApp, _cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mono = Theme::global(_cx).mono_font_family.clone();
    let rev_label = app
        .state
        .blame_rev
        .clone()
        .unwrap_or_else(|| tr("Working tree"));
    let ignore_label = match &app.state.blame_ignore_revs {
        Some(file) => trf("Ignored revisions: {}", &[("{}", file.as_str())]),
        None => tr("Ignore revisions file…"),
    };
    let controls = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_1()
        .mt_1()
        .child(action_btn(
            "blame-ignore-ws",
            format!(
                "{} {}",
                if app.state.blame_ignore_ws { "✓" } else { "○" },
                tr("Ignore whitespace")
            ),
            "toggle:blame_ignore_ws",
            _cx,
        ))
        .child(action_btn(
            "blame-ignore-revs",
            ignore_label,
            "prompt:blame_ignore_revs",
            _cx,
        ))
        .when(app.state.blame_ignore_revs.is_some(), |d| {
            d.child(action_btn(
                "blame-ignore-revs-clear",
                tr("Clear"),
                "blame_clear_ignore_revs",
                _cx,
            ))
        })
        .child(action_btn(
            "blame-revision",
            trf("Revision: {}", &[("{}", rev_label.as_str())]),
            "prompt:blame_rev",
            _cx,
        ))
        .when(app.state.blame_rev.is_some(), |d| {
            d.child(action_btn(
                "blame-worktree",
                tr("Working tree"),
                "blame_worktree",
                _cx,
            ))
        })
        .child(action_btn(
            "blame-previous",
            tr("Previous revision"),
            "blame_prev",
            _cx,
        ));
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
        )
        .child(controls);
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
                        .on_click(cx.listener(move |this, _, _, _cx| {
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

/// IDEA-style dialog offering recently used commit messages (newest first);
/// picking one refills the commit message textarea.
fn render_msg_history_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let overlay = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Hsla { a: 0.56, ..p.bg })
        .occlude();
    let mut rows: Vec<AnyElement> = Vec::new();
    if app.state.msg_history.is_empty() {
        rows.push(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr("No commit messages recorded yet"))
                .into_any_element(),
        );
    }
    for (idx, msg) in app.state.msg_history.iter().enumerate() {
        let mut lines = msg.lines();
        let subject = lines.next().unwrap_or("").trim().to_string();
        rows.push(
            div()
                .flex()
                .items_center()
                .min_w_0()
                .child(
                    Button::new(format!("msg-history-{idx}"))
                        .label(if subject.is_empty() { tr("(no subject)") } else { subject })
                        .ghost()
                        .w_full()
                        .h(px(26.))
                        .px_2()
                        .text_xs()
                        .truncate()
                        .tooltip(tr(msg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("msg_history_pick:{idx}"));
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );
    }
    overlay
        .child(
            div()
                .w(px(560.))
                .max_h(px(480.))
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
                                .child(tr("Commit message history")),
                        )
                        .child(
                            Button::new("msg-history-x")
                                .icon(icon(IconName::X, 14.))
                                .ghost()
                                .compact()
                                .w(px(26.))
                                .h(px(26.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.state.action("msg_history_close");
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child(tr("Pick a message to reuse it. Newest first.")),
                )
                .child(
                    div()
                        .id("msg-history-scroll")
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .max_h(px(340.))
                        .overflow_y_scroll()
                        .children(rows),
                ),
        )
        .into_any_element()
}

fn render_reflog_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let overlay = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Hsla { a: 0.56, ..p.bg })
        .occlude();
    let mut rows: Vec<AnyElement> = Vec::new();
    if app.state.reflog.is_empty() {
        rows.push(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr(if app.state.reflog_loading {
                    "Loading reflog…"
                } else {
                    "No reflog entries"
                }))
                .into_any_element(),
        );
    }
    for (idx, entry) in app.state.reflog.iter().enumerate() {
        rows.push(
            div()
                .flex()
                .items_center()
                .gap_1()
                .min_w_0()
                .child(
                    Button::new(format!("reflog-{idx}"))
                        .label(format!(
                            "{}  {}  {}",
                            entry.selector,
                            entry.short(),
                            entry.subject
                        ))
                        .ghost()
                        .flex_1()
                        .justify_start()
                        .h(px(26.))
                        .px_2()
                        .text_xs()
                        .truncate()
                        .tooltip(format!(
                            "{}  {}",
                            entry.hash,
                            format_log_date(entry.time)
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("reflog_pick:{idx}"));
                            cx.notify();
                        })),
                )
                .child(
                    Button::new(format!("reflog-reset-{idx}"))
                        .label(tr("Reset…"))
                        .ghost()
                        .h(px(26.))
                        .px_2()
                        .text_xs()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("reflog_reset:{idx}"));
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );
    }
    overlay
        .child(
            div()
                .w(px(640.))
                .max_h(px(520.))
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
                                .child(tr("Reflog")),
                        )
                        .child(
                            Button::new("reflog-x")
                                .icon(icon(IconName::X, 14.))
                                .ghost()
                                .compact()
                                .w(px(26.))
                                .h(px(26.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.state.action("reflog_close");
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child(tr(
                            "Recent HEAD movements. Pick an entry to open its commit, or reset the branch to it.",
                        )),
                )
                .child(
                    div()
                        .id("reflog-scroll")
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .max_h(px(380.))
                        .overflow_y_scroll()
                        .children(rows),
                ),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Push / Pull / Merge options dialogs
// ---------------------------------------------------------------------------

fn option_toggle(
    id: String,
    label: &'static str,
    checked: bool,
    action: &'static str,
    cx: &Context<GitLoomApp>,
) -> AnyElement {
    Button::new(id)
        .label(format!("{} {}", if checked { "✓" } else { "○" }, tr(label)))
        .ghost()
        .h(px(26.))
        .px_2()
        .text_xs()
        .on_click(cx.listener(move |this, _, _, _| this.state.action(&format!("toggle:{action}"))))
        .into_any_element()
}

// Dialog frames pass optional extras, footer wiring and context in one call —
// splitting them would add more setters than the argument count saves.
#[allow(clippy::too_many_arguments)]
fn options_dialog_frame(
    id: &'static str,
    title: String,
    content: Vec<AnyElement>,
    cancel_action: &'static str,
    ok_label: &'static str,
    ok_action: &'static str,
    p: &Palette,
    cx: &Context<GitLoomApp>,
) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Hsla { a: 0.56, ..p.bg })
        .occlude()
        .child(
            div()
                .w(px(440.))
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.raised)
                .shadow_lg()
                .p_5()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title))
                .children(content)
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .child(
                            Button::new(format!("{id}-cancel"))
                                .label(tr("Cancel"))
                                .ghost()
                                .h(px(28.))
                                .px_3()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| this.state.action(cancel_action))),
                        )
                        .child(
                            Button::new(format!("{id}-ok"))
                                .label(tr(ok_label))
                                .primary()
                                .h(px(28.))
                                .px_4()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| this.state.action(ok_action))),
                        ),
                ),
        )
        .into_any_element()
}

fn render_push_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut content: Vec<AnyElement> = Vec::new();
    content.push(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(format!(
                "{}: {}",
                tr("Branch"),
                app.state.status.branch.clone().unwrap_or_default()
            ))
            .into_any_element(),
    );
    let mut remote_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .child(div().text_size(px(11.)).text_color(p.muted).child(tr("Remote")));
    if app.state.remotes.is_empty() {
        remote_row = remote_row.child(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr("No remotes configured")),
        );
    }
    for remote in &app.state.remotes {
        let name = remote.name.clone();
        remote_row = remote_row.child(
            Button::new(format!("push-remote-{name}"))
                .label(name.clone())
                .ghost()
                .when(app.state.push_remote == name, |b| b.primary())
                .h(px(26.))
                .px_2()
                .text_xs()
                .on_click(cx.listener(move |this, _, _, _| {
                    this.state.action(&format!("push_remote_pick:{name}"));
                })),
        );
    }
    content.push(remote_row.into_any_element());
    for (id, label, action, checked) in [
        ("push-set-upstream", "Set Upstream", "push_set_upstream", app.state.push_set_upstream),
        ("push-force-lease", "Force with lease (--force-with-lease)", "push_force_lease", app.state.push_force_lease),
        ("push-dry-run", "Dry run (--dry-run)", "push_dry_run", app.state.push_dry_run),
        ("push-tags", "Push tags (--tags)", "push_tags", app.state.push_tags),
    ] {
        content.push(option_toggle(id.to_string(), label, checked, action, cx));
    }
    content.push(
        Button::new("push-select-commits")
            .label(tr("Choose Commits…"))
            .ghost()
            .h(px(26.))
            .px_2()
            .text_xs()
            .on_click(cx.listener(move |this, _, _, _| this.state.action("push_select_commits")))
            .into_any_element(),
    );
    content.push(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(tr(
                "The current branch is pushed to the selected remote. Dry run only reports what would happen.",
            ))
            .into_any_element(),
    );
    options_dialog_frame(
        "push-options",
        tr("Push Options…").to_string(),
        content,
        "push_options_cancel",
        "Push",
        "push_options_confirm",
        p,
        cx,
    )
}

fn render_pull_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut content: Vec<AnyElement> = Vec::new();
    for (id, label, action, checked) in [
        ("pull-rebase-opt", "Rebase (--rebase)", "pull_rebase_opt", app.state.pull_rebase_opt),
        ("pull-autostash", "Autostash (--autostash)", "pull_autostash", app.state.pull_autostash),
        ("pull-ff-only", "Fast-forward only (--ff-only)", "pull_ff_only", app.state.pull_ff_only),
    ] {
        content.push(option_toggle(id.to_string(), label, checked, action, cx));
    }
    content.push(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(tr("Pull integrates the upstream branch into the current branch."))
            .into_any_element(),
    );
    options_dialog_frame(
        "pull-options",
        tr("Pull Options…").to_string(),
        content,
        "pull_options_cancel",
        "Pull",
        "pull_options_confirm",
        p,
        cx,
    )
}

fn render_merge_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let Some(branch) = app.state.merge_dialog.clone() else {
        return div().into_any_element();
    };
    let mut content: Vec<AnyElement> = Vec::new();
    content.push(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(format!("{} → {}", branch, app.state.status.branch.clone().unwrap_or_default()))
            .into_any_element(),
    );
    for (id, label, action, checked) in [
        ("merge-ff-only", "Fast-forward only (--ff-only)", "merge_ff_only", app.state.merge_ff_only),
        ("merge-no-ff", "No fast-forward (--no-ff)", "merge_no_ff", app.state.merge_no_ff),
        ("merge-squash", "Squash (--squash)", "merge_squash", app.state.merge_squash),
        ("merge-no-commit-opt", "No commit (--no-commit)", "merge_no_commit_opt", app.state.merge_no_commit_opt),
    ] {
        content.push(option_toggle(id.to_string(), label, checked, action, cx));
    }
    let strategy_label = if app.state.merge_strategy.is_empty() {
        tr("(default)").to_string()
    } else {
        app.state.merge_strategy.clone()
    };
    let strategy_option_label = if app.state.merge_strategy_option.is_empty() {
        tr("(none)").to_string()
    } else {
        app.state.merge_strategy_option.clone()
    };
    for (id, row_label, value_label, action) in [
        ("merge-strategy", "Merge strategy (-s)", strategy_label, "merge_cycle_strategy"),
        ("merge-strategy-option", "Merge strategy option (-X)", strategy_option_label, "merge_cycle_strategy_option"),
    ] {
        content.push(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().text_xs().text_color(p.muted).min_w_0().child(tr(row_label)))
                .child(div().flex_1())
                .child(
                    Button::new(id)
                        .label(value_label)
                        .ghost()
                        .h(px(26.))
                        .px_2()
                        .text_xs()
                        .on_click(cx.listener(move |this, _, _, _| this.state.action(action))),
                )
                .into_any_element(),
        );
    }
    content.push(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(tr("Merge the chosen branch into the current branch."))
            .into_any_element(),
    );
    options_dialog_frame(
        "merge-options",
        format!("{} — {}", tr("Merge Options"), branch),
        content,
        "merge_options_cancel",
        "Merge",
        "merge_options_confirm",
        p,
        cx,
    )
}

fn render_push_commits_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let branch = app.state.status.branch.clone().unwrap_or_default();
    let remote = app
        .state
        .push_upto
        .as_ref()
        .map(|(_, r, _)| r.clone())
        .unwrap_or_default();
    let total = app.state.push_commits.len();
    let take = if total == 0 { 0 } else { app.state.push_commits_take.clamp(1, total) };
    let pushing = if total == 0 { 0 } else { total - (take - 1) };
    let mut body: Vec<AnyElement> = Vec::new();
    body.push(
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(p.muted)
                    .min_w_0()
                    .truncate()
                    .child(format!("{} → {}/{}", branch, remote, branch)),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(p.muted)
                    .flex_shrink_0()
                    .child(trf(
                        "Pushing {count} of {total} commits",
                        &[("count", &pushing.to_string()), ("total", &total.to_string())],
                    )),
            )
            .into_any_element(),
    );
    let mut rows: Vec<AnyElement> = Vec::new();
    if app.state.push_commits_loading {
        rows.push(
            div()
                .p_4()
                .text_sm()
                .text_color(p.muted)
                .child(tr("Loading unpushed commits…"))
                .into_any_element(),
        );
    } else if total == 0 {
        rows.push(
            div()
                .p_4()
                .text_sm()
                .text_color(p.muted)
                .child(tr("No unpushed commits"))
                .into_any_element(),
        );
    } else {
        // Newest first: index 0 is HEAD. Commits at/after the marker are
        // pushed; commits before it (newer than the marker) stay local.
        for (i, commit) in app.state.push_commits.iter().enumerate() {
            let n = i + 1;
            let marker = i + 1 == take;
            let included = i + 1 >= take;
            let label = format!(
                "{} {} {}",
                if included { "✓" } else { "○" },
                commit.short_hash(),
                commit.subject
            );
            let hint = if marker {
                tr("Push up to here").to_string()
            } else if !included {
                tr("Kept local").to_string()
            } else {
                String::new()
            };
            rows.push(
                div()
                    .id(format!("push-commit-row-{i}"))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .h(px(28.))
                    .rounded_md()
                    .when(marker, |d| d.bg(p.bg))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_size(px(12.))
                            .when(!included, |d| d.text_color(p.faint))
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.))
                            .text_color(if marker { p.accent } else { p.faint })
                            .child(hint),
                    )
                    .on_mouse_down(
                        gpui_kit::gpui::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("push_take:{n}"));
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
            );
        }
    }
    body.push(
        div()
            .id("push-commits-list")
            .max_h(px(320.))
            .overflow_y_scroll()
            .border_1()
            .border_color(p.border_soft)
            .rounded_md()
            .child(div().flex().flex_col().p_1().children(rows))
            .into_any_element(),
    );
    body.push(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(tr(
                "Click a commit to push everything up to it; newer commits stay local.",
            ))
            .into_any_element(),
    );
    let ready = !app.state.push_commits_loading && total > 0;
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Hsla { a: 0.56, ..p.bg })
        .occlude()
        .child(
            div()
                .w(px(560.))
                .max_w_full()
                .max_h_full()
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.raised)
                .shadow_lg()
                .p_5()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Push Commits")),
                )
                .children(body)
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .child(
                            Button::new("push-commits-all")
                                .label(tr("All"))
                                .ghost()
                                .h(px(28.))
                                .px_3()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.state.action("push_commits_all");
                                })),
                        )
                        .child(
                            Button::new("push-commits-cancel")
                                .label(tr("Cancel"))
                                .ghost()
                                .h(px(28.))
                                .px_3()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.state.action("push_commits_cancel");
                                })),
                        )
                        .child(if ready {
                            Button::new("push-commits-ok")
                                .label(tr("Push"))
                                .primary()
                                .h(px(28.))
                                .px_4()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.state.action("push_commits_confirm");
                                }))
                                .into_any_element()
                        } else {
                            Button::new("push-commits-ok-disabled")
                                .label(tr("Push"))
                                .ghost()
                                .h(px(28.))
                                .px_4()
                                .text_xs()
                                .text_color(p.faint)
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element()
}

fn render_local_history_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    fn human_bytes(n: u64) -> String {
        if n < 1024 { format!("{n} B") }
        else if n < 1024 * 1024 { format!("{:.1} KB", n as f64 / 1024.) }
        else { format!("{:.1} MB", n as f64 / (1024. * 1024.)) }
    }
    // Entry ids are unix-nanosecond timestamps from the local history store.
    let entry_time = |id: &str| id.parse::<i64>().map(|n| n / 1_000_000_000).unwrap_or(0);
    let mut entries: Vec<AnyElement> = Vec::new();
    if app.state.local_history_entries.is_empty() {
        entries.push(
            div()
                .p_3()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(tr("No local history for this file yet"))
                .into_any_element(),
        );
    } else {
        for (i, e) in app.state.local_history_entries.iter().enumerate() {
            let selected = i == app.state.local_history_selected;
            entries.push(
                div()
                    .id(format!("local-history-row-{i}"))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .when(selected, |d| d.bg(p.bg))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_size(px(12.))
                                    .when(!selected, |d| d.text_color(p.muted))
                                    .child(format_log_date(entry_time(&e.id))),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(10.))
                                    .text_color(p.faint)
                                    .child(human_bytes(e.size)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(p.faint)
                            .truncate()
                            .child(e.label.clone()),
                    )
                    .on_mouse_down(
                        gpui_kit::gpui::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("local_history_pick:{i}"));
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
            );
        }
    }
    let preview: AnyElement = if app.state.local_history_preview_loading {
        div()
            .p_3()
            .text_size(px(12.))
            .text_color(p.muted)
            .child(tr("Loading..."))
            .into_any_element()
    } else if app.state.local_history_entries.is_empty() {
        div()
            .p_3()
            .text_size(px(12.))
            .text_color(p.faint)
            .child(tr("Preview"))
            .into_any_element()
    } else if app.state.local_history_preview.is_empty() {
        div()
            .p_3()
            .text_size(px(12.))
            .text_color(p.muted)
            .child(tr("Identical to the current file"))
            .into_any_element()
    } else {
        let mono = Theme::global(cx).mono_font_family.clone();
        let lines: Vec<AnyElement> = app
            .state
            .local_history_preview
            .lines()
            .take(2000)
            .map(|line| {
                let (text, color) = if line.starts_with('+') {
                    (line, p.add_fg)
                } else if line.starts_with('-') {
                    (line, p.del_fg)
                } else {
                    (line, p.muted)
                };
                div()
                    .text_size(px(11.))
                    .font_family(mono.clone())
                    .text_color(color)
                    .whitespace_nowrap()
                    .child(text.to_string())
                    .into_any_element()
            })
            .collect();
        div()
            .id("local-history-preview")
            .max_h(px(360.))
            .overflow_y_scroll()
            .p_2()
            .flex()
            .flex_col()
            .children(lines)
            .into_any_element()
    };
    let can_restore =
        !app.state.local_history_entries.is_empty() && !app.state.local_history_preview_loading;
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Hsla { a: 0.56, ..p.bg })
        .occlude()
        .child(
            div()
                .w(px(720.))
                .max_w_full()
                .max_h_full()
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.raised)
                .shadow_lg()
                .p_5()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Local History")),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .min_w_0()
                        .truncate()
                        .child(app.state.local_history_path.clone()),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .min_h_0()
                        .child(
                            div()
                                .id("local-history-list")
                                .w(px(170.))
                                .flex_shrink_0()
                                .max_h(px(360.))
                                .overflow_y_scroll()
                                .border_1()
                                .border_color(p.border_soft)
                                .rounded_md()
                                .child(div().flex().flex_col().p_1().gap(px(2.)).children(entries)),
                        )
                        .child(
                            div()
                                .id("local-history-diff")
                                .flex_1()
                                .min_w_0()
                                .max_h(px(360.))
                                .overflow_y_scroll()
                                .border_1()
                                .border_color(p.border_soft)
                                .rounded_md()
                                .child(preview),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child(tr(
                            "Snapshots are stored in .git/gitloom and are not committed.",
                        )),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .child(
                            Button::new("local-history-record")
                                .label(tr("Record Snapshot"))
                                .ghost()
                                .h(px(28.))
                                .px_3()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.state.action("local_history_record");
                                })),
                        )
                        .child(
                            Button::new("local-history-cancel")
                                .label(tr("Cancel"))
                                .ghost()
                                .h(px(28.))
                                .px_3()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.state.action("local_history_cancel");
                                })),
                        )
                        .child(if can_restore {
                            Button::new("local-history-restore")
                                .label(tr("Restore"))
                                .primary()
                                .h(px(28.))
                                .px_4()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.state.action("local_history_restore");
                                }))
                                .into_any_element()
                        } else {
                            Button::new("local-history-restore-disabled")
                                .label(tr("Restore"))
                                .ghost()
                                .h(px(28.))
                                .px_4()
                                .text_xs()
                                .text_color(p.faint)
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element()
}

/// Local History panel: every file with snapshots on the left, the focused
/// file's snapshots and diff preview on the right. Shares the dialog state.
fn render_local_history_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    fn human_bytes(n: u64) -> String {
        if n < 1024 { format!("{n} B") }
        else if n < 1024 * 1024 { format!("{:.1} KB", n as f64 / 1024.) }
        else { format!("{:.1} MB", n as f64 / (1024. * 1024.)) }
    }
    let s = &app.state;
    let entry_time = |id: &str| id.parse::<i64>().map(|n| n / 1_000_000_000).unwrap_or(0);
    // --- Left: files that have snapshots ----------------------------------
    let mut files: Vec<AnyElement> = Vec::new();
    if s.local_history_paths_loading {
        files.push(
            div()
                .p_3()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(tr("Loading..."))
                .into_any_element(),
        );
    } else if s.local_history_paths.is_empty() {
        files.push(
            div()
                .p_3()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(tr("No local history yet"))
                .into_any_element(),
        );
    } else {
        for path in s.local_history_paths.iter() {
            let selected = *path == s.local_history_path;
            let path = path.clone();
            files.push(
                div()
                    .id(format!("lh-file-{}", path.replace(['/', '\\', ':'], "-")))
                    .flex()
                    .items_center()
                    .px_2()
                    .py(px(3.))
                    .rounded_md()
                    .when(selected, |d| {
                        d.bg(p.bg).border_l_2().border_color(p.accent)
                    })
                    .when(!selected, |d| d.text_color(p.muted))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_size(px(12.))
                            .child(path.clone()),
                    )
                    .on_mouse_down(
                        gpui_kit::gpui::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("lh_pick:{path}"));
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
            );
        }
    }
    // --- Right top: snapshots of the focused file --------------------------
    let mut entries: Vec<AnyElement> = Vec::new();
    if s.local_history_entries.is_empty() {
        entries.push(
            div()
                .p_3()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(if s.local_history_path.is_empty() {
                    tr("Select a file to see its snapshots")
                } else {
                    tr("No local history for this file yet")
                })
                .into_any_element(),
        );
    } else {
        for (i, e) in s.local_history_entries.iter().enumerate() {
            let selected = i == s.local_history_selected;
            entries.push(
                div()
                    .id(format!("lh-entry-{i}"))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py(px(3.))
                    .rounded_md()
                    .when(selected, |d| d.bg(p.bg).border_l_2().border_color(p.accent))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.))
                            .when(!selected, |d| d.text_color(p.muted))
                            .child(format_log_date(entry_time(&e.id))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(if selected { p.fg } else { p.faint })
                            .child(e.label.clone()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.))
                            .text_color(p.faint)
                            .child(human_bytes(e.size)),
                    )
                    .on_mouse_down(
                        gpui_kit::gpui::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.state.action(&format!("local_history_pick:{i}"));
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
            );
        }
    }
    // --- Right bottom: diff preview against the working file ---------------
    let preview: AnyElement = if s.local_history_preview_loading {
        div()
            .p_3()
            .text_size(px(12.))
            .text_color(p.muted)
            .child(tr("Loading..."))
            .into_any_element()
    } else if s.local_history_entries.is_empty() {
        div().p_3().text_size(px(12.)).text_color(p.faint).child(tr("Preview")).into_any_element()
    } else if s.local_history_preview.is_empty() {
        div()
            .p_3()
            .text_size(px(12.))
            .text_color(p.muted)
            .child(tr("Identical to the current file"))
            .into_any_element()
    } else {
        let mono = Theme::global(cx).mono_font_family.clone();
        let lines: Vec<AnyElement> = s
            .local_history_preview
            .lines()
            .take(4000)
            .map(|line| {
                let (text, color) = if line.starts_with('+') {
                    (line, p.add_fg)
                } else if line.starts_with('-') {
                    (line, p.del_fg)
                } else {
                    (line, p.muted)
                };
                div()
                    .text_size(px(11.))
                    .font_family(mono.clone())
                    .text_color(color)
                    .whitespace_nowrap()
                    .child(text.to_string())
                    .into_any_element()
            })
            .collect();
        div()
            .id("lh-preview")
            .flex()
            .flex_col()
            .p_2()
            .children(lines)
            .into_any_element()
    };
    div()
        .id("lh-page")
        .flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .child(
            div()
                .id("lh-file-list")
                .w(px(260.))
                .flex_shrink_0()
                .h_full()
                .overflow_y_scroll()
                .border_r_1()
                .border_color(p.border_soft)
                .flex()
                .flex_col()
                .p_1()
                .gap(px(2.))
                .children(files),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(
                    div()
                        .id("lh-entry-list")
                        .h(px(150.))
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .border_b_1()
                        .border_color(p.border_soft)
                        .flex()
                        .flex_col()
                        .p_1()
                        .gap(px(2.))
                        .children(entries),
                )
                .child(
                    div()
                        .id("lh-diff")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(preview),
                ),
        )
        .into_any_element()
}

fn render_submodule_update_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut content: Vec<AnyElement> = Vec::new();
    for (id, label, action, checked) in [
        ("sub-update-init", "Init (--init)", "sub_update_init", app.state.sub_update_init),
        ("sub-update-remote", "Remote (--remote)", "sub_update_remote", app.state.sub_update_remote),
        ("sub-update-recursive", "Recursive (--recursive)", "sub_update_recursive", app.state.sub_update_recursive),
        ("sub-update-force", "Force (--force)", "sub_update_force", app.state.sub_update_force),
    ] {
        content.push(option_toggle(id.to_string(), label, checked, action, cx));
    }
    let depth_label = if app.state.sub_update_depth.is_empty() {
        tr("(no limit)").to_string()
    } else {
        app.state.sub_update_depth.clone()
    };
    content.push(
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(div().text_xs().text_color(p.muted).min_w_0().child(tr("Depth (--depth)")))
            .child(div().flex_1())
            .child(
                Button::new("sub-update-depth")
                    .label(depth_label)
                    .ghost()
                    .h(px(26.))
                    .px_2()
                    .text_xs()
                    .on_click(cx.listener(move |this, _, _, _| this.state.action("toggle:sub_update_depth"))),
            )
            .into_any_element(),
    );
    content.push(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child(tr("Update submodules with the chosen options."))
            .into_any_element(),
    );
    options_dialog_frame(
        "submodule-update",
        tr("Submodule Update Options").to_string(),
        content,
        "submodule_update_cancel",
        "Update",
        "submodule_update_confirm",
        p,
        cx,
    )
}

fn render_split_dialog(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut content: Vec<AnyElement> = Vec::new();
    if app.state.split_loading {
        content.push(
            div()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(tr("Analyzing the commit and grouping its files…"))
                .into_any_element(),
        );
    } else if let Some(plan) = &app.state.split_plan {
        let short: String = app.state.split_hash.chars().take(9).collect();
        content.push(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(trf(
                    "Commit {short} will be rewritten as {count} commits:",
                    &[("short", &short), ("count", &plan.groups.len().to_string())],
                ))
                .into_any_element(),
        );
        if let Some(reason) = &plan.fallback_reason {
            content.push(
                div()
                    .text_size(px(11.))
                    .text_color(p.warning)
                    .child(trf("LLM unavailable: {reason}", &[("reason", reason)]))
                    .into_any_element(),
            );
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        for (i, group) in plan.groups.iter().enumerate() {
            let idx = i;
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_md()
                    .bg(p.bg)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_size(px(11.)).text_color(p.muted).child(format!("{}.", i + 1)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(group.message.clone()),
                            )
                            .child(
                                Button::new(format!("split-edit-{i}"))
                                    .label(tr("Edit"))
                                    .ghost()
                                    .h(px(22.))
                                    .px_2()
                                    .text_xs()
                                    .on_click(cx.listener(move |this, _, _, _| {
                                        this.state.action(&format!("split_msg:{idx}"));
                                    })),
                            ),
                    )
                    .child(div().text_xs().text_color(p.muted).child(group.files.join(", ")))
                    .into_any_element(),
            );
        }
        content.push(
            div()
                .id("split-plan-list")
                .flex()
                .flex_col()
                .gap_1()
                .max_h(px(380.))
                .overflow_y_scroll()
                .children(rows)
                .into_any_element(),
        );
        content.push(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(tr("Splitting rewrites the latest commit. Commit or stash your changes first."))
                .into_any_element(),
        );
    }
    options_dialog_frame(
        "split-commit",
        tr("Split Commit (AI)").to_string(),
        content,
        "split_cancel",
        "Split",
        "split_confirm",
        p,
        cx,
    )
}

// ---------------------------------------------------------------------------
// Diff view
// ---------------------------------------------------------------------------

fn render_diff(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mono = Theme::global(cx).mono_font_family.clone();
    if app.state.selected_change.is_none() && app.state.selected_commit.is_none() && app.state.compare.is_none() {
        return empty_state(IconName::FileDiff, "No file selected", "Select a file to view its diff", p);
    }
    if let Some(compare) = &app.state.compare {
        if compare.files.is_empty() && !compare.loading && app.state.diff.is_none() {
            // The comparison header already explains that there are no files.
            return div().flex_1().into_any_element();
        }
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
    // A pure-addition diff has an entirely empty left column in side-by-side
    // mode, wasting half the window. Fall back to a full-width unified view.
    let left_has_lines = app.state.diff_side_rows.iter().flatten().any(|r| r.left.is_some());
    let side_by_side = app.state.settings.side_by_side && left_has_lines;
    let content = if side_by_side {
        render_side_by_side(app, diff, lang, p, &mono, app.state.settings.syntax_highlight, cx)
    } else {
        render_unified(app, diff, lang, p, &mono, app.state.settings.syntax_highlight, cx)
    };
    let scroll_handle = app.diff_scroll.clone();
    let mut scroll = div()
        .id("diff-scroll")
        .flex_1()
        .w_full()
        .min_h_0()
        .min_w_0()
        .track_scroll(&scroll_handle)
        .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
        .overflow_y_scroll();
    // Side-by-side must keep both columns visible at once, so long lines are
    // clipped at their column edge. Unified diffs scroll horizontally instead.
    scroll = if side_by_side {
        scroll.overflow_x_hidden()
    } else {
        scroll.overflow_x_scroll()
    };
    let lines = minimap_lines(app, diff, side_by_side);
    let minimap = diff_minimap(cx, &lines, &scroll_handle, p);
    let hover_preview = app.state.minimap_hover.and_then(|hover| {
        let scroll_w = f32::from(scroll_handle.bounds().size.width);
        let width = if scroll_w > 0.0 {
            (scroll_w - 12.0).clamp(280.0, 560.0)
        } else {
            560.0
        };
        diff_minimap_preview(
            &lines,
            lang,
            p,
            &mono,
            app.state.settings.syntax_highlight,
            hover,
            width,
        )
    });
    div()
        .flex()
        .flex_row()
        .flex_1()
        .w_full()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .relative()
        .child(scroll.child(content))
        .child(minimap)
        .when_some(hover_preview, |d, preview| d.child(preview))
        .into_any_element()
}

/// One row of the diff minimap: the colour class (0 context, 1 addition,
/// 2 deletion) plus the line it stands for so the hover preview can show the
/// code without re-reading the diff. `head` carries the hunk header when this
/// is the first line of a hunk; hunk headers are drawn as separators and are
/// not rows of their own, so hover positions only ever land on code lines.
struct MinimapLine {
    kind: u8,
    no: Option<u32>,
    text: String,
    head: Option<String>,
}

fn minimap_lines(app: &GitLoomApp, diff: &FileDiff, side_by_side: bool) -> Vec<MinimapLine> {
    let mut out: Vec<MinimapLine> = Vec::new();
    let cached = &app.state.diff_side_rows;
    let use_side = side_by_side && cached.len() == diff.hunks.len();
    for (hi, h) in diff.hunks.iter().enumerate() {
        let start = out.len();
        if use_side {
            for row in &cached[hi] {
                // A modified line pairs the old and the new text on one row.
                // Expand both so the hover preview still shows what was
                // removed, just like the unified view does.
                let paired = matches!(
                    (&row.left, &row.right),
                    (Some(l), Some(r)) if l.kind == LineKind::Delete && r.kind == LineKind::Add
                );
                if paired {
                    let (l, r) = (row.left.as_ref(), row.right.as_ref());
                    if let (Some(l), Some(r)) = (l, r) {
                        out.push(MinimapLine {
                            kind: 2,
                            no: l.no,
                            text: l.text.clone(),
                            head: None,
                        });
                        out.push(MinimapLine {
                            kind: 1,
                            no: r.no,
                            text: r.text.clone(),
                            head: None,
                        });
                    }
                    continue;
                }
                let (kind, no, text) = match (&row.left, &row.right) {
                    (_, Some(r)) if r.kind == LineKind::Add => (1u8, r.no, r.text.clone()),
                    (Some(l), _) if l.kind == LineKind::Delete => (2, l.no, l.text.clone()),
                    (_, Some(r)) => (0, r.no, r.text.clone()),
                    (Some(l), None) => (0, l.no, l.text.clone()),
                    (None, None) => (0, None, String::new()),
                };
                out.push(MinimapLine { kind, no, text, head: None });
            }
        } else {
            for line in &h.lines {
                let kind = match line.kind {
                    LineKind::Add => 1u8,
                    LineKind::Delete => 2,
                    LineKind::Context => 0,
                };
                out.push(MinimapLine {
                    kind,
                    no: line.new_no.or(line.old_no),
                    text: line.text.clone(),
                    head: None,
                });
            }
        }
        if let Some(first) = out.get_mut(start) {
            first.head = Some(format!(
                "@@ -{},{} +{},{} @@",
                h.old_start, h.old_lines, h.new_start, h.new_lines
            ));
        }
    }
    out
}

const MINIMAP_PREVIEW_ROWS: usize = 14;
const MINIMAP_PREVIEW_ROW_H: f32 = 20.0;
/// Vertical chrome around the preview rows: 1px border + 4px padding per side.
const MINIMAP_PREVIEW_CHROME: f32 = 10.0;

/// IDEA-style code minimap for the diff pane. It paints a compact silhouette
/// of the diff (green for additions, red for deletions) scaled to the pane
/// height, plus a frame marking the visible viewport. Clicking scrolls to that
/// part of the diff; hovering shows a magnified preview of the code under the
/// pointer.
fn diff_minimap(
    cx: &Context<GitLoomApp>,
    lines: &[MinimapLine],
    scroll: &ScrollHandle,
    p: &Palette,
) -> AnyElement {
    // (kind: 0 context, 1 addition, 2 deletion, line length, starts a hunk)
    let rows: Vec<(u8, usize, bool)> = lines
        .iter()
        .map(|l| (l.kind, l.text.chars().count(), l.head.is_some()))
        .collect();
    let n = rows.len();
    if n == 0 {
        return div().into_any_element();
    }
    let max_len = rows
        .iter()
        .map(|(_, l, _)| *l)
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let colors = [
        p.muted.opacity(0.55),
        p.add_fg.opacity(0.9),
        p.del_fg.opacity(0.9),
        p.accent.opacity(0.4),
    ];
    let frame_fill = p.fg.opacity(0.06);
    let frame_border = p.accent.opacity(0.45);
    // Top and height of the strip in window coordinates, captured at prepaint
    // so a click or hover can be mapped back to a row.
    let geometry: Rc<StdCell<(f32, f32)>> = Rc::new(StdCell::new((0.0, 0.0)));
    let geometry_paint = geometry.clone();
    let geometry_click = geometry.clone();
    let geometry_move = geometry.clone();
    let handle_paint = scroll.clone();
    let handle_click = scroll.clone();
    div()
        .id("diff-minimap")
        .w(px(72.))
        .h_full()
        .flex_shrink_0()
        .border_l_1()
        .border_color(p.border_soft)
        .bg(p.panel)
        .on_mouse_down(MouseButton::Left, move |event, window, _| {
            let (top, height) = geometry_click.get();
            if height <= 0.0 {
                return;
            }
            let frac = ((f32::from(event.position.y) - top) / height).clamp(0.0, 1.0);
            let viewport = f32::from(handle_click.bounds().size.height);
            let max = f32::from(handle_click.max_offset().y);
            let content = max + viewport;
            if content <= 0.0 {
                return;
            }
            let target = (frac * content - viewport * 0.5).clamp(0.0, max);
            handle_click.set_offset(point(px(0.), px(-target)));
            // A raw mouse listener gets `&mut App`, not the view context, so
            // refresh the window instead of notifying a view entity.
            window.refresh();
        })
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
            let (top, height) = geometry_move.get();
            if height <= 0.0 {
                return;
            }
            let y = f32::from(event.position.y) - top;
            if !(0.0..=height).contains(&y) {
                return;
            }
            let row = (((y / height) * n as f32) as usize).min(n - 1);
            let preview_h = n.min(MINIMAP_PREVIEW_ROWS) as f32 * MINIMAP_PREVIEW_ROW_H
                + MINIMAP_PREVIEW_CHROME;
            let next = MinimapHover {
                row,
                top: (y - preview_h / 2.0).clamp(0.0, (height - preview_h).max(0.0)),
            };
            let changed = match this.state.minimap_hover {
                Some(cur) => cur.row != next.row || (cur.top - next.top).abs() > 0.5,
                None => true,
            };
            if changed {
                this.state.minimap_hover = Some(next);
                cx.notify();
            }
        }))
        // gpui 0.3 on Windows never dispatches MouseExitEvent, and on_mouse_exit
        // only fires while the hitbox is still hovered, so use the hover listener
        // (which re-checks the hitbox on every mouse move) to clear the preview.
        .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
            if !*hovered && this.state.minimap_hover.take().is_some() {
                cx.notify();
            }
        }))
        .child(
            canvas(
                move |bounds, _, _| {
                    geometry_paint.set((
                        f32::from(bounds.origin.y),
                        f32::from(bounds.size.height),
                    ));
                },
                move |bounds, _, window, _| {
                    let h = f32::from(bounds.size.height);
                    let w = f32::from(bounds.size.width);
                    if h <= 0.0 || w <= 0.0 {
                        return;
                    }
                    let pad = 6.0;
                    let usable = (w - pad * 2.0).max(1.0);
                    // Fit the whole diff into the strip so the viewport frame
                    // always lines up with the rows that are on screen.
                    let row_h = (h / n as f32).clamp(0.6, 3.0);
                    let bar_h = (row_h * 0.62).clamp(0.4, 2.2);
                    for (i, (kind, len, head)) in rows.iter().enumerate() {
                        let y = f32::from(bounds.origin.y) + i as f32 * row_h;
                        if y >= f32::from(bounds.bottom()) {
                            break;
                        }
                        if *head && i > 0 {
                            // A thin accent line between hunks; it is not a row
                            // so hovering never reports it as a code line.
                            let sep = Bounds::new(
                                point(bounds.origin.x + px(pad), px(y - 1.0)),
                                size(px(usable), px(1.0)),
                            );
                            window.paint_quad(fill(sep, colors[3]));
                        }
                        let bw = (*len as f32 / max_len).clamp(0.06, 1.0) * usable;
                        let rect = Bounds::new(
                            point(bounds.origin.x + px(pad), px(y)),
                            size(px(bw), px(bar_h)),
                        );
                        window.paint_quad(fill(rect, colors[*kind as usize]));
                    }
                    // Frame the visible viewport so scrolling shows where we are.
                    let viewport = f32::from(handle_paint.bounds().size.height);
                    let max = f32::from(handle_paint.max_offset().y);
                    let content = max + viewport;
                    if viewport > 0.0 && content > 0.0 && max > 0.5 {
                        let offset = f32::from(handle_paint.offset().y);
                        let frame_top = f32::from(bounds.origin.y) + (-offset / content) * h;
                        let frame_h = (viewport / content * h).max(6.0);
                        let frame = Bounds::new(
                            point(bounds.origin.x + px(1.), px(frame_top)),
                            size(px((w - 2.0).max(1.0)), px(frame_h)),
                        );
                        window.paint_quad(PaintQuad {
                            bounds: frame,
                            corner_radii: (2.).into(),
                            background: frame_fill.into(),
                            border_widths: (1.).into(),
                            border_color: frame_border,
                            border_style: BorderStyle::Solid,
                        });
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Floating code preview shown while the pointer is over the minimap. It
/// mirrors the row under the cursor (line numbers, +/- markers, syntax colours)
/// like IDEA's editor minimap hover preview.
fn diff_minimap_preview(
    lines: &[MinimapLine],
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    hover: MinimapHover,
    width: f32,
) -> Option<AnyElement> {
    let total = lines.len();
    if total == 0 || hover.row >= total {
        return None;
    }
    let count = total.min(MINIMAP_PREVIEW_ROWS);
    let start = if total <= count {
        0
    } else {
        (hover.row + 1)
            .saturating_sub(MINIMAP_PREVIEW_ROWS / 2)
            .min(total - count)
    };
    let mut rows: Vec<AnyElement> = Vec::with_capacity(count);
    for (offset, line) in lines[start..start + count].iter().enumerate() {
        let focused = start + offset == hover.row;
        let (bg, sign, sign_color) = match line.kind {
            1 => (p.add_bg, "+", p.add_fg),
            2 => (p.del_bg, "-", p.del_fg),
            _ => (p.panel, " ", p.faint),
        };
        let bg = if focused { mix(bg, p.accent, 0.20) } else { bg };
        rows.push(
            div()
                .flex()
                .items_start()
                .w_full()
                .h(px(MINIMAP_PREVIEW_ROW_H))
                .bg(bg)
                .child(
                    div()
                        .w(px(48.))
                        .flex_shrink_0()
                        .pr_2()
                        .text_right()
                        .text_size(px(11.))
                        .font_family(mono.clone())
                        .text_color(p.faint)
                        .child(line.no.map(|n| n.to_string()).unwrap_or_default()),
                )
                .child(
                    div()
                        .w(px(16.))
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .font_family(mono.clone())
                        .text_color(sign_color)
                        .child(sign),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(code_text(
                            &line.text,
                            lang,
                            p,
                            mono,
                            syntax,
                            line.kind != 0,
                            &[],
                            None,
                        )),
                )
                .into_any_element(),
        );
    }
    Some(
        div()
            .absolute()
            .top(px(hover.top))
            .right(px(72. + 6.))
            .w(px(width))
            .py_1()
            .rounded_md()
            .bg(p.panel)
            .border_1()
            .border_color(p.border)
            .overflow_hidden()
            .children(rows)
            .into_any_element(),
    )
}

fn hunk_header(
    app: &GitLoomApp,
    diff: &FileDiff,
    index: usize,
    h: &Hunk,
    p: &Palette,
    mono: &SharedString,
    cx: &Context<GitLoomApp>,
) -> AnyElement {
    let _ = diff;
    let actions = app.state.diff_actions_available();
    let staged = app.state.diff_staged_view();
    let (all, some) = if actions {
        app.state.hunk_selection(index)
    } else {
        (false, false)
    };
    let mut row = div()
        .flex()
        .items_center()
        .gap_1()
        .h(px(26.))
        .px_2()
        .my(px(3.))
        .mx_2()
        .rounded_md()
        .bg(p.accent.opacity(0.10))
        .font_family(mono.clone())
        .text_size(px(11.))
        .text_color(p.accent);
    if actions {
        // IDEA-style checkbox: tick every changed line of the hunk, a partial
        // tick shows a dash.
        row = row.child(
            div()
                .id(SharedString::from(format!("hunk-check-{index}")))
                .flex()
                .items_center()
                .justify_center()
                .size(px(15.))
                .flex_shrink_0()
                .rounded(px(3.))
                .border_1()
                .border_color(if some { p.accent } else { p.border })
                .bg(if all {
                    p.accent
                } else if some {
                    p.accent.opacity(0.20)
                } else {
                    p.panel
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.toggle_diff_hunk(index);
                    cx.notify();
                }))
                .child(if all {
                    icon(IconName::Check, 11.).text_color(p.bg).into_any_element()
                } else if some {
                    icon(IconName::Minus, 11.).text_color(p.accent).into_any_element()
                } else {
                    div().into_any_element()
                }),
        );
    }
    row = row.child(format!(
        "@@ -{},{} +{},{} @@",
        h.old_start, h.old_lines, h.new_start, h.new_lines
    ));
    if actions {
        row = row.child(div().flex_1());
        if staged {
            row = row.child(hunk_btn(
                SharedString::from(format!("hunk-unstage-{index}")),
                "Unstage hunk",
                SharedString::from(format!("hunk_unstage:{index}")),
                p.accent,
                cx,
            ));
        } else {
            row = row.child(hunk_btn(
                SharedString::from(format!("hunk-stage-{index}")),
                "Stage hunk",
                SharedString::from(format!("hunk_stage:{index}")),
                p.accent,
                cx,
            ));
            row = row.child(hunk_btn(
                SharedString::from(format!("hunk-discard-{index}")),
                "Discard hunk",
                SharedString::from(format!("hunk_discard:{index}")),
                p.danger,
                cx,
            ));
        }
    }
    row.into_any_element()
}

/// A compact button living inside a hunk header.
fn hunk_btn(
    id: SharedString,
    label: &'static str,
    action: SharedString,
    color: Hsla,
    cx: &Context<GitLoomApp>,
) -> Button {
    Button::new(id)
        .label(tr(label))
        .ghost()
        .h(px(21.))
        .px_1()
        .text_xs()
        .text_color(color)
        .on_click(cx.listener(move |this, _, _, _| this.state.action(&action)))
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
    let actions = app.state.diff_actions_available();
    for (hi, h) in diff.hunks.iter().enumerate() {
        rows.push(hunk_header(app, diff, hi, h, p, mono, cx));
        let marks = line_highlights(h);
        for (li, l) in h.lines.iter().enumerate() {
            let (bg, sign, sign_color) = match l.kind {
                LineKind::Add => (p.add_bg, "+", p.add_fg),
                LineKind::Delete => (p.del_bg, "-", p.del_fg),
                LineKind::Context => (p.bg, " ", p.faint),
            };
            let selected = app.state.settings.inline_blame
                && l.new_no.is_some()
                && app.state.diff_blame_line == l.new_no;
            let toggle = actions && l.kind != LineKind::Context;
            let key = (hi, l.old_no, l.new_no);
            let checked = toggle && app.state.diff_sel.contains(&key);
            let bg = if checked {
                mix(bg, p.accent, 0.30)
            } else if selected {
                mix(bg, p.accent, 0.16)
            } else {
                bg
            };
            let new_no = l.new_no;
            let num = l.old_no.map(|n| n.to_string()).unwrap_or_default();
            let num2 = l.new_no.map(|n| n.to_string()).unwrap_or_default();
            let word = marks.get(li).map(Vec::as_slice).unwrap_or(&[]);
            let code = code_text(
                &l.text,
                lang,
                p,
                mono,
                syntax,
                l.kind != LineKind::Context,
                word,
                word_bg(l.kind, p),
            );
            let row = div()
                .id(format!("diff-line-{row_id}"))
                .flex()
                .items_start()
                .w_full()
                .min_h(px(20.))
                .bg(bg)
                .when(checked, |d| d.border_l_2().border_color(p.accent))
                .when(toggle, |d| d.cursor_pointer())
                .text_size(px(12.))
                .font_family(mono.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if toggle {
                        this.state.toggle_diff_line(key);
                        cx.notify();
                    }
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
    let actions = app.state.diff_actions_available();
    for (hi, h) in diff.hunks.iter().enumerate() {
        rows.push(hunk_header(app, diff, hi, h, p, mono, cx));
        if use_cache {
            for row in &cached[hi] {
                let blame = side_blame(app, &row.right);
                let keys = if actions { side_row_keys(hi, row) } else { Vec::new() };
                rows.push(side_row(
                    app, &row.left, &row.right, &keys, lang, p, mono, syntax, cx, row_id,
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
                let keys = if actions { side_row_keys(hi, &row) } else { Vec::new() };
                rows.push(side_row(
                    app, &row.left, &row.right, &keys, lang, p, mono, syntax, cx, row_id,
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

/// The tick keys of the changed lines in one side-by-side row. Both halves of
/// a replacement pair are ticked together; context rows have no keys.
fn side_row_keys(hunk: usize, row: &SideRow) -> Vec<(usize, Option<u32>, Option<u32>)> {
    let mut keys = Vec::new();
    for line in [row.left.as_ref(), row.right.as_ref()].into_iter().flatten() {
        if line.kind == LineKind::Context {
            continue;
        }
        let (old, new) = if line.kind == LineKind::Delete {
            (line.no, None)
        } else {
            (None, line.no)
        };
        keys.push((hunk, old, new));
    }
    keys
}

// One row of the two-sided review table: sides, tick state, palette and sizes
// travel together by design.
#[allow(clippy::too_many_arguments)]
fn side_row(
    app: &GitLoomApp,
    left: &Option<SideLine>,
    right: &Option<SideLine>,
    keys: &[(usize, Option<u32>, Option<u32>)],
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
    let checked = keys.iter().any(|k| app.state.diff_sel.contains(k));
    let toggle = !keys.is_empty();
    let owned: Vec<_> = keys.to_vec();
    div()
        .id(format!("diff-side-line-{row_id}"))
        .flex()
        .w_full()
        .min_h(px(21.))
        .when(toggle, |d| d.cursor_pointer())
        .on_click(cx.listener(move |this, _, _, cx| {
            if toggle {
                this.state.toggle_diff_keys(&owned);
                cx.notify();
            }
            if let Some(no) = selected_no {
                this.state.select_diff_blame_line(no);
            }
        }))
        .child(side_cell(left, lang, p, mono, syntax, false, checked))
        .child(div().w(px(1.)).flex_shrink_0().bg(p.border_soft))
        .child(side_cell(right, lang, p, mono, syntax, selected, checked))
        .into_any_element()
}

fn side_cell(
    line: &Option<SideLine>,
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    selected: bool,
    checked: bool,
) -> AnyElement {
    let Some(line) = line else {
        return div()
            .flex_1()
            .w(relative(0.5))
            .min_w_0()
            .h(px(21.))
            .bg(if checked { mix(p.bg, p.accent, 0.30) } else { p.bg })
            .into_any_element();
    };
    let bg = match line.kind {
        LineKind::Add => p.add_bg,
        LineKind::Delete => p.del_bg,
        LineKind::Context => p.bg,
    };
    let bg = if checked {
        mix(bg, p.accent, 0.30)
    } else if selected {
        mix(bg, p.accent, 0.16)
    } else {
        bg
    };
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
    let code = code_text(&line.text, lang, p, mono, syntax, line.kind != LineKind::Context, &line.hl, word_bg(line.kind, p));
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

#[allow(clippy::too_many_arguments)]
fn code_text(
    text: &str,
    lang: &str,
    p: &Palette,
    mono: &SharedString,
    syntax: bool,
    _changed: bool,
    word: &[(usize, usize)],
    word_bg: Option<Hsla>,
) -> AnyElement {
    let base = p.fg;
    let mut highlights = if syntax && !text.is_empty() && lang != "plain" {
        syntax_highlights(text, lang, p)
    } else {
        Vec::new()
    };
    if let Some(bg) = word_bg {
        highlights = with_word_marks(text, highlights, word, bg);
    }
    if highlights.is_empty() {
        return div()
            .font_family(mono.clone())
            .text_size(px(12.))
            .text_color(base)
            .child(text.to_string())
            .into_any_element();
    }
    let styled = StyledText::new(text.to_string()).with_highlights(highlights);
    div()
        .font_family(mono.clone())
        .text_size(px(12.))
        .text_color(base)
        .child(styled)
        .into_any_element()
}

/// Background tint for the bytes that changed inside a replaced line.
fn word_bg(kind: LineKind, p: &Palette) -> Option<Hsla> {
    match kind {
        LineKind::Add => Some(mix(p.add_bg, p.add_fg, 0.30)),
        LineKind::Delete => Some(mix(p.del_bg, p.del_fg, 0.30)),
        LineKind::Context => None,
    }
}

/// StyledText requires sorted, non-overlapping runs. Split the syntax colour
/// runs at the word-diff boundaries and add the change tint to the slices that
/// are covered by `word` so the two styles can be rendered together.
fn with_word_marks(
    text: &str,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    word: &[(usize, usize)],
    bg: Hsla,
) -> Vec<(Range<usize>, HighlightStyle)> {
    if word.is_empty() {
        return highlights;
    }
    let mut cuts: Vec<usize> = vec![0, text.len()];
    for (range, _) in &highlights {
        cuts.push(range.start.min(text.len()));
        cuts.push(range.end.min(text.len()));
    }
    for &(start, end) in word {
        cuts.push(start.min(text.len()));
        cuts.push(end.min(text.len()));
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = Vec::new();
    for pair in cuts.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start >= end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            continue;
        }
        let base = highlights
            .iter()
            .find(|(range, _)| range.start <= start && end <= range.end)
            .map(|(_, style)| *style);
        let marked = word.iter().any(|&(s, e)| s <= start && end <= e);
        match (base, marked) {
            (None, false) => {}
            (Some(mut style), true) => {
                style.background_color = Some(bg);
                out.push((start..end, style));
            }
            (Some(style), false) => out.push((start..end, style)),
            (None, true) => out.push((
                start..end,
                HighlightStyle {
                    background_color: Some(bg),
                    ..Default::default()
                },
            )),
        }
    }
    out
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
    let key_color = if p.dark { hsla(270. / 360., 0.58, 0.78, 1.) } else { hsla(270. / 360., 0.58, 0.42, 1.) };
    let type_color = if p.dark { hsla(190. / 360., 0.55, 0.72, 1.) } else { hsla(190. / 360., 0.62, 0.33, 1.) };
    let str_color = if p.dark { hsla(92. / 360., 0.42, 0.70, 1.) } else { hsla(92. / 360., 0.50, 0.32, 1.) };
    let num_color = if p.dark { hsla(28. / 360., 0.78, 0.70, 1.) } else { hsla(28. / 360., 0.78, 0.40, 1.) };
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
            // Stacked branches: the current branch plus the parents it was
            // created from, listed root-first.
            if !app.state.stack.is_empty() {
                let count = app.state.stack.len();
                rows.push(
                    Button::new("stack-toggle")
                        .label(format!(
                            "{} {} ({count})",
                            if app.state.stack_open { "▾" } else { "▸" },
                            tr("STACK")
                        ))
                        .ghost()
                        .h(px(25.))
                        .px_2()
                        .text_xs()
                        .on_click(cx.listener(|this, _, _, _| this.state.action("stack_toggle")))
                        .into_any_element(),
                );
                if app.state.stack_open {
                    for sb in app.state.stack.iter() {
                        let name = sb.name.clone();
                        let cur = sb.is_current;
                        let mut actions: Vec<AnyElement> = Vec::new();
                        if !cur {
                            actions.push(dynamic_btn(
                                format!("stack-co-{name}"),
                                "Checkout",
                                format!("stack_checkout:{name}"),
                                cx,
                            ));
                        }
                        actions.push(dynamic_btn(
                            format!("stack-restack-{name}"),
                            "Restack",
                            format!("stack_restack:{name}"),
                            cx,
                        ));
                        actions.push(dynamic_btn(
                            format!("stack-unlink-{name}"),
                            "Unlink",
                            format!("stack_unlink:{name}"),
                            cx,
                        ));
                        let parent = sb.parent.clone().unwrap_or_default();
                        let secondary = if parent.is_empty() {
                            sb.subject.clone()
                        } else {
                            format!("{}  ·  on {}", sb.subject, parent)
                        };
                        rows.push(row_shell(
                            format!("{} {name}", if cur { "●" } else { "└" }),
                            Some(secondary),
                            cur,
                            actions,
                            p,
                        ));
                    }
                }
            }
            let favs = app.state.settings.favorite_branches.clone();
            let mut bs: Vec<_> = app.state.branches.iter().collect();
            bs.sort_by_key(|b| (!favs.contains(&b.name), b.name.clone()));
            for b in bs {
                let name = b.name.clone();
                let cur = b.current;
                let fav = favs.contains(&b.name);
                let mut actions: Vec<AnyElement> = Vec::new();
                if !cur {
                    actions.push(dynamic_btn(
                        format!("br-co-{name}"),
                        "Checkout",
                        format!("checkout:{name}"),
                        cx,
                    ));
                }
                actions.push(dynamic_btn(
                    format!("br-fav-{name}"),
                    if fav { "★" } else { "☆" },
                    format!("favorite_branch:{name}"),
                    cx,
                ));
                // Branch operations live in one menu instead of a row of
                // buttons that pushed the branch name off narrow lists.
                let menu_name = name.clone();
                actions.push(
                    Button::new(format!("br-menu-{name}"))
                        .label("⋯")
                        .ghost()
                        .h(px(25.))
                        .px_2()
                        .text_xs()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.show_branch_menu(&menu_name, cx);
                        }))
                        .into_any_element(),
                );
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
                    vec![
                        dynamic_btn(format!("tag-co-{name}"), "Checkout", format!("checkout_tag:{name}"), cx),
                        dynamic_btn(format!("tag-push-{name}"), "Push", format!("push_tag:{name}"), cx),
                        dynamic_btn(format!("tag-del-{name}"), "Delete", format!("delete_tag:{name}"), cx),
                    ],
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
                        dynamic_btn(format!("st-un-{}", s.index), "Unshelve", format!("unshelve:{}", s.index), cx),
                        dynamic_btn(format!("st-br-{}", s.index), "Branch", format!("stash_branch:{}", s.index), cx),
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
                        dynamic_btn(format!("wt-open-{path}"), "Open", "prompt:open_repo".to_string(), cx),
                        dynamic_btn(format!("wt-mv-{path}"), "Move", format!("worktree_move:{path}"), cx),
                        dynamic_btn(format!("wt-rp-{path}"), "Repair", format!("worktree_repair:{path}"), cx),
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
                        dynamic_btn(format!("rm-e-{name}"), "Edit", format!("remote_edit:{name}"), cx),
                        dynamic_btn(format!("rm-rn-{name}"), "Rename", format!("remote_rename:{name}"), cx),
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
                        dynamic_btn(format!("sm-s-{path}"), "Sync", format!("submodule_sync:{path}"), cx),
                        dynamic_btn(format!("sm-r-{path}"), "Remove", format!("submodule_remove:{path}"), cx),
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

fn render_lfs_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let section = |title: &str| -> AnyElement {
        div()
            .px_3()
            .pt_4()
            .pb_1()
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.muted)
            .child(title.to_string())
            .into_any_element()
    };
    let mut body: Vec<AnyElement> = Vec::new();
    match app.state.lfs.as_ref() {
        None => {
            body.push(
                div()
                    .p_4()
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child(tr("Loading Git LFS status…"))
                    .into_any_element(),
            );
        }
        Some(st) => {
            if let Some(version) = st.version.as_deref() {
                body.push(
                    div()
                        .px_3()
                        .pt_3()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child(version.to_string())
                        .into_any_element(),
                );
                // Section header with the tracking action right next to it, so
                // "Track Pattern" is discoverable without hunting the toolbar.
                body.push(
                    div()
                        .px_3()
                        .pt_4()
                        .pb_1()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.muted)
                                .child(tr("LFS PATTERNS")),
                        )
                        .child(
                            Button::new("lfs-track-inline")
                                .label(tr("Track Pattern"))
                                .primary()
                                .h(px(26.))
                                .px_3()
                                .text_xs()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.menu_action("lfs_track", cx);
                                    cx.notify();
                                })),
                        )
                        .into_any_element(),
                );
                if st.patterns.is_empty() {
                    body.push(
                        div()
                            .mx_3()
                            .my_1()
                            .p_4()
                            .rounded_lg()
                            .border_1()
                            .border_color(p.border_soft)
                            .bg(p.panel)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.fg)
                                    .child(tr("No patterns yet. Click Track Pattern, or pick a common type below.")),
                            )
                            .into_any_element(),
                    );
                }
                // Quick-add chips: one click tracks a common large-file type.
                let quick: &[&str] = &["*.zip", "*.7z", "*.psd", "*.mp4", "*.bin", "*.pdf", "*.so", "*.dll"];
                let chip_row = div()
                    .px_3()
                    .pb_2()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .items_center()
                    .child(div().text_size(px(11.)).text_color(p.muted).child(tr("Quick add:")))
                    .children(quick.iter().filter(|q| !st.patterns.iter().any(|pat| pat == **q)).map(|q| {
                        Button::new(format!("lfs-quick-{q}"))
                            .label(*q)
                            .ghost()
                            .h(px(24.))
                            .px_2()
                            .rounded_md()
                            .border_1()
                            .border_color(p.border_soft)
                            .text_size(px(11.))
                            .text_color(p.fg)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let key = format!("lfs_track_now:{q}");
                                this.menu_action(&key, cx);
                                cx.notify();
                            }))
                    }));
                body.push(chip_row.into_any_element());
                if !st.patterns.is_empty() {
                    for pattern in &st.patterns {
                        body.push(row_shell(
                            pattern.clone(),
                            Some(".gitattributes".to_string()),
                            false,
                            vec![dynamic_btn(
                                format!("lfs-untrack-{pattern}"),
                                "Untrack",
                                format!("lfs_untrack:{pattern}"),
                                cx,
                            )],
                            p,
                        ));
                    }
                }
                body.push(div().h(px(1.)).my_2().mx_3().bg(p.border_soft).into_any_element());
                body.push(section(&tr("LFS FILES")));
                if st.files.is_empty() {
                    body.push(
                        div()
                            .px_3()
                            .py_1()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(tr("No LFS files tracked yet."))
                            .into_any_element(),
                    );
                } else {
                    for f in &st.files {
                        let oid: String = f.oid.chars().take(10).collect();
                        let state_label = if f.downloaded { tr("downloaded") } else { tr("not downloaded") };
                        let secondary = format!("{oid}  ·  {}  ·  {state_label}", f.size);
                        body.push(row_shell(f.path.clone(), Some(secondary), false, Vec::new(), p));
                    }
                }
            } else {
                body.push(
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(p.fg)
                                .child(tr("Git LFS is not installed")),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(tr("Install the git-lfs extension to track large files with Git, then use Install to enable it for this repository.")),
                        )
                        .child(
                            Button::new("lfs-install-inline")
                                .label(tr("Install"))
                                .primary()
                                .h(px(28.))
                                .w(px(120.))
                                .text_xs()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.menu_action("lfs_install", cx);
                                    cx.notify();
                                })),
                        )
                        .into_any_element(),
                );
            }
        }
    }
    div()
        .id("lfs-page-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .pb_4()
        .child(div().flex().flex_col().gap(px(1.)).children(body))
        .into_any_element()
}

fn render_prs_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mut pr_rows: Vec<AnyElement> = Vec::new();
    for line in app.state.pr_list.lines().filter(|l| !l.trim().is_empty()) {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.is_empty() { continue; }
        let num = parts[0].trim().parse::<u64>().unwrap_or(0);
        let title = parts.get(1).copied().unwrap_or("").to_string();
        let head = parts.get(2).copied().unwrap_or("").to_string();
        let state_label = parts.get(3).copied().unwrap_or("").to_string();
        let active = app.state.pr_selected == Some(num) && num != 0;
        pr_rows.push(
            div()
                .id(format!("pr-row-{num}"))
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(p.border_soft)
                .cursor_pointer()
                .when(active, |d| d.bg(p.selection))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.pr_select(num);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(12.))
                        .child(div().text_color(p.accent).child(format!("#{num}")))
                        .child(div().flex_1().min_w_0().truncate().text_color(p.fg).child(title))
                        .child(pill(state_label, p.muted, p.field)),
                )
                .child(div().text_size(px(11.)).text_color(p.muted).child(head))
                .into_any_element(),
        );
    }
    let left_list = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .when(pr_rows.is_empty(), |d| {
            d.child(div().p_4().text_size(px(12.)).text_color(p.muted).child(tr("No pull requests found. Requires GitHub CLI (gh) logged in for this repository.")))
        })
        .children(pr_rows);

    let title_val = if app.state.pr_new_title.trim().is_empty() { tr("Enter PR title…") } else { app.state.pr_new_title.clone() };
    let body_val = if app.state.pr_new_body.trim().is_empty() { tr("Add a description (optional)…") } else { app.state.pr_new_body.clone().lines().next().unwrap_or("").to_string() };
    let new_pr_card = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .border_b_1()
        .border_color(p.border_soft)
        .bg(p.panel)
        .child(div().text_size(px(12.)).text_color(p.fg).child(tr("New Pull Request")))
        .child(Button::new("pr-title-btn").label(title_val).ghost().w_full().h(px(28.)).px_2().text_size(px(12.)).text_color(if app.state.pr_new_title.is_empty() { p.muted } else { p.fg }).on_click(cx.listener(|this, _, _, cx| { this.state.action("prompt:pr_title"); cx.notify(); })))
        .child(Button::new("pr-body-btn").label(body_val).ghost().w_full().h(px(26.)).px_2().text_size(px(11.)).text_color(if app.state.pr_new_body.is_empty() { p.muted } else { p.fg }).on_click(cx.listener(|this, _, _, cx| { this.state.action("prompt:pr_body"); cx.notify(); })))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(Button::new("pr-base-btn").label(trf("Base: {base}", &[("base", &app.state.pr_base)])).ghost().h(px(26.)).px_2().text_xs().text_color(p.muted).on_click(cx.listener(|this, _, _, cx| { this.state.action("prompt:pr_base"); cx.notify(); })))
                .child(div().flex_1())
                .child(
                    Button::new("pr-create-submit")
                        .label(if app.state.pr_creating { tr("Creating…") } else { tr("Create PR") })
                        .primary()
                        .h(px(26.))
                        .px_3()
                        .text_xs()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.pr_create_submit();
                            cx.notify();
                        })),
                ),
        );

    let left = div()
        .flex()
        .flex_col()
        .w(px(360.))
        .h_full()
        .flex_none()
        .border_r_1()
        .border_color(p.border_soft)
        .child(new_pr_card)
        .child(div().id("prs-list-scroll").flex_1().min_h_0().overflow_y_scroll().child(left_list));

    let right: AnyElement = pr_detail_pane(app, cx, p);

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .h(px(38.))
                .border_b_1()
                .border_color(p.border_soft)
                .child(div().text_size(px(13.)).text_color(p.fg).child(tr("Pull Requests")))
                .child(div().flex_1())
                .child(action_btn("pr-refresh", "Refresh", "pr_refresh", cx)),
        )
        .child(div().flex().flex_1().min_h_0().child(left).child(right))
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

fn pr_detail_pane(app: &GitLoomApp, cx: &Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let mono = Theme::global(cx).mono_font_family.clone();
    if let Some(num) = app.state.pr_selected {
        let mut detail_col = div().flex().flex_col().gap_2();
        if app.state.pr_detail_loading {
            detail_col = detail_col.child(div().text_size(px(12.)).text_color(p.muted).child(tr("Loading pull request…")));
        } else if app.state.pr_detail.trim().is_empty() {
            detail_col = detail_col.child(div().text_size(px(12.)).text_color(p.muted).child(tr("No detail returned (is gh installed and authenticated?).")));
        } else {
            detail_col = detail_col.child(div().font_family(mono.clone()).text_size(px(12.)).text_color(p.fg).child(app.state.pr_detail.clone()));
        }
        if !app.state.pr_comments_text.trim().is_empty() {
            detail_col = detail_col
                .child(div().h(px(1.)).my_2().bg(p.border_soft))
                .child(div().text_size(px(11.)).text_color(p.muted).child(tr("CONVERSATION")))
                .child(div().font_family(mono.clone()).text_size(px(11.)).text_color(p.muted).child(app.state.pr_comments_text.clone()));
        }
        let comment_val = if app.state.pr_comment_new.trim().is_empty() { tr("Write a comment…") } else { app.state.pr_comment_new.clone() };
        let merge_method_label = tr(match app.state.pr_merge_method.as_str() {
            "squash" => "Squash",
            "rebase" => "Rebase",
            _ => "Merge",
        });
        let right_body = div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_size(px(14.)).text_color(p.fg).child(trf("Pull Request #{num}", &[("num", &num.to_string())])))
                    .child(div().flex_1())
                    .child(action_btn("pr-checkout-selected", "Checkout Branch", "pr_checkout_selected", cx))
                    .child(action_btn("pr-open-web", "Open in Browser", "pr_open_web", cx)),
            )
            .child(detail_col)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(action_btn("pr-checks", "CI Checks", "pr_checks", cx))
                    .child(action_btn("pr-approve", "Approve", "pr_approve", cx))
                    .child(action_btn("pr-request-changes", "Request Changes", "pr_request_changes", cx))
                    .child(
                        Button::new("pr-merge-method")
                            .label(trf("Merge method: {method}", &[("method", &merge_method_label)]))
                            .ghost()
                            .h(px(26.))
                            .px_2()
                            .text_xs()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.action("pr_cycle_merge_method");
                                cx.notify();
                            })),
                    )
                    .child(action_btn("pr-merge", "Merge PR", "pr_merge_selected", cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(app.state.pr_checks_loading, |d| {
                        d.child(div().text_size(px(11.)).text_color(p.muted).child(tr("Loading checks…")))
                    })
                    .when(!app.state.pr_checks_text.trim().is_empty(), |d| {
                        d.child(div().text_size(px(11.)).text_color(p.muted).child(tr("CHECKS")))
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(p.fg)
                                    .child(app.state.pr_checks_text.clone()),
                            )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Button::new("pr-comment-btn").label(comment_val).ghost().flex_1().h(px(28.)).px_2().text_size(px(12.)).text_color(if app.state.pr_comment_new.is_empty() { p.muted } else { p.fg }).on_click(cx.listener(|this, _, _, cx| { this.state.action("prompt:pr_comment"); cx.notify(); })))
                    .child(Button::new("pr-comment-submit").label(tr("Comment")).primary().h(px(26.)).px_3().text_xs().on_click(cx.listener(|this, _, _, cx| { this.state.pr_comment_new = if this.state.pr_comment_new.is_empty() { String::new() } else { this.state.pr_comment_new.clone() }; this.state.action("pr_comment_submit"); cx.notify(); }))),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(div().id("pr-detail-scroll").flex_1().min_h_0().overflow_y_scroll().child(right_body))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_center()
            .child(empty_state(
                IconName::GitPullRequest,
                tr("Select a pull request"),
                "Choose a pull request on the left to view details, comments, checkout its branch or open it in your browser.",
                p,
            ))
            .into_any_element()
    }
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

    #[test]
    fn comparison_header_shortens_full_hashes_but_keeps_refs() {
        assert_eq!(
            short_revision("832f8ed85c07c145f94c9d442b7915c1176f42ea"),
            "832f8ed85c"
        );
        assert_eq!(short_revision("HEAD~1"), "HEAD~1");
        assert_eq!(short_revision("main"), "main");
    }
}
