//! GitLoom GPUI frontend — native-feel cross-platform Git client.
//! All Git operations are provided by `gitloom-core` (unchanged).

mod state;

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
    fn tab_btn(&self, tab: Tab, icon: Icon, cx: &Context<Self>) -> Button {
        let active = self.state.active_tab == tab;
        let accent = Theme::global(cx).colors.primary;
        Button::new(format!("tool-tab-{}", tab as u8))
            .icon(icon)
            .ghost()
            .w(px(44.))
            .h(px(34.))
            .when(active, |b| b.bg(accent.opacity(0.18)).border_l_2().border_color(accent))
            .on_click(cx.listener(move |this, _, _, _| this.state.active_tab = tab))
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
    fn tool_btn(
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

    fn icon(name: IconName) -> Icon {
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
        let rail: gpui_kit::gpui::AnyElement = div().flex().flex_col().w(px(48.)).items_center().gap_px().py_1()
            .bg(panel).border_r_1().border_color(border)
            .children({
                let mut items: Vec<gpui_kit::gpui::AnyElement> = Vec::with_capacity(11);
                items.push(self.tab_btn(Tab::Commit, Self::icon(IconName::GitCommitHorizontal), cx).into_any_element());
                items.push(self.tab_btn(Tab::Log, Self::icon(IconName::GitBranch), cx).into_any_element());
                items.push(self.tab_btn(Tab::Branches, Self::icon(IconName::GitFork), cx).into_any_element());
                items.push(self.tab_btn(Tab::Worktree, Self::icon(IconName::FolderOpen), cx).into_any_element());
                items.push(self.tab_btn(Tab::Stashes, Self::icon(IconName::Archive), cx).into_any_element());
                items.push(self.tab_btn(Tab::Tags, Self::icon(IconName::Tag), cx).into_any_element());
                items.push(self.tab_btn(Tab::Remotes, Self::icon(IconName::Globe), cx).into_any_element());
                items.push(self.tab_btn(Tab::Submodules, Self::icon(IconName::Boxes), cx).into_any_element());
                items.push(self.tab_btn(Tab::PullRequests, Self::icon(IconName::GitPullRequest), cx).into_any_element());
                items.push(self.tab_btn(Tab::Console, Self::icon(IconName::SquareTerminal), cx).into_any_element());
                items.push(self.tab_btn(Tab::Settings, Self::icon(IconName::Settings), cx).into_any_element());
                items
            })
            .into_any_element();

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
            .child(self.state.notice.clone().unwrap_or_default().into_any_element())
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
                    ("Light".into(), "theme:light"), ("Dark".into(), "theme:dark"),
                    ("A-".into(), "font:-"), ("A+".into(), "font:+"),
                    ("Find Action".into(), "find_action"),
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
                        .child(self.icon_btn("prompt-x", Self::icon(IconName::X), cx, |this| { this.state.prompt = None }).into_any_element()).into_any_element())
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
                        .child(self.icon_btn("confirm-x", Self::icon(IconName::X), cx, |this| { this.state.confirm = None }).into_any_element()).into_any_element())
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
        match self.state.active_tab {
            Tab::Commit => self.render_commit(cx, panel, border, fg, accent).into_any_element(),
            Tab::Log => self.render_log(cx, panel, border, accent).into_any_element(),
            Tab::Branches => self.render_branches(cx, panel, border, accent).into_any_element(),
            Tab::Worktree => self.render_worktree(cx, panel, border).into_any_element(),
            Tab::Stashes => self.render_stashes(cx, panel, border, accent).into_any_element(),
            Tab::Tags => self.render_tags(cx, panel, border, accent).into_any_element(),
            Tab::Remotes => self.render_remotes(cx, panel, border, accent).into_any_element(),
            Tab::Submodules => self.render_submodules(cx, panel, border, accent).into_any_element(),
            Tab::PullRequests => self.render_pull_requests(cx, panel, border).into_any_element(),
            Tab::Console => self.render_console(cx, panel, border, fg, accent).into_any_element(),
            Tab::Settings => self
                .render_settings(window, cx, panel, border, fg, accent)
                .into_any_element(),
        }
    }

    fn render_commit(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let changes = &self.state.changes;
        let staged: Vec<_> = changes.iter().filter(|c| c.staged).collect();
        let unstaged: Vec<_> = changes.iter().filter(|c| !c.staged).collect();
        let selected = self.state.selected_change.as_ref().map(|c| c.path.clone());
        let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
        // IDEA Commit tree: grouped by changelist / staging state, tight 24px rows
        if self.state.settings.staging_area && !staged.is_empty() {
            rows.push(self.section_header("Staged Changes", staged.len(), cx, accent));
            for c in &staged { rows.push(self.change_row(c, selected.as_deref(), cx, accent)); }
        }
        if !unstaged.is_empty() {
            rows.push(self.section_header("Changes", unstaged.len(), cx, accent));
            for c in &unstaged { rows.push(self.change_row(c, selected.as_deref(), cx, accent)); }
        }
        if changes.is_empty() {
            rows.push(div().p_3().text_xs().text_color(fg.opacity(0.55)).child(tr("No local changes")).into_any_element());
        }
        let list: gpui_kit::gpui::AnyElement = div().flex().flex_col().children(rows).into_any_element();

        // IDEA compact toolbar: Commit | New Changelist ... | refresh icons
        let toolbar: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_1().h(px(30.)).px_2()
            .bg(panel).border_b_1().border_color(border)
            .child(self.action_tool_btn("stage-all", tr("Stage All"), "stage_all", cx).into_any_element())
            .child(self.action_tool_btn("unstage-all", tr("Unstage All"), "unstage_all", cx).into_any_element())
            .child(div().flex_1().into_any_element())
            .child(self.tool_btn("new-cl", tr("New Changelist"), cx, |this| { this.state.action("prompt:new_changelist") }).into_any_element())
            .into_any_element();

        // IDEA commit message area at the bottom of the left pane
        let msg_pane: gpui_kit::gpui::AnyElement = div().flex().flex_col().flex_shrink_0().gap_1().p_2()
            .border_t_1().border_color(border)
            .child(div().flex().items_center().gap_2().h(px(20.))
                .child(div().text_xs().text_color(fg.opacity(0.75)).child(tr("Commit Message")).into_any_element())
                .child(div().flex_1().into_any_element())
                .child(self.action_tool_btn("stage-sel", tr("Stage"), "stage", cx).into_any_element())
                .child(self.action_tool_btn("unstage-sel", tr("Unstage"), "unstage", cx).into_any_element())
                .into_any_element())
            .child(Textarea::new(&self.commit_input).bordered(true).h(px(84.)).into_any_element())
            .child(div().flex().gap_1()
                .child(self.tool_btn("commit", tr("Commit"), cx, |this| { this.state.action("commit") }).primary().into_any_element())
                .child(self.tool_btn("commit-push", tr("Commit and Push"), cx, |this| { this.state.action("commit_push") }).into_any_element())
                .into_any_element())
            .into_any_element();

        let left: gpui_kit::gpui::AnyElement = div().flex().flex_col().w(px(420.)).flex_shrink_0().border_r_1().border_color(border)
            .child(toolbar)
            .child(self.render_changelists(cx, panel, border, fg, accent))
            .child(div().id("scroll-1").flex_1().min_h_0().overflow_y_scroll().p_1().child(list).into_any_element())
            .child(msg_pane)
            .into_any_element();

        // IDEA diff viewer header: file name + prev/next change + stage/unstage actions
        let diff_name = self.state.selected_change.as_ref().map(|c| c.display_path()).unwrap_or_default();
        let diff_header: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_1().h(px(30.)).px_2().bg(panel)
            .border_b_1().border_color(border)
            .child(Self::icon(IconName::FileDiff).size(px(14.)))
            .child(div().text_xs().child(diff_name).into_any_element())
            .child(div().flex_1().into_any_element())
            .child(self.action_tool_btn("diff-stage", tr("Stage"), "stage", cx).into_any_element())
            .child(self.action_tool_btn("diff-unstage", tr("Unstage"), "unstage", cx).into_any_element())
            .into_any_element();
        let diff_body = self.render_diff(cx, panel, border, fg, accent);
        div().flex().flex_1().min_w_0()
            .child(left)
            .child(div().flex_1().min_w_0().flex().flex_col().child(diff_header).child(diff_body).into_any_element())
            .into_any_element()
    }

    fn section_header(&self, title: &str, count: usize, cx: &Context<Self>, accent: Hsla) -> gpui_kit::gpui::AnyElement {
        div().flex().items_center().gap_2().h(px(26.)).px_2()
            .child(Self::icon(IconName::ChevronDown).size(px(12.)))
            .child(div().text_xs().text_color(accent).child(format!("{title} ({count})")).into_any_element())
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, _| {}))
            .into_any_element()
    }

    fn render_changelists(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let mut items: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
        for name in &self.state.settings.changelists {
            let count = self.state.changelists.values().filter(|v| v.as_str() == name).count();
            items.push(
                div().flex().items_center().gap_2().h(px(28.)).px_2().rounded_md()
                    .bg(if name == "Default" { accent.opacity(0.12) } else { panel })
                    .child(div().flex_1().child(format!("{name} ({count})")).into_any_element())
                    .when(name != "Default", |d| d.child(
                        self.btn(format!("cl-commit-{name}"), tr("Commit"), cx, {
                            let n = name.clone();
                            move |this| this.state.action(&format!("changelist_commit:{n}"))
                        }).compact().into_any_element()))
                    .into_any_element(),
            );
        }
        div().flex().flex_col().gap_1().px_2().py_1().bg(panel).border_b_1().border_color(border)
            .child(div().flex().items_center().gap_2()
                .child(div().text_xs().text_color(fg.opacity(0.7)).child(tr("Changelist")).into_any_element())
                .child(div().flex_1().into_any_element())
                .child(self.btn("cl-move", tr("Move"), cx, |this| {
                    if this.state.selected_change.is_some() { this.state.action("prompt:changelist_move"); }
                }).compact().into_any_element())
                .child(self.btn("cl-new", "+", cx, |this| { this.state.action("prompt:new_changelist") }).compact().into_any_element())
                .into_any_element())
            .child(div().flex().flex_wrap().gap_1().children(items))
            .into_any_element()
    }

    fn change_row(&self, c: &gitloom_core::model::ChangeEntry, selected: Option<&str>, cx: &Context<Self>, accent: Hsla) -> gpui_kit::gpui::AnyElement {
        let sel = selected == Some(c.path.as_str());
        let (badge, color) = if c.conflicted { ("!", hex("#EF4444").unwrap_or(accent)) }
            else if c.untracked { ("A", hex("#22C55E").unwrap_or(accent)) }
            else if c.deleted { ("D", hex("#EF4444").unwrap_or(accent)) }
            else if c.added { ("A", hex("#22C55E").unwrap_or(accent)) }
            else if c.renamed { ("R", hex("#38BDF8").unwrap_or(accent)) }
            else { ("M", hex("#EAB308").unwrap_or(accent)) };
        div().flex().items_center().gap_2().h(px(24.)).px_2()
            .when(sel, |d| d.bg(accent.opacity(0.22)))
            .child(div().w(px(14.)).flex_shrink_0().text_color(color).child(badge).into_any_element())
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child({
                let p = c.display_path();
                match p.rsplit_once(std::path::MAIN_SEPARATOR) {
                    Some((dir, name)) => format!("{name}  {dir}"),
                    None => p,
                }
            }).into_any_element())
            .on_mouse_down(MouseButton::Left, cx.listener({
                let cc = c.clone();
                move |this, _, _, _| this.state.select_change(cc.clone())
            }))
            .into_any_element()
    }

    fn render_diff(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let mono = Theme::global(cx).mono_font_family.clone();
        let Some(_c) = &self.state.selected_change else {
            return div().flex_1().flex().flex_col().items_center().justify_center().gap_2()
                .text_color(fg.opacity(0.5))
                .child(Self::icon(IconName::FileDiff).size(px(28.)))
                .child(div().text_xs().child(tr("Select a file to view its diff")))
                .into_any_element();
        };
        if self.state.diff.is_none() {
            return div().flex_1().flex().items_center().justify_center()
                .text_color(fg.opacity(0.5)).text_xs().child(tr("Loading..."))
                .into_any_element();
        }
        let diff = self.state.diff.as_ref().unwrap();
        if self.state.diff_empty {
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

    fn render_log(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
        for c in self.state.commits.iter().take(200) {
            rows.push(
                div().flex().items_center().gap_2().h(px(32.)).w(px(1120.)).px_2().rounded_md()
                    .child(div().w(px(84.)).h(px(22.)).text_color(accent).child(c.short_hash().to_string()).into_any_element())
                    .child(div().w(px(600.)).h(px(22.)).whitespace_nowrap().overflow_hidden().child({
                        let subj = if c.subject.chars().count() > 90 { format!("{}…", c.subject.chars().take(88).collect::<String>()) } else { c.subject.clone() };
                        div().whitespace_nowrap().child(subj)
                    }).into_any_element())
                    .child(div().w(px(140.)).h(px(22.)).child(c.author_name.clone()).into_any_element())
                    .child(div().w(px(130.)).h(px(22.)).child(gitloom_core::model::format_log_date(c.author_time)).into_any_element())
                    .on_mouse_down(MouseButton::Left, cx.listener({
                        let h = c.hash.clone();
                        move |this, _, _, _| this.state.action(&format!("checkout_hash:{h}"))
                    }))
                    .into_any_element(),
            );
        }
        let list: gpui_kit::gpui::AnyElement = div().flex().flex_col().gap_1().children(rows).into_any_element();
        div().flex().flex_col().flex_1().min_h_0().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2()
                    .child(div().text_lg().child(tr("Git Log")).into_any_element())
                    .child(div().flex_1().into_any_element())
                    .child(self.action_btn("fetch", tr("Fetch"), "fetch", cx).compact().into_any_element())
                    .child(self.action_btn("pull", tr("Pull"), "pull", cx).compact().into_any_element())
                    .child(self.action_btn("sync", tr("Sync"), "sync", cx).compact().into_any_element())
                    .child(self.btn("log-search", tr("Search"), cx, |this| { this.state.action("prompt:log_filter") }).compact().into_any_element())
                    .child(self.btn("log-clear", "X", cx, |this| { this.state.action("log_filter_clear") }).compact().into_any_element())
                    .into_any_element(),
            )
            .child(
                div().id("scroll-103").flex_1().min_h_0().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll()
                    .child(list)
                    .into_any_element(),
            )
            .into_any_element()
    }

    fn render_branches(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let favs = &self.state.settings.favorite_branches;
        let mut sorted: Vec<_> = self.state.branches.iter().collect();
        sorted.sort_by_key(|b| (!favs.contains(&b.name), b.name.clone()));
        let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
        for b in sorted {
            let fav = favs.contains(&b.name);
            let mut cells: Vec<gpui_kit::gpui::AnyElement> = vec![
                div().w(px(20.)).flex_shrink_0().child(if fav { "*" } else { " " }).into_any_element(),
                div().w(px(90.)).flex_shrink_0().whitespace_nowrap().text_color(accent).child(b.short_head().to_string()).into_any_element(),
                div().w(px(220.)).flex_shrink_0().whitespace_nowrap().child(b.name.clone()).into_any_element(),
                self.btn(format!("fav-br-{}", b.name), if fav { "Unpin" } else { "Pin" }, cx, {
                    let n = b.name.clone();
                    move |this| this.state.action(&format!("favorite_branch:{n}"))
                }).compact().into_any_element(),
            ];
            if !b.current {
                for (tag, label, prefix) in [
                    ("co", tr("Checkout"), "checkout:"),
                    ("merge", tr("Merge"), "merge_branch:"),
                    ("rb", tr("Rebase"), "rebase_onto:"),
                    ("rm", tr("Delete"), "delete_branch:"),
                ] {
                    let n = b.name.clone();
                    let p = prefix.to_string();
                    cells.push(
                        self.btn(format!("{tag}-br-{}", b.name), label.clone(), cx, move |this| {
                            this.state.action(&format!("{p}{n}"))
                        }).compact().into_any_element(),
                    );
                }
            }
            rows.push(
                div().flex().items_center().gap_2().h(px(32.)).px_2().rounded_md()
                    .when(b.current, |d| d.bg(accent.opacity(0.2)))
                    .children(cells)
                    .into_any_element(),
            );
        }
        let list: gpui_kit::gpui::AnyElement = div().flex().flex_col().gap_1().children(rows).into_any_element();
        div().flex().flex_col().flex_1().min_h_0().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2().h(px(36.))
                    .child(div().text_lg().child(tr("Branches")).into_any_element())
                    .child(self.btn("new-branch", tr("New Branch"), cx, |this| {
                        this.state.action("prompt:new_branch")
                    }).compact().into_any_element())
                    .child(self.btn("checkout-rev", tr("Checkout Revision"), cx, |this| {
                        this.state.action("prompt:checkout_rev")
                    }).compact().into_any_element())
                    .into_any_element(),
            )
            .child(
                div().id("br-scroll").flex_1().min_h_0().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll().child(list).into_any_element(),
            )
            .into_any_element()
    }

    fn render_worktree(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        div().flex().flex_col().flex_1().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2()
                    .child(div().text_lg().child(tr("Worktree")))
                    .child(div().flex_1())
                    .child(self.btn("wt-add", tr("New Worktree"), cx, |this| {
                        this.state.action("prompt:worktree_add")
                    }).compact())
                    .child(self.action_btn("wt-prune", tr("Prune"), "worktree_prune", cx).compact()),
            )
            .child(
                div().id("scroll-105").flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll()
                    .child(div().flex().flex_col().gap_1().children(
                        self.state.worktrees.iter().map(|w| {
                            div().flex().flex_row().flex_nowrap().items_center().gap_3().h(px(32.)).px_2().rounded_md()
                                .child(div().flex_1().min_w_0().child(w.path.clone()))
                                .child(div().w(px(120.)).child(w.branch.clone().unwrap_or_default()))
                                .when(!w.main, |d| d.child(self.btn(format!("wt-rm-{}", w.path), tr("Remove"), cx, {
                                    let p = w.path.clone();
                                    move |this| this.state.action(&format!("worktree_remove:{p}"))
                                }).compact()))
                        })
                    )),
            ).into_any_element()
}

    fn render_stashes(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        div().flex().flex_col().flex_1().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2()
                    .child(div().text_lg().child(tr("Stash")))
                    .child(div().flex_1())
                    .child(self.btn("stash-new", tr("Stash"), cx, |this| {
                        this.state.action("prompt:stash")
                    }).compact())
                    .child(self.action_btn("stash-pop0", tr("Pop"), "stash_pop", cx).compact())
                    .child(self.action_btn("stash-clear", tr("Clear"), "stash_clear", cx).compact()),
            )
            .child(
                div().id("scroll-106").flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll()
                    .child(div().flex().flex_col().gap_1().children(
                        self.state.stashes.iter().map(|s| {
                            div().flex().flex_row().flex_nowrap().items_center().gap_3().h(px(32.)).px_2().rounded_md()
                                .child(div().w(px(80.)).text_color(accent).child(s.spec()))
                                .child(div().flex_1().min_w_0().child(s.message.clone()))
                                .child(self.btn(format!("st-apply-{}", s.index), tr("Apply"), cx, {
                                    let i = s.index;
                                    move |this| this.state.action(&format!("stash_apply:{i}"))
                                }).compact())
                                .child(self.btn(format!("st-pop-{}", s.index), tr("Pop"), cx, {
                                    let i = s.index;
                                    move |this| this.state.action(&format!("stash_pop:{i}"))
                                }).compact())
                                .child(self.btn(format!("st-drop-{}", s.index), tr("Drop"), cx, {
                                    let i = s.index;
                                    move |this| this.state.action(&format!("stash_drop:{i}"))
                                }).compact())
                        })
                    )),
            ).into_any_element()
}

    fn render_tags(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
        for t in &self.state.tags {
            rows.push(
                div().flex().items_center().gap_3().h(px(32.)).px_2().rounded_md()
                    .child(div().w(px(90.)).h(px(22.)).text_color(accent).child(t.short_commit().to_string()).into_any_element())
                    .child(div().w(px(600.)).h(px(22.)).child(t.name.clone()).into_any_element())
                    .child(self.btn(format!("tag-rm-{}", t.name), tr("Delete"), cx, {
                        let n = t.name.clone();
                        move |this| this.state.action(&format!("delete_tag:{n}"))
                    }).compact().into_any_element())
                    .into_any_element(),
            );
        }
        let list: gpui_kit::gpui::AnyElement = div().flex().flex_col().gap_1().children(rows).into_any_element();
        div().flex().flex_col().flex_1().min_h_0().p_3().gap_2()
            .child(
                div().flex().items_center().gap_3().h(px(36.))
                    .child(div().text_lg().child(tr("Tags")).into_any_element())
                    .child(self.btn("tag-new", tr("New Tag"), cx, |this| { this.state.action("prompt:new_tag") }).compact().into_any_element())
                    .into_any_element(),
            )
            .child(
                div().id("tags-scroll").flex_1().min_h_0().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll()
                    .child(list)
                    .into_any_element(),
            )
            .into_any_element()
    }

    fn render_remotes(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        div().flex().flex_col().flex_1().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2()
                    .child(div().text_lg().child(tr("Remotes")))
                    .child(div().flex_1())
                    .child(self.btn("remote-add", tr("Add Remote"), cx, |this| {
                        this.state.action("prompt:remote_add")
                    }).compact())
                    .child(self.action_btn("fetch", tr("Fetch All"), "fetch", cx).compact()),
            )
            .child(
                div().id("scroll-108").flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll()
                    .child(div().flex().flex_col().gap_1().children(
                        self.state.remotes.iter().map(|r| {
                            div().flex().flex_row().flex_nowrap().items_center().gap_3().h(px(32.)).px_2().rounded_md()
                                .child(div().w(px(90.)).text_color(accent).child(r.name.clone()))
                                .child(div().flex_1().min_w_0().child(r.fetch_url.clone()))
                                .child(self.btn(format!("r-fetch-{}", r.name), tr("Fetch"), cx, {
                                    let n = r.name.clone();
                                    move |this| this.state.action(&format!("remote_fetch:{n}"))
                                }).compact())
                                .child(self.btn(format!("r-rm-{}", r.name), tr("Remove"), cx, {
                                    let n = r.name.clone();
                                    move |this| this.state.action(&format!("remote_remove:{n}"))
                                }).compact())
                        })
                    )),
            ).into_any_element()
}

    fn render_submodules(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        div().flex().flex_col().flex_1().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2()
                    .child(div().text_lg().child(tr("Submodules")))
                    .child(div().flex_1())
                    .child(self.action_btn("sub-update", tr("Update"), "submodule_update", cx).compact())
                    .child(self.action_btn("sub-init", tr("Init"), "submodule_init", cx).compact()),
            )
            .child(
                div().id("scroll-109").flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll()
                    .child(div().flex().flex_col().gap_1().children(
                        self.state.submodules.iter().map(|s| {
                            div().flex().flex_row().flex_nowrap().items_center().gap_3().h(px(32.)).px_2().rounded_md()
                                .child(div().w(px(80.)).text_color(accent).child(s.state.to_string()))
                                .child(div().flex_1().min_w_0().child(s.path.clone()))
                                .child(div().w(px(90.)).child(s.sha.chars().take(9).collect::<String>()))
                                .child(self.btn(format!("sub-u-{}", s.path), tr("Update"), cx, {
                                    let p = s.path.clone();
                                    move |this| this.state.action(&format!("submodule_update:{p}"))
                                }).compact())
                                .child(self.btn(format!("sub-i-{}", s.path), tr("Init"), cx, {
                                    let p = s.path.clone();
                                    move |this| this.state.action(&format!("submodule_init:{p}"))
                                }).compact())
                        })
                    )),
            ).into_any_element()
}

    fn render_pull_requests(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        div().flex().flex_col().flex_1().p_3().gap_2()
            .child(div().text_lg().child(tr("Pull Requests")))
            .child(
                div().id("pr-scroll").flex_1().min_h_0().rounded_lg().border_1().border_color(border).bg(panel).p_4()
                    .overflow_y_scroll()
                    .child(if self.state.pr_list.trim().is_empty() {
                        div().text_sm().child(tr("No pull requests")).into_any_element()
                    } else {
                        div().text_xs().child(self.state.pr_list.clone()).into_any_element()
                    }),
            ).into_any_element()
}

    fn render_console(
        &self,
        cx: &Context<Self>,
        panel: Hsla,
        border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        div().flex().flex_col().flex_1().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2()
                    .child(div().text_lg().child(tr("Console")))
                    .child(div().flex_1())
                    .child(self.btn("console-clear", tr("Clear"), cx, |this| {
                        this.state.console.clear()
                    }).compact()),
            )
            .child(
                div().id("scroll-110").flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_3()
                    .overflow_y_scroll()
                    .child(div().flex().flex_col().gap_1().children(
                        self.state.console.iter().rev().take(300).map(|(is_cmd, line)| {
                            div().text_xs()
                                .text_color(if *is_cmd { accent } else { fg.opacity(0.85) })
                                .child(line.clone())
                        })
                    )),
            ).into_any_element()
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
        let active = self.state.settings_tab.clone();
        let cats = [
            ("appearance", tr("Appearance")),
            ("git", tr("Git")),
            ("languages", tr("Language")),
            ("keymap", tr("Keymap")),
            ("hooks", tr("Hooks & Actions")),
            ("about", tr("About GitLoom")),
        ];
        div().flex().flex_1().min_h_0()
            .child(
                div().flex().flex_col().w(px(184.)).flex_shrink_0().gap_px().py_2()
                    .bg(panel).border_r_1().border_color(border)
                    .children(cats.iter().map(|(id, label)| {
                        let is_active = active == *id;
                        let id_s = *id;
                        Button::new(format!("set-cat-{id_s}"))
                            .ghost()
                            .w(px(168.))
                            .h(px(28.))
                            .justify_start()
                            .icon(Self::icon(icon_path(id_s)))
                            .label(label.clone())
                            .text_xs()
                            .when(is_active, |b| b.bg(accent.opacity(0.22)))
                            .on_click(cx.listener(move |this, _, _, _| {
                                this.state.settings_tab = id_s.to_string();
                                this.state.settings.settings_tab = id_s.to_string();
                                this.state.save_settings();
                            }))
                    })),
            )
            .child(
                div().id("scroll-3").flex_1().overflow_y_scroll().p_4()
                    .child(self.render_settings_body(window, cx, &active, panel, border, fg, accent)),
            ).into_any_element()
}

    fn render_settings_body(
        &self,
        _window: &mut Window,
        cx: &Context<Self>,
        active: &str,
        panel: Hsla,
        border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        match active {
            "appearance" => {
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
                ];
                let current = self.state.settings.custom_theme.preset.clone();
                div().flex().flex_col().gap_4()
                    .child(div().text_lg().child(tr("Appearance")))
                    .child(div().flex().gap_2().items_center()
                        .child(self.btn("theme-dark", tr("Dark"), cx, |this| {
                            this.theme = ThemeMode::Dark;
                            this.pending_theme = Some(ThemeMode::Dark);
                        }))
                        .child(self.btn("theme-light", tr("Light"), cx, |this| {
                            this.theme = ThemeMode::Light;
                            this.pending_theme = Some(ThemeMode::Light);
                        }))
                        .child(div().flex_1())
                        .child(div().text_xs().child(format!("{}: {}", tr("Font size"), self.state.settings.font_size)))
                        .child(self.btn("font-smaller", "A-", cx, |this| {
                            this.state.settings.font_size = (this.state.settings.font_size - 1.0).max(10.0);
                            this.state.save_settings();
                            this.pending_font_size = true;
                        }).compact())
                        .child(self.btn("font-bigger", "A+", cx, |this| {
                            this.state.settings.font_size = (this.state.settings.font_size + 1.0).min(20.0);
                            this.state.save_settings();
                            this.pending_font_size = true;
                        }).compact()))
                    .child(div().text_sm().child(tr("Theme")))
                    .child(div().flex().flex_col().gap_2().children(presets.chunks(3).enumerate().map(|(r, chunk)| {
                        div().flex().gap_2().children(chunk.iter().enumerate().map(|(k, (id, name, bg, pan, acc, txt, brd, is_light))| {
                            let is_cur = current == *id;
                            let fg_c = if *is_light { "#1E1F22" } else { "#E5E7EB" };
                            let idx = r * 3 + k;
                            Button::new(format!("preset-{idx}"))
                                .w(px(176.))
                                .h(px(44.))
                                .rounded_md()
                                .border_2()
                                .border_color(if is_cur { accent } else { border })
                                .bg(hex(bg).unwrap_or(panel))
                                .text_color(hex(fg_c).unwrap_or(fg))
                                .label(name.to_string())
                                .on_click(cx.listener({
                                    let id = id.to_string();
                                    let bg = bg.to_string();
                                    let pan = pan.to_string();
                                    let acc = acc.to_string();
                                    let txt = txt.to_string();
                                    let brd = brd.to_string();
                                    move |this, _, _, _| {
                                        this.state.settings.custom_theme.preset = id.clone();
                                        this.state.settings.custom_theme.background = bg.clone();
                                        this.state.settings.custom_theme.panel = pan.clone();
                                        this.state.settings.custom_theme.accent = acc.clone();
                                        this.state.settings.custom_theme.text = txt.clone();
                                        this.state.settings.custom_theme.button = pan.clone();
                                        this.state.settings.custom_theme.border = brd.clone();
                                        this.state.save_settings();
                                        this.pending_custom_theme = true;
                                    }
                                }))
                        }))
                    })))
                    .child(
                        div().flex().items_center().gap_3()
                            .child(self.btn("bg-image-browse", tr("Background image"), cx, |this| {
                                if let Some(path) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                                    this.state.settings.custom_theme.background_image = Some(path.display().to_string());
                                    this.state.save_settings();
                                }
                            }).compact())
                            .child(div().text_xs().child(self.state.settings.custom_theme.background_image.clone().unwrap_or_else(|| "None".into())))
                            .child(self.btn("bg-image-clear", "X", cx, |this| {
                                this.state.settings.custom_theme.background_image = None;
                                this.state.save_settings();
                            }).compact())
                    )
                    .child(div().flex().items_center().gap_3()
                        .child(format!("{}: {:.2}", tr("Opacity"), self.state.settings.custom_theme.background_opacity))
                        .child(self.btn("bg-op-minus", "-", cx, |this| {
                            this.state.settings.custom_theme.background_opacity = (this.state.settings.custom_theme.background_opacity - 0.05).max(0.0);
                            this.state.save_settings();
                        }).compact())
                        .child(self.btn("bg-op-plus", "+", cx, |this| {
                            this.state.settings.custom_theme.background_opacity = (this.state.settings.custom_theme.background_opacity + 0.05).min(1.0);
                            this.state.save_settings();
                        }).compact()))
                    .child(div().text_xs().text_color(fg.opacity(0.6)).child(tr("Custom RGB colors")))
                    .child(color_row("bg-color", tr("Background"), self.state.settings.custom_theme.background.as_str(), cx, |this, v| {
                        this.state.settings.custom_theme.background = v;
                        this.state.save_settings();
                        this.pending_custom_theme = true;
                    }))
                    .child(color_row("panel-color", tr("Panel"), self.state.settings.custom_theme.panel.as_str(), cx, |this, v| {
                        this.state.settings.custom_theme.panel = v;
                        this.state.save_settings();
                        this.pending_custom_theme = true;
                    }))
                    .child(color_row("accent-color", tr("Accent"), self.state.settings.custom_theme.accent.as_str(), cx, |this, v| {
                        this.state.settings.custom_theme.accent = v;
                        this.state.save_settings();
                        this.pending_custom_theme = true;
                    }))
                    .child(color_row("text-color", tr("Text"), self.state.settings.custom_theme.text.as_str(), cx, |this, v| {
                        this.state.settings.custom_theme.text = v;
                        this.state.save_settings();
                        this.pending_custom_theme = true;
                    }))
                    .child(color_row("button-color", tr("Button"), self.state.settings.custom_theme.button.as_str(), cx, |this, v| {
                        this.state.settings.custom_theme.button = v;
                        this.state.save_settings();
                        this.pending_custom_theme = true;
                    }))
                    .child(color_row("border-color", tr("Border"), self.state.settings.custom_theme.border.as_str(), cx, |this, v| {
                        this.state.settings.custom_theme.border = v;
                        this.state.save_settings();
                        this.pending_custom_theme = true;
                    }))
                    .into_any_element()
            }
            "languages" => {
                let langs = [
                    (Lang::Zh, "简体中文"),
                    (Lang::ZhTw, "繁體中文"),
                    (Lang::En, "English"),
                    (Lang::Ja, "日本語"),
                    (Lang::Ko, "한국어"),
                    (Lang::Fr, "Français"),
                    (Lang::De, "Deutsch"),
                    (Lang::Ru, "Русский"),
                    (Lang::Es, "Español"),
                    (Lang::Pt, "Português"),
                ];
                div().flex().flex_col().gap_3()
                    .child(div().text_lg().child(tr("Language")))
                    .child(div().flex().flex_wrap().w(px(560.)).gap_3().children(langs.iter().map(|(l, label)| {
                        let cur = self.state.settings.lang == *l;
                        let lv = *l;
                        Button::new(format!("lang-{lv:?}"))
                            .w(px(170.))
                            .h(px(36.))
                            .label(*label)
                            .when(cur, |b| b.bg(accent.opacity(0.2)))
                            .on_click(cx.listener(move |this, _, _, _| {
                                this.state.settings.lang = lv;
                                this.state.save_settings();
                            }))
                    })))
                    .into_any_element()
            }
            "git" => div().flex().flex_col().gap_3()
                .child(div().text_lg().child(tr("Git")))
                .child(div().flex().items_center().gap_3()
                    .child(div().w(px(160.)).child(tr("Git executable:")))
                    .child(div().flex_1().child(self.state.settings.git_path.clone().unwrap_or_else(|| "git".to_string())))
                    .child(self.btn("edit-git-path", "Edit", cx, |this| { this.state.action("prompt:git_path") }).compact()))
                .child(div().flex().items_center().gap_3()
                    .child(div().w(px(160.)).child(tr("Proxy:")))
                    .child(div().flex_1().child(self.state.settings.proxy.clone().unwrap_or_default()))
                    .child(self.btn("edit-proxy", "Edit", cx, |this| { this.state.action("prompt:proxy") }).compact()))
                .child(div().flex().items_center().gap_3()
                    .child(div().w(px(160.)).child(tr("SSH key:")))
                    .child(div().flex_1().child(self.state.settings.ssh_key.clone().unwrap_or_default()))
                    .child(self.btn("edit-ssh", "Edit", cx, |this| { this.state.action("prompt:ssh_key") }).compact()))
                .child(div().flex().flex_col().gap_2()
                    .child(self.btn("toggle-signoff", format!("{}: {}", tr("Sign-off"), self.state.settings.sign_off), cx, |this| { this.state.action("toggle:sign_off") }).compact())
                    .child(self.btn("toggle-cred", format!("{}: {}", tr("Credential prompt"), self.state.settings.credential_prompt), cx, |this| { this.state.action("toggle:credential_prompt") }).compact()))
                .child(self.btn("git-save-defaults", tr("OK"), cx, |this| {
                    this.state.rebuild_service();
                    this.state.save_settings();
                }))
                .into_any_element(),
            "keymap" => div().flex().flex_col().gap_3()
                .child(div().flex().items_center().gap_3()
                    .child(div().text_lg().child(tr("Keymap")))
                    .child(self.btn("keymap-add", tr("Edit"), cx, |this| { this.state.action("prompt:keymap_edit") }).compact()))
                .child(div().text_xs().child("action=Ctrl+Key (e.g. commit=Ctrl+K)"))
                .child(
                    div().flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_3()
                        .child(div().flex().flex_col().gap_2().children(
                            self.state.settings.keymap.iter().map(|(k, v)| {
                                let conflict = gitloom_core::settings::conflicting_action(&self.state.settings.keymap, k, v);
                                div().flex().items_center().gap_3().h(px(28.))
                                    .child(div().flex_1().child(k.clone()).into_any_element())
                                    .child(div().w(px(140.)).text_color(accent).child(v.clone()).into_any_element())
                                    .child(div().w(px(28.)).text_color(if conflict.is_some() { hex("#EF4444").unwrap_or(accent) } else { hex("#22C55E").unwrap_or(accent) })
                                        .child(if conflict.is_some() { "X" } else { "OK" }).into_any_element())
                            })
                        )),
                )
                .into_any_element(),
            "hooks" => div().flex().flex_col().gap_3()
                .child(div().text_lg().child(tr("Hooks & Actions")))
                .child(div().flex().items_center().gap_3()
                    .child(div().w(px(200.)).child(tr("Pre-commit hook")))
                    .child(div().flex_1().child(self.state.settings.pre_commit_hook.clone().unwrap_or_default()))
                    .child(self.btn("edit-hook-pre", "Edit", cx, |this| { this.state.action("prompt:hook_pre") }).compact()))
                .child(div().flex().items_center().gap_3()
                    .child(div().w(px(200.)).child(tr("Post-commit hook")))
                    .child(div().flex_1().child(self.state.settings.post_commit_hook.clone().unwrap_or_default()))
                    .child(self.btn("edit-hook-post", "Edit", cx, |this| { this.state.action("prompt:hook_post") }).compact()))
                .child(div().text_sm().child(tr("Custom actions")))
                .child(self.btn("add-action", tr("Add"), cx, |this| { this.state.action("prompt:custom_action") }).compact())
                .child(div().flex().flex_col().gap_1().children(
                    self.state.settings.custom_actions.iter().map(|(k, v)| {
                        div().flex().items_center().gap_3().h(px(28.))
                            .child(div().w(px(160.)).child(k.clone()).into_any_element())
                            .child(div().flex_1().child(v.clone()).into_any_element())
                            .child(self.btn(format!("run-act-{k}"), "Run", cx, {
                                let key = k.clone();
                                move |this| this.state.action(&format!("run_script:{key}"))
                            }).compact().into_any_element())
                    })
                ))
                .child(div().flex().flex_col().gap_1()
                    .child(self.btn("toggle-staging", format!("{}: {}", tr("Staging area"), self.state.settings.staging_area), cx, |this| { this.state.action("toggle:staging_area") }).compact())
                    .child(self.btn("toggle-side", format!("{}: {}", tr("Side-by-side"), self.state.settings.side_by_side), cx, |this| { this.state.action("toggle:side_by_side") }).compact())
                    .child(self.btn("toggle-syntax", format!("{}: {}", tr("Syntax highlighting"), self.state.settings.syntax_highlight), cx, |this| { this.state.action("toggle:syntax_highlight") }).compact()))
                .into_any_element(),
            _ => div().flex().flex_col().gap_3()
                .child(div().text_xl().child("GitLoom"))
                .child(div().text_sm().child(format!("{} {}", tr("Version"), env!("CARGO_PKG_VERSION"))))
                .child(div().text_sm().child("Apache-2.0  ·  Native GPUI frontend"))
                .child(self.btn("about-repo", "GitHub: yiqiui/gitloom", cx, |_| {
                    let _ = std::process::Command::new("cmd").args(["/C", "start", "", "https://github.com/yiqiui/gitloom"]).spawn();
                }).compact())
                .child(self.btn("about-releases", tr("Releases"), cx, |_| {
                    let _ = std::process::Command::new("cmd").args(["/C", "start", "", "https://github.com/yiqiui/gitloom/releases"]).spawn();
                }).compact())
                .child(div().text_xs().text_color(fg.opacity(0.7)).child(tr("Changelog")))
                .child(div().text_xs().text_color(fg.opacity(0.7)).child("0.2.0: GPUI migration, native Lucide icons, full Git views"))
                .into_any_element(),
        }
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

fn hex(s: &str) -> Option<Hsla> {
    let c = Rgba::try_from(s).ok()?;
    Some(c.into())
}

fn color_row(
    id: &str,
    label: impl Into<SharedString>,
    value: &str,
    cx: &Context<GitLoomApp>,
    apply: impl Fn(&mut GitLoomApp, String) + 'static,
) -> impl IntoElement {
    let label = label.into();
    let apply = std::rc::Rc::new(apply);
    let apply_minus = apply.clone();
    let apply_plus = apply.clone();
    div().flex().items_center().gap_3().h(px(30.))
        .child(div().w(px(110.)).child(label.clone()))
        .child(
            div().w(px(160.)).h(px(24.)).rounded_md().border_1()
                .border_color(Theme::global(cx).colors.border)
                .bg(hex(&value).unwrap_or(Theme::global(cx).colors.accent))
                .child(div().px_2().child(value.to_string())),
        )
        .child(Button::new(format!("{id}-minus")).label("-").compact()
            .on_click(cx.listener({
                let v = value.to_string();
                move |this, _, _, _| {
                    if let Some(adj) = shift_hex(&v, -16) { apply_minus(this, adj); }
                }
            })))
        .child(Button::new(format!("{id}-plus")).label("+").compact()
            .on_click(cx.listener({
                let v = value.to_string();
                move |this, _, _, _| {
                    if let Some(adj) = shift_hex(&v, 16) { apply_plus(this, adj); }
                }
            })))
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
