#![windows_subsystem = "windows"]

//! GitLoom GPUI frontend — native-feel cross-platform Git client.
//! All Git operations are provided by `gitloom-core` (unchanged).

mod state;
mod settings_ui;
mod app_view;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::Icon;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::gpui::{
    App, Bounds, Context, ElementId, Entity, Hsla, ImageSource, IntoElement, KeyDownEvent, MouseButton, ObjectFit, Render, Rgba, SharedString, Window,
    WindowBounds, WindowOptions, div, hsla, img, px, size,
};
use gpui_kit::prelude::*;
use gpui_kit::component::scroll::ScrollableElement;

use gitloom_core::i18n::tr;
use gitloom_core::settings::Lang;
use state::{GitLoomState, Tab};

struct GitLoomApp {
    state: GitLoomState,
    theme: ThemeMode,
    commit_input: Entity<TextareaState>,
    prompt_input: Entity<InputState>,
    pending_theme: Option<ThemeMode>,
    pending_custom_theme: bool,
    pending_font_size: bool,
    last_saved_tab: String,
}

pub(crate) fn render_diff_pane(
        app: &GitLoomApp,
        cx: &Context<GitLoomApp>,
        panel: Hsla,
        _border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let mono = Theme::global(cx).mono_font_family.clone();
        let Some(_c) = &app.state.selected_change else {
            return div().flex_1().flex().flex_col().items_center().justify_center().gap_2()
                .text_color(fg.opacity(0.5))
                .child(app_view::icon(IconName::FileDiff, 28.))
                .child(div().text_xs().child(tr("Select a file to view its diff")))
                .into_any_element();
        };
        if app.state.diff.is_none() {
            return div().flex_1().flex().items_center().justify_center()
                .text_color(fg.opacity(0.5)).text_xs().child(tr("Loading..."))
                .into_any_element();
        }
        let diff = app.state.diff.as_ref().unwrap();
        if app.state.diff_empty {
            return div().flex_1().flex().items_center().justify_center()
                .text_color(fg.opacity(0.5)).text_xs().child(tr("No differences"))
                .into_any_element();
        }
        let total: usize = diff.hunks.iter().map(|h| h.lines.len()).sum();
        if total > 5000 {
            return div().flex_1().flex().items_center().justify_center()
                .text_xs().child(format!("Diff too large: {total} lines")).into_any_element();
        }
        let add_bg = hex("#2E4A3A").unwrap_or(panel);
        let del_bg = hex("#4A2D2D").unwrap_or(panel);
        let num_fg = fg.opacity(0.38);
        let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
        for h in &diff.hunks {
            rows.push(
                div().flex().items_center().gap_2().h(px(22.)).px_2().mt_1()
                    .bg(hex("#314F6E").unwrap_or(accent))
                    .text_xs().text_color(hex("#C9D8E8").unwrap_or(fg))
                    .child(format!("@@ -{},{} +{},{} @@", h.old_start, h.old_lines, h.new_start, h.new_lines))
                    .into_any_element(),
            );
            for l in &h.lines {
                let (color, sign) = match l.kind {
                    gitloom_core::diff::LineKind::Add => (add_bg, "+"),
                    gitloom_core::diff::LineKind::Delete => (del_bg, "-"),
                    gitloom_core::diff::LineKind::Context => (panel, " "),
                };
                rows.push(
                    div().flex().items_start().h(px(19.)).bg(color).text_xs()
                        .font_family(mono.clone())
                        .child(div().w(px(42.)).flex_shrink_0().flex().justify_end().pr_1().text_color(num_fg)
                            .child(l.old_no.map(|n| n.to_string()).unwrap_or_default()))
                        .child(div().w(px(42.)).flex_shrink_0().flex().justify_end().pr_2().text_color(num_fg)
                            .child(l.new_no.map(|n| n.to_string()).unwrap_or_default()))
                        .child(div().w(px(14.)).flex_shrink_0().flex().justify_center().text_color(fg.opacity(0.7)).child(sign))
                        .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden()
                            .child(l.text.clone()))
                        .into_any_element(),
                );
            }
        }
        div().id("scroll-2").flex_1().min_h_0().overflow_y_scroll()
            .child(div().flex().flex_col().children(rows))
            .into_any_element()
    }

impl GitLoomApp {
    fn btn(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        cx: &Context<Self>,
        f: impl Fn(&mut Self) + 'static,
    ) -> Button {
        Button::new(id)
            .label(label)
            .on_click(cx.listener(move |this, _, _, _| f(this)))
    }

    fn action_btn(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        key: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        self.btn(id, label, cx, move |this| this.state.action(key))
    }

    fn icon_btn(
        &self,
        id: impl Into<ElementId>,
        icon: Icon,
        cx: &Context<Self>,
        f: impl Fn(&mut Self) + 'static,
    ) -> Button {
        Button::new(id)
            .icon(icon)
            .ghost()
            .compact()
            .w(px(26.))
            .h(px(26.))
            .on_click(cx.listener(move |this, _, _, _| f(this)))
    }

    /// IDEA tool-window vertical stripe: flat icon, active left accent bar.
    fn tab_btn(&self, tab: Tab, icon: Icon, cx: &Context<Self>) -> gpui_kit::gpui::AnyElement {
        let active = self.state.active_tab == tab;
        let accent = Theme::global(cx).colors.primary;
        Button::new(format!("rail-tab-{}", tab as u8))
            .icon(icon.text_color(if active { accent } else { Theme::global(cx).colors.foreground.opacity(0.8) }))
            .ghost()
            .w(px(44.))
            .h(px(34.))
            .when(active, |b| b.bg(accent.opacity(0.2)))
            .on_click(cx.listener(move |this, _, _, _| {
                this.state.active_tab = tab;
            }))
            .into_any_element()
    }

    /// Compact flat IDE toolbar button bound to a state action key.
    fn action_tool_btn(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        key: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id)
            .label(label)
            .ghost()
            .h(px(24.))
            .text_xs()
            .on_click(cx.listener(move |this, _, _, _| this.state.action(key)))
    }

    /// Compact flat IDE toolbar action button (no heavy rounded card border).
    pub(crate) fn tool_btn(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        cx: &Context<Self>,
        f: impl Fn(&mut Self) + 'static,
    ) -> Button {
        Button::new(id)
            .label(label)
            .ghost()
            .h(px(24.))
            .text_xs()
            .on_click(cx.listener(move |this, _, _, _| f(this)))
    }

    pub(crate) fn icon(name: IconName) -> Icon {
        Icon::new(name).size(px(18.))
    }

    fn chrome(&self, cx: &Context<Self>) -> (Hsla, Hsla, Hsla, Hsla, Hsla) {
        let t = Theme::global(cx);
        (
            t.colors.background,
            t.colors.tab_bar,
            t.colors.border,
            t.colors.foreground,
            t.colors.primary,
        )
    }
}

impl Render for GitLoomApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_shell(window, cx).into_any_element()
    }
}

impl GitLoomApp {
    fn render_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::gpui::AnyElement {
        self.state.drain();
        if let Some(mode) = self.pending_theme.take() {
            Theme::change(mode, None, cx);
        }
        if self.pending_font_size {
            self.pending_font_size = false;
            let fs = px(self.state.settings.font_size * 1.15);
            Theme::update(cx, |t| { t.font_size = fs; t.mono_font_size = fs * 0.86; });
        }
        if std::mem::take(&mut self.pending_custom_theme) {
            apply_custom_theme(&self.state, cx);
        }
        if std::mem::take(&mut self.state.pending_save) {
            self.state.save_settings();
        }
        let (bg, panel, border, fg, accent) = self.chrome(cx);

        // IDEA-style top menu: compact, flat text items + right-aligned action icons
        let header: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_1().h(px(32.)).px_2()
            .bg(panel).border_b_1().border_color(border)
            .child(self.tool_btn("menu-git", tr("Git"), cx, |this| { this.state.menu = Some("git".into()); }).into_any_element())
            .child(self.tool_btn("menu-view", tr("View"), cx, |this| { this.state.menu = Some("view".into()); }).into_any_element())
            .child(self.tool_btn("menu-help", tr("Help"), cx, |this| { this.state.menu = Some("help".into()); }).into_any_element())
            .child(div().flex_1().into_any_element())
            .child(self.icon_btn("btn-open", Self::icon(IconName::FolderOpen), cx, |this| { this.state.action("prompt:open_repo") }).into_any_element())
            .child(self.icon_btn("btn-refresh", Self::icon(IconName::RefreshCw), cx, |this| { this.state.refresh() }).into_any_element())
            .child(self.icon_btn("btn-settings", Self::icon(IconName::Settings), cx, |this| { this.state.active_tab = Tab::Settings; }).into_any_element())
            .into_any_element();

        // IDEA tool window left striped tab bar (icon-only, compact)
        let rail: gpui_kit::gpui::AnyElement = if self.state.repo.is_none() { div().into_any_element() } else { div().flex().flex_col().w(px(48.)).items_center().gap_px().py_1()
            .bg(panel).border_r_1().border_color(border)
            .children({
                let mut items: Vec<gpui_kit::gpui::AnyElement> = Vec::with_capacity(11);
                items.push(self.tab_btn(Tab::Commit, Self::icon(IconName::GitCommitHorizontal), cx));
                items.push(self.tab_btn(Tab::Log, Self::icon(IconName::GitBranch), cx));
                items.push(self.tab_btn(Tab::Branches, Self::icon(IconName::GitFork), cx));
                items.push(self.tab_btn(Tab::Worktree, Self::icon(IconName::FolderOpen), cx));
                items.push(self.tab_btn(Tab::Stashes, Self::icon(IconName::Archive), cx));
                items.push(self.tab_btn(Tab::Tags, Self::icon(IconName::Tag), cx));
                items.push(self.tab_btn(Tab::Remotes, Self::icon(IconName::Globe), cx));
                items.push(self.tab_btn(Tab::Submodules, Self::icon(IconName::Boxes), cx));
                items.push(self.tab_btn(Tab::PullRequests, Self::icon(IconName::GitPullRequest), cx));
                items.push(self.tab_btn(Tab::Console, Self::icon(IconName::SquareTerminal), cx));
                items.push(self.tab_btn(Tab::Settings, Self::icon(IconName::Settings), cx));
                items
            })
            .into_any_element() };

        let content = self.render_tab(window, cx, panel, border, fg, accent);
        let body: gpui_kit::gpui::AnyElement = div().flex().flex_1().min_h_0()
            .child(rail)
            .child(content)
            .into_any_element();

        // IDEA status bar: compact, branch + ahead/behind + operation status
        let status: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_3().h(px(24.)).px_3()
            .bg(panel).border_t_1().border_color(border).text_xs()
            .child(Self::icon(IconName::GitBranch).size(px(12.)))
            .child(self.state.status_text().into_any_element())
            .child(div().flex_1().into_any_element())
            .child(div().text_xs().text_color(hex("#4ADE80").unwrap_or(accent)).child(self.state.notice.clone().unwrap_or_default()).into_any_element())
            .when(self.state.status.in_progress.is_some(), |d| {
                d.child(div().flex().gap_1()
                    .child(self.tool_btn("op-continue", tr("Continue"), cx, |this| { this.state.action("continue") }).into_any_element())
                    .child(self.tool_btn("op-skip", tr("Skip"), cx, |this| { this.state.action("skip") }).into_any_element())
                    .child(self.tool_btn("op-abort", tr("Abort"), cx, |this| { this.state.action("abort") }).into_any_element())
                    .into_any_element())
            })
            .into_any_element();

        let menu: gpui_kit::gpui::AnyElement = if let Some(kind) = self.state.menu.clone() {
            let items: Vec<(String, &'static str)> = match kind.as_str() {
                "git" => vec![
                    (tr("Commit"), "tab:commit"), (tr("Push"), "push"), (tr("Pull"), "pull"),
                    (tr("Fetch"), "fetch"), (tr("Sync"), "sync"), (tr("New Branch"), "prompt:new_branch"),
                    (tr("New Tag"), "prompt:new_tag"), (tr("Stash"), "prompt:stash"),
                    (tr("Refresh"), "refresh"), (tr("Settings"), "tab:settings"),
                ],
                "view" => vec![
                    (tr("Light"), "theme:light"), (tr("Dark"), "theme:dark"),
                    ("A-".into(), "font:-"), ("A+".into(), "font:+"),
                    (tr("Find Action"), "find_action"),
                ],
                _ => vec![
                    ("GitLoom v0.2.0".into(), "none"),
                    ("Apache-2.0".into(), "none"),
                    ("github.com/yiqiui/gitloom".into(), "none"),
                ],
            };
            div().absolute().top(px(30.)).left(px(4.))
                .w(px(210.)).rounded_md().border_1().border_color(border)
                .bg(panel).p_1().flex().flex_col().gap_px()
                .child(
                    div().flex().justify_end()
                        .child(self.icon_btn("menu-x", Self::icon(IconName::X), cx, |this| { this.state.menu = None }))
                )
                .children(items.into_iter().map(|(label, action)| {
                    let a = action.to_string();
                    self.tool_btn(format!("mi-{label}"), label, cx, move |_| {})
                        .justify_start()
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.state.menu = None;
                            match a.as_str() {
                                "tab:commit" => this.state.active_tab = Tab::Commit,
                                "tab:settings" => this.state.active_tab = Tab::Settings,
                                "theme:light" => this.pending_theme = Some(ThemeMode::Light),
                                "theme:dark" => this.pending_theme = Some(ThemeMode::Dark),
                                "font:-" => {
                                    this.state.settings.font_size = (this.state.settings.font_size - 1.0).max(10.0);
                                    this.state.save_settings(); this.pending_font_size = true;
                                }
                                "font:+" => {
                                    this.state.settings.font_size = (this.state.settings.font_size + 1.0).min(20.0);
                                    this.state.save_settings(); this.pending_font_size = true;
                                }
                                "find_action" => this.state.prompt = Some((tr("Find Action"), String::new(), "find_action".into())),
                                "none" => {}
                                other => this.state.action(other),
                            }
                        }))
                }))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let dialog: gpui_kit::gpui::AnyElement = if let Some((title, _, _)) = self.state.prompt.clone() {
            div().absolute().inset_0().flex().items_center().justify_center()
                .bg(Hsla { a: 0.55, ..bg })
                .child(div().w(px(440.)).rounded_md().border_1().border_color(border)
                    .bg(panel).p_3().flex().flex_col().gap_3()
                    .child(div().flex().items_center()
                        .child(div().flex_1().text_sm().child(title).into_any_element())
                        .child(self.btn("prompt-x", tr("X"), cx, |this| { this.state.prompt = None }).into_any_element()).into_any_element())
                    .child(Input::new(&self.prompt_input).bordered(true).into_any_element())
                    .child(div().flex().gap_2().justify_end()
                        .child(self.tool_btn("prompt-cancel", tr("Cancel"), cx, |this| { this.state.prompt = None }).into_any_element())
                        .child(self.tool_btn("prompt-ok", tr("OK"), cx, |this| { this.state.submit_prompt() }).into_any_element())
                        .into_any_element()))
                .into_any_element()
        } else if let Some((title, body, _)) = self.state.confirm.clone() {
            div().absolute().inset_0().flex().items_center().justify_center()
                .bg(Hsla { a: 0.55, ..bg })
                .child(div().w(px(440.)).rounded_md().border_1().border_color(border)
                    .bg(panel).p_3().flex().flex_col().gap_3()
                    .child(div().flex().items_center()
                        .child(div().flex_1().text_sm().child(title).into_any_element())
                        .child(self.btn("confirm-x", tr("X"), cx, |this| { this.state.confirm = None }).into_any_element()).into_any_element())
                    .child(div().text_xs().child(body).into_any_element())
                    .child(div().flex().gap_2().justify_end()
                        .child(self.tool_btn("confirm-cancel", tr("Cancel"), cx, |this| { this.state.confirm = None }).into_any_element())
                        .child(self.tool_btn("confirm-yes", tr("OK"), cx, |this| { this.state.confirm_yes() }).into_any_element())
                        .into_any_element()))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let backdrop: gpui_kit::gpui::AnyElement = match self.state.settings.custom_theme.background_image.as_deref() {
            Some(path) if !path.is_empty() => img(ImageSource::from(path.to_string()))
                .absolute().inset_0().size_full().object_fit(ObjectFit::Cover)
                .opacity(self.state.settings.custom_theme.background_opacity)
                .into_any_element(),
            _ => div().into_any_element(),
        };

        div().flex().flex_col().size_full().bg(bg).text_color(fg)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, _| {
                let k = &event.keystroke;
                let mut parts = Vec::<String>::new();
                if k.modifiers.control || k.modifiers.platform { parts.push("Ctrl".into()); }
                if k.modifiers.shift { parts.push("Shift".into()); }
                if k.modifiers.alt { parts.push("Alt".into()); }
                if !k.key.is_empty() { parts.push(k.key.to_uppercase()); }
                let binding = gitloom_core::settings::normalize_binding(&parts.join("+"));
                let action = this.state.settings.keymap.iter()
                    .find(|(_, v)| gitloom_core::settings::normalize_binding(v) == binding)
                    .map(|(a, _)| a.clone());
                if let Some(action) = action { this.state.action(&action); }
            }))
            .child(backdrop)
            .child(header)
            .child(body)
            .child(status)
            .when(!self.state.conflicts.is_empty(), |d| {
                let path = self.state.conflicts[0].clone();
                d.child(div().flex().items_center().gap_2().px_3().py_1().bg(hex("#7F1D1D").unwrap_or(bg))
                    .child(div().text_xs().child(format!("{}: {}", tr("Conflict"), path)).into_any_element())
                    .child(self.tool_btn("res-ours", tr("Accept Yours"), cx, |this| { this.state.action("resolve:ours") }).into_any_element())
                    .child(self.tool_btn("res-theirs", tr("Accept Theirs"), cx, |this| { this.state.action("resolve:theirs") }).into_any_element())
                    .child(self.tool_btn("res-both", tr("Accept Both"), cx, |this| { this.state.action("resolve:both") }).into_any_element())
                    .into_any_element())
            })
            .child(menu)
            .child(dialog)
            .into_any_element()
    }

    fn render_tab(
        &self,
        window: &mut Window,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        app_view::render_main(self, window, cx, self.chrome(cx).0, panel, border, fg, accent)
    }

    fn render_settings(
        &self,
        window: &mut Window,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        settings_ui::render_settings(self, window, cx, panel, border, fg, accent)
    }
}

fn icon_path(id: &str) -> IconName {
    match id {
        "appearance" => IconName::Palette,
        "git" => IconName::GitBranch,
        "languages" => IconName::Globe,
        "keymap" => IconName::Keyboard,
        "hooks" => IconName::SquareTerminal,
        _ => IconName::Github,
    }
}

pub(crate) fn hex(s: &str) -> Option<Hsla> {
    let c = Rgba::try_from(s).ok()?;
    Some(c.into())
}

fn shift_hex(hex_s: &str, delta: i32) -> Option<String> {
    let h = hex_s.trim_start_matches('#');
    if h.len() != 6 { return None; }
    let out: String = [0, 2, 4].iter().map(|&i| {
        let c = u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(128) as i32;
        format!("{:02X}", (c + delta).clamp(0, 255))
    }).collect();
    Some(format!("#{out}"))
}

fn apply_custom_theme(state: &GitLoomState, cx: &mut App) {
    apply_custom_theme_colors(&state.settings.custom_theme, cx);
}

fn apply_custom_theme_colors(t: &gitloom_core::settings::CustomTheme, cx: &mut App) {
    let mut theme = Theme::global(cx).clone();
    if let Some(c) = hex(&t.background) { theme.colors.background = c; }
    if let Some(c) = hex(&t.panel) { theme.colors.tab_bar = c; theme.colors.group_box = c; }
    if let Some(c) = hex(&t.accent) { theme.colors.accent = c; theme.colors.primary = c; }
    if let Some(c) = hex(&t.text) { theme.colors.foreground = c; }
    if let Some(c) = hex(&t.button) { theme.colors.button = c; }
    if let Some(c) = hex(&t.border) { theme.colors.border = c; }
    cx.set_global(theme);
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            gpui_kit::component::set_icon_resolver(cx, |path, _| Some(path.into()));
            Theme::change(ThemeMode::Dark, None, cx);
            let dirty = Arc::new(AtomicBool::new(false));
            let wake = dirty.clone();
            let watch_dirty = dirty.clone();
            let bounds = Bounds::centered(None, size(px(1280.), px(760.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui_kit::gpui::TitlebarOptions {
                        title: Some("GitLoom".into()),
                        appears_transparent: false,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let commit_input = cx.new(|cx| TextareaState::new(window, cx));
                    let prompt_input = cx.new(|cx| InputState::new(window, cx));
                    let app = cx.new(|cx| GitLoomApp {
                        state: GitLoomState::new(cx, dirty),
                        theme: ThemeMode::Dark,
                        commit_input: commit_input.clone(),
                        prompt_input: prompt_input.clone(),
                        pending_theme: None,
                        pending_custom_theme: false,
                        pending_font_size: true,
                        last_saved_tab: String::new(),
                    });
                    // custom theme applied on render
                    let weak = app.downgrade();
                    let commit_ref = commit_input.clone();
                    cx.subscribe(&commit_input, move |_, ev: &InputEvent, cx| {
                        if let InputEvent::Change = ev {
                            if let Some(app) = weak.upgrade() {
                                let value = commit_ref.read(cx).value().to_string();
                                app.update(cx, |this, _| this.state.commit_message = value);
                            }
                        }
                    }).detach();
                    let weak = app.downgrade();
                    let prompt_ref = prompt_input.clone();
                    cx.subscribe(&prompt_input, move |_, ev: &InputEvent, cx| {
                        if let Some(app) = weak.upgrade() {
                            match ev {
                                InputEvent::Change => {
                                    let value = prompt_ref.read(cx).value().to_string();
                                    app.update(cx, |this, _| this.state.input = value);
                                }
                                InputEvent::PressEnter { .. } => {
                                    app.update(cx, |this, _| this.state.submit_prompt());
                                }
                                _ => {}
                            }
                        }
                    }).detach();
                    app
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);

            // Only refresh windows when a background Git job or file watcher signals a change.
            let git_dir = std::env::var("GITLOOM_REPOS")
                .ok()
                .and_then(|v| v.split(',').next().map(str::trim).filter(|s| !s.is_empty()).map(std::path::PathBuf::from))
                .map(|p| p.join(".git"));
            cx.spawn(async move |cx| {
                let mut last_mtime: Option<std::time::SystemTime> = None;
                loop {
                    cx.background_executor().timer(Duration::from_millis(80)).await;
                    if let Some(ref gd) = git_dir {
                        if let Ok(meta) = std::fs::metadata(gd.join("index")) {
                            if let Ok(mt) = meta.modified() {
                                if last_mtime.is_some_and(|prev| prev != mt) {
                                    watch_dirty.store(true, Ordering::Release);
                                }
                                last_mtime = Some(mt);
                            }
                        }
                    }
                    if wake.swap(false, Ordering::AcqRel) {
                        cx.refresh();
                    }
                }
            })
            .detach();
        });
}
