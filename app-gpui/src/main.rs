//! GitLoom GPUI frontend — native-feel cross-platform Git client.
//! All Git operations are provided by `gitloom-core` (unchanged).

mod state;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::Button;
use gpui_kit::component::Icon;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::gpui::{
    App, Bounds, Context, DispatchPhase, ElementId, Entity, Hsla, IntoElement, KeyDownEvent, MouseButton, Render, Rgba, SharedString, Window,
    WindowBounds, WindowOptions, div, hsla, px, size,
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
            .label("X")
            .compact()
            .on_click(cx.listener(move |this, _, _, _| f(this)))
    }

    fn tab_btn(&self, tab: Tab, icon: Icon, cx: &Context<Self>) -> Button {
        let active = self.state.active_tab == tab;
        let accent = Theme::global(cx).colors.primary;
        Button::new(format!("tool-tab-{}", tab as u8))
            .icon(icon)
            .label(tab.label())
            .when(active, |b| b.bg(accent.opacity(0.2)))
            .on_click(cx.listener(move |this, _, _, _| this.state.active_tab = tab))
    }

    fn icon(name: IconName) -> Icon {
        Icon::new(name).size(px(16.))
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
        if std::mem::take(&mut self.pending_custom_theme) {
            apply_custom_theme(&self.state, cx);
        }
        let (bg, panel, border, fg, accent) = self.chrome(cx);
        let header: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_2().h(px(40.)).px_3()
            .bg(panel).border_b_1().border_color(border)
            .child(div().text_sm().child("GitLoom").into_any_element())
            .child(self.btn("menu-git", tr("Git"), cx, |_| {}).into_any_element())
            .child(self.btn("menu-view", tr("View"), cx, |_| {}).into_any_element())
            .child(self.btn("menu-help", tr("Help"), cx, |_| {}).into_any_element())
            .child(div().flex_1().into_any_element())
            .child(self.btn("btn-open", tr("Open"), cx, |this| { this.state.action("prompt:open_repo") }).into_any_element())
            .child(self.action_btn("btn-refresh", tr("Refresh"), "refresh", cx).into_any_element())
            .child(self.btn("toggle-theme", "Theme", cx, |this| {
                this.theme = if this.theme.is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
                this.pending_theme = Some(this.theme);
            }).into_any_element())
            .into_any_element();
        let rail_items: Vec<gpui_kit::gpui::AnyElement> = vec![
            self.tab_btn(Tab::Commit, Self::icon(IconName::GitCommitHorizontal), cx).into_any_element(),
            self.tab_btn(Tab::Log, Self::icon(IconName::GitBranch), cx).into_any_element(),
            self.tab_btn(Tab::Branches, Self::icon(IconName::GitFork), cx).into_any_element(),
            self.tab_btn(Tab::Worktree, Self::icon(IconName::FolderOpen), cx).into_any_element(),
            self.tab_btn(Tab::Stashes, Self::icon(IconName::Archive), cx).into_any_element(),
            self.tab_btn(Tab::Tags, Self::icon(IconName::Tag), cx).into_any_element(),
            self.tab_btn(Tab::Remotes, Self::icon(IconName::Globe), cx).into_any_element(),
            self.tab_btn(Tab::Submodules, Self::icon(IconName::Boxes), cx).into_any_element(),
            self.tab_btn(Tab::PullRequests, Self::icon(IconName::GitPullRequest), cx).into_any_element(),
            self.tab_btn(Tab::Console, Self::icon(IconName::SquareTerminal), cx).into_any_element(),
            self.tab_btn(Tab::Settings, Self::icon(IconName::Settings), cx).into_any_element(),
        ];
        let rail: gpui_kit::gpui::AnyElement = div().flex().flex_col().w(px(134.)).gap_1().p_2()
            .bg(panel).border_r_1().border_color(border)
            .children(rail_items)
            .into_any_element();
        let content = self.render_tab(window, cx, panel, border, fg, accent);
        let body: gpui_kit::gpui::AnyElement = div().flex().flex_1().min_h_0()
            .child(rail)
            .child(content)
            .into_any_element();
        let status: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_3().h(px(28.)).px_3()
            .bg(panel).border_t_1().border_color(border).text_xs()
            .child(self.state.status_text().into_any_element())
            .child(div().flex_1().into_any_element())
            .child(self.state.notice.clone().unwrap_or_default().into_any_element())
            .into_any_element();
        let dialog: gpui_kit::gpui::AnyElement = if let Some((title, _, _)) = self.state.prompt.clone() {
            div().absolute().inset_0().flex().items_center().justify_center()
                .bg(Hsla { a: 0.65, ..bg })
                .child(div().w(px(460.)).rounded_lg().border_1().border_color(border)
                    .bg(panel).p_4().flex().flex_col().gap_3()
                    .child(div().flex().items_center()
                        .child(div().flex_1().child(title).into_any_element())
                        .child(self.btn("prompt-x", "X", cx, |this| { this.state.prompt = None }).compact().into_any_element()).into_any_element())
                    .child(Input::new(&self.prompt_input).bordered(true).into_any_element())
                    .child(div().flex().gap_2().justify_end()
                        .child(self.btn("prompt-cancel", tr("Cancel"), cx, |this| { this.state.prompt = None }).into_any_element())
                        .child(self.btn("prompt-ok", tr("OK"), cx, |this| { this.state.submit_prompt() }).into_any_element())
                        .into_any_element()))
                .into_any_element()
        } else if let Some((title, body, _)) = self.state.confirm.clone() {
            div().absolute().inset_0().flex().items_center().justify_center()
                .bg(Hsla { a: 0.65, ..bg })
                .child(div().w(px(460.)).rounded_lg().border_1().border_color(border)
                    .bg(panel).p_4().flex().flex_col().gap_3()
                    .child(div().flex().items_center()
                        .child(div().flex_1().child(title).into_any_element())
                        .child(self.btn("confirm-x", "X", cx, |this| { this.state.confirm = None }).compact().into_any_element()).into_any_element())
                    .child(div().text_sm().child(body).into_any_element())
                    .child(div().flex().gap_2().justify_end()
                        .child(self.btn("confirm-cancel", tr("Cancel"), cx, |this| { this.state.confirm = None }).into_any_element())
                        .child(self.btn("confirm-yes", tr("OK"), cx, |this| { this.state.confirm_yes() }).into_any_element())
                        .into_any_element()))
                .into_any_element()
        } else {
            div().into_any_element()
        };
        div().flex().flex_col().size_full().bg(bg).text_color(fg)
            .child(header)
            .child(body)
            .child(status)
            .child(dialog)
            .into_any_element()
    }
}

impl GitLoomApp {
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
        if self.state.settings.staging_area && !staged.is_empty() {
            rows.push(div().text_xs().text_color(fg.opacity(0.6)).child(tr("Staged Changes")).into_any_element());
            for c in &staged { rows.push(self.change_row(c, selected.as_deref(), cx, accent)); }
        }
        if !unstaged.is_empty() {
            rows.push(div().text_xs().text_color(fg.opacity(0.6)).child(tr("Changes")).into_any_element());
            for c in &unstaged { rows.push(self.change_row(c, selected.as_deref(), cx, accent)); }
        }
        if changes.is_empty() {
            rows.push(div().p_4().text_color(fg.opacity(0.6)).child(tr("No local changes")).into_any_element());
        }
        let list: gpui_kit::gpui::AnyElement = div().flex().flex_col().gap_1().children(rows).into_any_element();
        let list_header: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_2().h(px(36.)).px_3().bg(panel)
            .border_b_1().border_color(border)
            .child(format!("{} ({})", tr("Commit"), changes.len()).into_any_element())
            .child(div().flex_1().into_any_element())
            .child(self.btn("new-cl", tr("New Changelist"), cx, |this| { this.state.action("prompt:new_changelist") }).compact().into_any_element())
            .child(self.action_btn("stage-all", tr("Stage All"), "stage_all", cx).compact().into_any_element())
            .child(self.action_btn("unstage-all", tr("Unstage All"), "unstage_all", cx).compact().into_any_element())
            .into_any_element();
        let msg_pane: gpui_kit::gpui::AnyElement = div().flex().flex_col().flex_shrink_0().gap_2().h(px(200.)).p_2()
            .border_t_1().border_color(border)
            .child(div().flex().items_center()
                .child(div().flex_1().text_xs().child(tr("Commit Message")).into_any_element())
                .child(self.action_btn("stage-sel", tr("Stage"), "stage", cx).compact().into_any_element())
                .child(self.action_btn("unstage-sel", tr("Unstage"), "unstage", cx).compact().into_any_element())
                .into_any_element())
            .child(Textarea::new(&self.commit_input).bordered(true).h(px(72.)).into_any_element())
            .child(div().flex().gap_2()
                .child(self.action_btn("commit", tr("Commit"), "commit", cx).into_any_element())
                .child(self.action_btn("commit-push", tr("Commit and Push"), "commit_push", cx).into_any_element())
                .into_any_element())
            .into_any_element();
        let left: gpui_kit::gpui::AnyElement = div().flex().flex_col().w(px(440.)).border_r_1().border_color(border)
            .child(list_header)
            .child(div().id("scroll-1").flex_1().min_h_0().overflow_y_scroll().p_2().child(list).into_any_element())
            .child(msg_pane)
            .into_any_element();
        let diff_header: gpui_kit::gpui::AnyElement = div().flex().items_center().gap_2().h(px(36.)).px_3().bg(panel)
            .border_b_1().border_color(border)
            .child(self.state.selected_change.as_ref().map(|c| c.display_path()).unwrap_or_else(|| tr("Diff")).into_any_element())
            .child(div().flex_1().into_any_element())
            .child(self.action_btn("diff-stage", tr("Stage"), "stage", cx).compact().into_any_element())
            .child(self.action_btn("diff-unstage", tr("Unstage"), "unstage", cx).compact().into_any_element())
            .into_any_element();
        let diff_body = self.render_diff(cx, panel, border, fg, accent);
        div().flex().flex_1().min_w_0()
            .child(left)
            .child(div().flex_1().min_w_0().flex().flex_col().child(diff_header).child(diff_body).into_any_element())
            .into_any_element()
    }

    fn change_row(&self, c: &gitloom_core::model::ChangeEntry, selected: Option<&str>, cx: &Context<Self>, accent: Hsla) -> gpui_kit::gpui::AnyElement {
        let sel = selected == Some(c.path.as_str());
        let badge = if c.conflicted { "C" } else if c.untracked { "?" } else if c.deleted { "D" } else if c.added { "A" } else if c.renamed { "R" } else { "M" };
        div().flex().items_center().gap_2().h(px(28.)).px_3().rounded_md()
            .when(sel, |d| d.bg(accent.opacity(0.18)))
            .child(div().w(px(16.)).text_color(accent).child(badge).into_any_element())
            .child(div().flex_1().min_w_0().child(c.display_path().to_string()).into_any_element())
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
        _border: Hsla,
        fg: Hsla,
        accent: Hsla,
    ) -> gpui_kit::gpui::AnyElement {
        let Some(_c) = &self.state.selected_change else {
            return div().flex_1().flex().items_center().justify_center()
                .text_color(fg.opacity(0.6))
                .child(tr("Select a file to view its diff"))
                .into_any_element();
        };
        if self.state.diff.is_none() {
            return div().flex_1().flex().items_center().justify_center()
                .text_color(fg.opacity(0.6)).child(tr("Loading..."))
                .into_any_element();
        }
        let diff = self.state.diff.as_ref().unwrap();
        if self.state.diff_empty {
            return div().flex_1().flex().items_center().justify_center()
                .text_color(fg.opacity(0.6)).child(tr("No differences"))
                .into_any_element();
        }
        let total: usize = diff.hunks.iter().map(|h| h.lines.len()).sum();
        if total > 600 {
            return div().flex_1().flex().items_center().justify_center()
                .child(format!("Diff too large: {total} lines")).into_any_element();
        }
        let mut rows = Vec::new();
        for h in &diff.hunks {
            rows.push(
                div().px_3().py_1().bg(accent.opacity(0.1)).text_xs()
                    .child(format!("@@ -{} +{} @@", h.old_start, h.new_start)),
            );
            for l in &h.lines {
                let color = match l.kind {
                    gitloom_core::diff::LineKind::Add => hsla(0.38, 0.55, 0.28, 1.0),
                    gitloom_core::diff::LineKind::Delete => hsla(0.01, 0.55, 0.26, 1.0),
                    gitloom_core::diff::LineKind::Context => panel,
                };
                let sign = match l.kind {
                    gitloom_core::diff::LineKind::Add => "+",
                    gitloom_core::diff::LineKind::Delete => "-",
                    gitloom_core::diff::LineKind::Context => " ",
                };
                rows.push(
                    div().flex().px_3().h(px(20.)).bg(color).text_xs()
                        .child(div().w(px(44.)).text_color(fg.opacity(0.5))
                            .child(format!("{}{}",
                                l.old_no.map(|n| n.to_string()).unwrap_or_default(),
                                l.new_no.map(|n| n.to_string()).unwrap_or_default())))
                        .child(div().w(px(14.)).child(sign))
                        .child(div().flex_1().whitespace_nowrap().child(l.text.clone())),
                );
            }
        }
        div().id("scroll-2").flex_1().overflow_y_scroll().p_2()
            .child(div().flex().flex_col().gap_px().children(rows))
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
        div().flex().flex_col().flex_1().p_3().gap_2()
            .child(
                div().flex().items_center().gap_2().h(px(36.))
                    .child(div().text_lg().child(tr("Branches")))
                    .child(div().flex_1())
                    .child(self.btn("new-branch", tr("New Branch"), cx, |this| {
                        this.state.action("prompt:new_branch")
                    }).compact())
                    .child(self.btn("checkout-rev", tr("Checkout Revision"), cx, |this| {
                        this.state.action("prompt:checkout_rev")
                    }).compact()),
            )
            .child(
                div().id("scroll-104").flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_2()
                    .overflow_y_scroll()
                    .child(div().flex().flex_col().gap_1().children(
                        self.state.branches.iter().map(|b| {
                            div().flex().items_center().gap_2().h(px(30.)).px_2().rounded_md()
                                .when(b.current, |d| d.bg(accent.opacity(0.18)))
                                .child(if b.current { Self::icon(IconName::Check).into_any_element() } else { div().w(px(14.)).into_any_element() })
                                .child(div().w(px(76.)).text_color(accent).child(b.short_head().to_string()))
                                .child(div().flex_1().min_w_0().child(b.name.clone()))
                                .child(div().flex().gap_1()
                                    .when(!b.current, |d| d.child(self.btn(format!("co-br-{}", b.name), tr("Checkout"), cx, {
                                        let n = b.name.clone();
                                        move |this| this.state.action(&format!("checkout:{n}"))
                                    }).compact()))
                                    .when(!b.is_remote, |d| d.child(self.btn(format!("rm-br-{}", b.name), tr("Delete"), cx, {
                                        let n = b.name.clone();
                                        move |this| this.state.action(&format!("delete_branch:{n}"))
                                    }).compact())))
                        })
                    )),
            ).into_any_element()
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
                div().flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_4()
                    .child(self.state.remotes.first()
                        .map(|r| r.fetch_url.clone())
                        .unwrap_or_else(|| tr("No remotes configured"))),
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
                div().flex().flex_col().w(px(190.)).flex_shrink_0().gap_1().p_2()
                    .bg(panel).border_r_1().border_color(border)
                    .children(cats.iter().map(|(id, label)| {
                        let is_active = active == *id;
                        let id_s = *id;
                        Button::new(format!("set-cat-{id_s}"))
                            .w(px(168.))
                            .h(px(32.))
                            .justify_start()
                            .icon(Self::icon(icon_path(id_s)))
                            .label(label.clone())
                            .when(is_active, |b| b.bg(accent.opacity(0.2)))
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
                    ("midnight", "Midnight", "#0F1B24", "#162733", "#2DD4BF"),
                    ("nord", "Nord", "#2E3440", "#3B4252", "#88C0D0"),
                    ("dracula", "Dracula", "#282A36", "#343746", "#BD93F9"),
                    ("solarized", "Solarized", "#002B36", "#073642", "#2AA198"),
                    ("gruvbox", "Gruvbox", "#282828", "#32302F", "#FABD2F"),
                    ("github", "GitHub", "#0D1117", "#161B22", "#58A6FF"),
                    ("monokai", "Monokai", "#272822", "#34352F", "#A6E22E"),
                    ("tokyo", "Tokyo Night", "#1A1B26", "#24283B", "#7AA2F7"),
                    ("light", "Paper", "#FFFFFF", "#F5F6F8", "#2563EB"),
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
                        }).compact())
                        .child(self.btn("font-bigger", "A+", cx, |this| {
                            this.state.settings.font_size = (this.state.settings.font_size + 1.0).min(20.0);
                            this.state.save_settings();
                        }).compact()))
                    .child(div().text_sm().child(tr("Theme")))
                    .child(div().flex().flex_col().gap_2().children(presets.chunks(3).enumerate().map(|(r, chunk)| {
                        div().flex().gap_3().children(chunk.iter().enumerate().map(|(k, (id, name, bg, pan, acc))| {
                            let is_cur = current == *id;
                            let fg_c = if *id == "light" { "#111111" } else { "#E5E7EB" };
                            let idx = r * 3 + k;
                            Button::new(format!("preset-{idx}"))
                                .w(px(230.))
                                .h(px(56.))
                                .rounded_lg()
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
                                    move |this, _, _, _| {
                                        this.state.settings.custom_theme.preset = id.clone();
                                        this.state.settings.custom_theme.background = bg.clone();
                                        this.state.settings.custom_theme.panel = pan.clone();
                                        this.state.settings.custom_theme.accent = acc.clone();
                                        this.state.save_settings();
                                        this.pending_custom_theme = true;
                                    }
                                }))
                        }))
                    })))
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
                    .child(div().w(px(150.)).child(tr("Git executable:")))
                    .child(self.state.settings.git_path.clone().unwrap_or_else(|| "git".to_string())))
                .child(div().flex().items_center().gap_3()
                    .child(div().w(px(150.)).child(tr("Proxy:")))
                    .child(self.state.settings.proxy.clone().unwrap_or_default()))
                .child(div().flex().items_center().gap_3()
                    .child(div().w(px(150.)).child(tr("SSH key:")))
                    .child(self.state.settings.ssh_key.clone().unwrap_or_default()))
                .child(self.btn("git-save-defaults", tr("OK"), cx, |this| {
                    this.state.rebuild_service();
                    this.state.save_settings();
                }))
                .into_any_element(),
            "keymap" => div().flex().flex_col().gap_3()
                .child(div().text_lg().child(tr("Keymap")))
                .child(
                    div().flex_1().rounded_lg().border_1().border_color(border).bg(panel).p_3()
                        .child(div().flex().flex_col().gap_2().children(
                            self.state.settings.keymap.iter().map(|(k, v)| {
                                let conflict = gitloom_core::settings::conflicting_action(&self.state.settings.keymap, k, v);
                                div().flex().items_center().gap_3().h(px(28.))
                                    .child(div().flex_1().child(k.clone()).into_any_element())
                                    .child(div().w(px(140.)).text_color(accent).child(v.clone()).into_any_element())
                                    .child(div().w(px(24.)).child(if conflict.is_some() { "X" } else { "OK" }).into_any_element())
                            })
                        )),
                )
                .into_any_element(),
            "hooks" => div().flex().flex_col().gap_3()
                .child(div().text_lg().child(tr("Hooks & Actions")))
                .child(div().text_sm().child(format!("{}: {}", tr("Pre-commit hook"), self.state.settings.pre_commit_hook.clone().unwrap_or_default())))
                .child(div().text_sm().child(format!("{}: {}", tr("Post-commit hook"), self.state.settings.post_commit_hook.clone().unwrap_or_default())))
                .child(div().text_xs().text_color(fg.opacity(0.6)).child(format!("{}: {}", tr("Custom actions"), self.state.settings.custom_actions.len())))
                .into_any_element(),
            _ => div().flex().flex_col().gap_3()
                .child(div().text_xl().child("GitLoom"))
                .child(div().text_sm().child(format!("Version {}", env!("CARGO_PKG_VERSION"))))
                .child(div().text_sm().child("Apache-2.0  ·  https://github.com/yiqiui/gitloom"))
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
            let bounds = Bounds::centered(None, size(px(1400.), px(880.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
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
                    let weak = app.downgrade();
                    window.on_key_event(move |event: &KeyDownEvent, phase, _, cx| {
                        if phase != DispatchPhase::Bubble { return; }
                        let k = &event.keystroke;
                        let mut parts = Vec::<String>::new();
                        if k.modifiers.control || k.modifiers.platform { parts.push("Ctrl".into()); }
                        if k.modifiers.shift { parts.push("Shift".into()); }
                        if k.modifiers.alt { parts.push("Alt".into()); }
                        if !k.key.is_empty() { parts.push(k.key.to_uppercase()); }
                        let binding = gitloom_core::settings::normalize_binding(&parts.join("+"));
                        let Some(app) = weak.upgrade() else { return };
                        let action = app.read(cx).state.settings.keymap.iter()
                            .find(|(_, v)| gitloom_core::settings::normalize_binding(v) == binding)
                            .map(|(a, _)| a.clone());
                        if let Some(action) = action {
                            app.update(cx, |this, _| this.state.action(&action));
                        }
                    });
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
