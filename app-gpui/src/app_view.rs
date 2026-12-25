//! Unified Git client views (GitHub Desktop / IDEA Git tool window pattern).
//! - No outer div click handlers overlapping inner Buttons (zero event swallowing).
//! - Full-width master-detail layouts, never narrow cards floating in black space.
//! - Commit click selects commit (never detaches HEAD).

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, button::{Button, ButtonVariants}};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::theme::Theme;
use gpui_kit::gpui::{Context, ElementId, Hsla, SharedString, Window, div, px};
use gpui_kit::prelude::*;
use gpui_kit::component::scroll::ScrollableElement;

use gitloom_core::i18n::{tr, trf};

use crate::{GitLoomApp, hex, state::Tab};

pub fn icon(name: IconName, size: f32) -> gpui_kit::component::Icon {
    Icon::new(name).size(px(size))
}

/// Flat toolbar button that always dispatches through Button's native on_click.
pub fn tbtn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &Context<GitLoomApp>,
    f: impl Fn(&mut GitLoomApp) + 'static,
) -> Button {
    Button::new(id)
        .label(label)
        .ghost()
        .h(px(26.))
        .px_2()
        .text_xs()
        .on_click(cx.listener(move |this, _, _, _| f(this)))
}

fn action_btn(id: impl Into<ElementId>, label: impl Into<SharedString>, key: &'static str, cx: &Context<GitLoomApp>) -> Button {
    tbtn(id, label, cx, move |this| this.state.action(key))
}

/// Renders a full-width list of rows. `render_row` returns plain elements with buttons on the right;
/// clicking a row body is done by a dedicated `Button` with `.text(...)` variant (native click, no conflict).
pub fn render_main(app: &GitLoomApp, window: &mut Window, cx: &Context<GitLoomApp>, bg: Hsla, panel: Hsla, border: Hsla, fg: Hsla, accent: Hsla) -> gpui_kit::gpui::AnyElement {
    if app.state.repo.is_none() {
        return render_welcome(app, cx, panel, border, fg, accent);
    }
    if let Some(repo) = &app.state.repo {
        let _ = repo;
    }
    match app.state.active_tab {
        Tab::Commit => render_commit_page(app, window, cx, bg, panel, border, fg, accent),
        Tab::Settings => crate::settings_ui::render_settings(app, window, cx, panel, border, fg, accent),
        Tab::Log => render_log_page(app, window, cx, bg, panel, border, fg, accent),
        Tab::Branches => render_sidebar_group_page(app, cx, "branches", panel, border, fg, accent),
        Tab::Worktree => render_list_page(app, cx, "worktrees", panel, border, fg, accent),
        Tab::Stashes => render_sidebar_group_page(app, cx, "stashes", panel, border, fg, accent),
        Tab::Tags => render_sidebar_group_page(app, cx, "tags", panel, border, fg, accent),
        Tab::Remotes => render_list_page(app, cx, "remotes", panel, border, fg, accent),
        Tab::Submodules => render_list_page(app, cx, "submodules", panel, border, fg, accent),
        Tab::PullRequests => render_prs_page(app, cx, panel, border, fg, accent),
        Tab::Console => render_console_page(app, cx, panel, border, fg, accent),
    }
}

fn render_welcome(app: &GitLoomApp, cx: &Context<GitLoomApp>, panel: Hsla, border: Hsla, fg: Hsla, accent: Hsla) -> gpui_kit::gpui::AnyElement {
    let recent: Vec<_> = app.state.settings.open_repos.iter().take(8).cloned().collect();
    let mut recent_rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    for r in recent {
        let r2 = r.clone();
        recent_rows.push(
            div().flex().items_center().gap_3().h(px(36.)).px_3().rounded_md()
                .child(icon(IconName::FolderGit2, 15.).text_color(accent))
                .child(div().flex_1().text_xs().child(r2.clone()))
                .child(
                    Button::new(format!("recent-{r2}")).label(tr("Open")).ghost().text_xs().h(px(24.))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.state.open_repo(std::path::PathBuf::from(r2.clone()));
                        })),
                )
                .into_any_element(),
        );
    }
    div().flex_1().size_full().flex().flex_col().items_center().justify_center()
        .bg(Theme::global(cx).colors.background)
        .child(
            div().flex().flex_col().items_center().gap_4().w(px(560.)).p_6()
                .child(div().flex().items_center().gap_3()
                    .child(icon(IconName::GitBranch, 32.).text_color(accent))
                    .child(div().text_xl().child("GitLoom")))
                .child(div().text_xs().text_color(fg.opacity(0.6)).child(tr("Open a repository to get started")))
                .child(
                    div().flex().gap_3().mt_2()
                        .child(
                            Button::new("welcome-open").label(tr("Open Repository")).primary().h(px(34.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                        this.state.open_repo(dir);
                                    }
                                })),
                        )
                        .child(
                            Button::new("welcome-clone").label(tr("Clone...")).ghost().border_1().border_color(border).h(px(34.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.state.action("prompt:clone_url");
                                })),
                        )
                        .child(
                            Button::new("welcome-init").label(tr("Init")).ghost().border_1().border_color(border).h(px(34.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.state.action("prompt:create_repo");
                                })),
                        ),
                )
                .when(!recent_rows.is_empty(), |d| {
                    d.child(
                        div().flex().flex_col().w_full().mt_3().rounded_lg().bg(panel).border_1().border_color(border).p_3()
                            .child(div().text_xs().text_color(fg.opacity(0.6)).mb_2().child(tr("Recent Repositories")))
                            .children(recent_rows),
                    )
                }),
        )
        .into_any_element()
}

fn render_commit_page(
    app: &GitLoomApp,
    _window: &Window,
    cx: &Context<GitLoomApp>,
    bg: Hsla,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let changes = &app.state.changes;
    let staged: Vec<_> = changes.iter().filter(|c| c.staged).collect();
    let unstaged: Vec<_> = changes.iter().filter(|c| !c.staged).collect();
    let selected = app.state.selected_change.as_ref().map(|c| c.path.clone());

    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    if !staged.is_empty() {
        rows.push(group_header("Staged", staged.len(), panel, fg, accent));
        for c in &staged { rows.push(file_row(c, selected.as_deref(), cx, accent)); }
    }
    if !unstaged.is_empty() {
        rows.push(group_header("Unstaged", unstaged.len(), panel, fg, accent));
        for c in &unstaged { rows.push(file_row(c, selected.as_deref(), cx, accent)); }
    }
    if rows.is_empty() {
        rows.push(
            div().flex().flex_col().items_center().justify_center().py_8().gap_2()
                .child(icon(IconName::Check, 22.).text_color(hex("#22C55E").unwrap_or(accent)))
                .child(div().text_xs().text_color(fg.opacity(0.6)).child(tr("No local changes")))
                .into_any_element(),
        );
    }

    // Left toolbar: pure action buttons (no outer click handler)
    let left_toolbar = div().flex().items_center().gap_1().h(px(34.)).px_2().bg(panel).border_b_1().border_color(border)
        .child(tbtn("btn-stage-all", tr("Stage All"), cx, |this| { this.state.action("stage_all"); }))
        .child(tbtn("btn-unstage-all", tr("Unstage All"), cx, |this| { this.state.action("unstage_all"); }))
        .child(div().flex_1())
        .child(tbtn("btn-new-cl", "+", cx, |this| { this.state.action("prompt:new_changelist"); }))
        .into_any_element();

    // Changelist bar: compact single row per changelist, click button selects filter
    let mut cl_bar: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    cl_bar.push(
        div().flex().items_center().gap_2().h(px(26.)).px_2().border_b_1().border_color(border.opacity(0.5)).bg(panel)
            .child(div().text_xs().text_color(fg.opacity(0.6)).child(tr("Changelist")))
            .child(div().flex_1())
            .child(tbtn("cl-move", tr("Move"), cx, |this| {
                if this.state.selected_change.is_some() { this.state.action("prompt:changelist_move"); }
            }))
            .child(tbtn("cl-new", "+", cx, |this| { this.state.action("prompt:new_changelist"); }))
            .into_any_element(),
    );
    let names = app.state.settings.changelists.clone();
    let total_cl = names.len();
    for (i, name) in names.into_iter().enumerate() {
        let count = app.state.changelists.values().filter(|v| v.as_str() == name).count();
        let n2 = name.clone();
        cl_bar.push(
            div().flex().items_center().gap_2().h(px(26.)).px_3()
                .when(i + 1 < total_cl, |d| d.border_b_1().border_color(border.opacity(0.3)))
                .child(icon(IconName::List, 12.).text_color(fg.opacity(0.5)))
                .child(div().flex_1().text_xs().child(format!("{name} ({count})")))
                .when(name != "Default", |d| {
                    d.child(tbtn(format!("cl-commit-{n2}"), tr("Commit"), cx, move |this| {
                        this.state.action(&format!("changelist_commit:{n2}"));
                    }))
                })
                .into_any_element(),
        );
    }
    // Note: `names` moved in loop above, compute count before loop
    let cl_panel = div().flex().flex_col().children(cl_bar).into_any_element();

    // Commit message pane
    let msg_pane = div().flex().flex_col().flex_shrink_0().gap_2().p_3().bg(panel).border_t_1().border_color(border)
        .child(
            div().flex().items_center().gap_2()
                .child(div().text_xs().text_color(fg.opacity(0.7)).child(tr("Commit Message")))
                .child(div().flex_1())
                .child(tbtn("msg-stage", tr("Stage"), cx, |this| { this.state.action("stage"); }))
                .child(tbtn("msg-unstage", tr("Unstage"), cx, |this| { this.state.action("unstage"); }))
                .into_any_element(),
        )
        .child(Textarea::new(&app.commit_input).bordered(true).h(px(78.)))
        .child(
            div().flex().items_center().gap_2()
                .child(
                    Button::new("btn-commit").label(tr("Commit")).primary().h(px(30.)).px_4().text_xs()
                        .on_click(cx.listener(|this, _, _, _| this.state.action("commit"))),
                )
                .child(tbtn("btn-commit-push", tr("Commit and Push"), cx, |this| this.state.action("commit_push")))
                .into_any_element(),
        )
        .into_any_element();

    let left = div().flex().flex_col().w(px(420.)).flex_shrink_0().bg(panel)
        .child(left_toolbar)
        .child(cl_panel)
        .child(
            div().id("commit-list-scroll").flex_1().min_h_0().overflow_y_scroll().p_1()
                .child(div().flex().flex_col().children(rows)),
        )
        .child(msg_pane)
        .into_any_element();

    // Right Diff panel
    let diff_title = app.state.selected_change.as_ref().map(|c| c.display_path()).unwrap_or_else(|| tr("Diff"));
    let right_header = div().flex().items_center().gap_2().h(px(34.)).px_3().bg(panel).border_b_1().border_color(border)
        .child(icon(IconName::FileDiff, 14.).text_color(accent))
        .child(div().text_xs().child(diff_title))
        .child(div().flex_1())
        .child(tbtn("diff-prev", "↑", cx, |this| { this.state.cycle_selection(-1); }))
        .child(tbtn("diff-next", "↓", cx, |this| { this.state.cycle_selection(1); }))
        .child(tbtn("diff-stage", tr("Stage"), cx, |this| { this.state.action("stage"); }))
        .child(tbtn("diff-unstage", tr("Unstage"), cx, |this| { this.state.action("unstage"); }))
        .into_any_element();

    div().flex().flex_1().min_w_0().bg(bg)
        .child(left)
        .child(
            div().flex_1().min_w_0().flex().flex_col()
                .child(right_header)
                .child(crate::render_diff_pane(app, cx, panel, border, fg, accent)),
        )
        .into_any_element()
}

fn group_header(title: &str, count: usize, panel: Hsla, fg: Hsla, accent: Hsla) -> gpui_kit::gpui::AnyElement {
    div().flex().items_center().gap_2().h(px(28.)).px_2().bg(panel)
        .child(icon(IconName::ChevronDown, 12.).text_color(fg.opacity(0.5)))
        .child(div().text_xs().text_color(fg).child(format!("{title} ({count})")))
        .into_any_element()
}

fn file_row(c: &gitloom_core::model::ChangeEntry, selected: Option<&str>, cx: &Context<GitLoomApp>, accent: Hsla) -> gpui_kit::gpui::AnyElement {
    let sel = selected == Some(c.path.as_str());
    let (badge, color) = if c.conflicted { ("!", hex("#F87171").unwrap_or(accent)) }
        else if c.added || c.untracked { ("A", hex("#4ADE80").unwrap_or(accent)) }
        else if c.deleted { ("D", hex("#F87171").unwrap_or(accent)) }
        else if c.renamed { ("R", hex("#38BDF8").unwrap_or(accent)) }
        else { ("M", hex("#FBBF24").unwrap_or(accent)) };
    // Row body is a full-width Button (variant ghost) so click always fires cleanly, plus side buttons separate.
    let (name, dir) = match c.display_path().rsplit_once(std::path::MAIN_SEPARATOR) {
        Some((d, n)) => (n.to_string(), d.to_string()),
        None => (c.display_path(), String::new()),
    };
    let path_label = if dir.is_empty() { name } else { format!("{name}  ·  {dir}") };
    let cc = c.clone();
    div().flex().items_center().h(px(28.)).px_1()
        .child(
            Button::new(format!("row-{}", c.path.clone()))
                .label(path_label)
                .ghost()
                .justify_start()
                .flex_1()
                .h(px(26.))
                .text_xs()
                .when(sel, |b| b.bg(accent.opacity(0.2)))
                .prefix(icon_s(badge, color))
                .on_click(cx.listener(move |this, _, _, _| this.state.select_change(cc.clone()))),
        )
        .into_any_element()
}

fn icon_s(text: &str, color: Hsla) -> gpui_kit::gpui::AnyElement {
    div().w(px(18.)).text_xs().text_color(color).child(text.to_string()).into_any_element()
}

// Extension for adding a prefix widget into Button via children
trait ButtonPrefix {
    fn prefix(self, child: gpui_kit::gpui::AnyElement) -> Button;
}
impl ButtonPrefix for Button {
    fn prefix(self, child: gpui_kit::gpui::AnyElement) -> Button {
        use gpui_kit::gpui::ParentElement;
        self.child(child)
    }
}

fn render_log_page(
    app: &GitLoomApp,
    _window: &Window,
    cx: &Context<GitLoomApp>,
    bg: Hsla,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    // Left: commit list (full height). Right: selected commit details + changed files + diff.
    let selected = app.state.selected_commit.as_ref().map(|c| c.hash.clone());
    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    if app.state.commits.is_empty() {
        rows.push(empty_state(IconName::GitCommitHorizontal, tr("No commits")));
    } else {
        for c in app.state.commits.iter().take(150) {
            let sel = selected.as_deref() == Some(c.hash.as_str());
            let short = c.short_hash().to_string();
            let subject = c.subject.clone();
            let author = c.author_name.clone();
            let date = gitloom_core::model::format_log_date(c.author_time);
            let hash = c.hash.clone();
            let cc = c.clone();
            let cell = div().flex().flex_col().gap_px().w_full()
                .child(
                    div().flex().items_center().gap_2()
                        .child(div().w(px(76.)).flex_shrink_0().text_xs().text_color(accent).child(short))
                        .child(div().flex_1().min_w_0().text_xs().whitespace_nowrap().overflow_hidden().child(subject))
                        .into_any_element(),
                )
                .child(
                    div().flex().gap_3()
                        .child(div().text_xs().text_color(fg.opacity(0.5)).child(author))
                        .child(div().text_xs().text_color(fg.opacity(0.4)).child(date))
                        .into_any_element(),
                )
                .into_any_element();
            rows.push(
                Button::new(format!("commit-row-{hash}"))
                    .label("")
                    .ghost()
                    .rounded_md()
                    .h(px(48.))
                    .when(sel, |b| b.bg(accent.opacity(0.2)))
                    .on_click(cx.listener(move |this, _, _, _| this.state.select_commit(cc.clone())))
                    .child(cell)
                    .into_any_element(),
            );
        }
    }

    let toolbar = div().flex().items_center().gap_2().h(px(34.)).px_2().bg(panel).border_b_1().border_color(border)
        .child(action_btn("log-fetch", tr("Fetch"), "fetch", cx))
        .child(action_btn("log-pull", tr("Pull"), "pull", cx))
        .child(action_btn("log-push", tr("Push"), "push", cx))
        .child(action_btn("log-sync", tr("Sync"), "sync", cx))
        .child(div().flex_1())
        .child(action_btn("log-search", tr("Search"), "prompt:log_filter", cx))
        .child(action_btn("log-filter-clear", tr("Clear"), "log_filter_clear", cx))
        .into_any_element();

    let left_list = div().flex().flex_col().w(px(500.)).flex_shrink_0().bg(panel)
        .child(toolbar)
        .child(
            div().id("log-list-scroll").flex_1().min_h_0().overflow_y_scroll().p_1()
                .child(div().flex().flex_col().gap_px().children(rows)),
        )
        .into_any_element();

    // Right detail pane
    let detail: gpui_kit::gpui::AnyElement = match &app.state.selected_commit {
        None => div().flex_1().flex().flex_col().items_center().justify_center().gap_2()
            .child(icon(IconName::GitCommitHorizontal, 32.).text_color(fg.opacity(0.3)))
            .child(div().text_xs().text_color(fg.opacity(0.5)).child(tr("Select a commit to see details")))
            .into_any_element(),
        Some(c) => {
            let mut file_rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
            for fc in &app.state.commit_files {
                let path = fc.path.clone();
                let status = fc.status;
                let hash = c.hash.clone();
                file_rows.push(
                    div().flex().items_center().gap_2().h(px(28.)).px_2()
                        .child(
                            Button::new(format!("cf-{hash}-{path}"))
                                .label(format!("{status}  {path}"))
                                .ghost().justify_start().text_xs().h(px(26.))
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.state.select_commit_file(hash.clone(), path.clone(), status);
                                })),
                        )
                        .into_any_element(),
                );
            }
            div().flex_1().min_w_0().flex().flex_col()
                .child(
                    div().flex().flex_col().gap_2().p_3().bg(panel).border_b_1().border_color(border)
                        .child(div().text_sm().child(c.subject.clone()))
                        .child(div().flex().gap_3().text_xs().text_color(fg.opacity(0.6))
                            .child(format!("{} <{}>", c.author_name, c.author_email))
                            .child(gitloom_core::model::format_date_time(c.author_time))
                            .child(c.short_hash().to_string()))
                        .into_any_element(),
                )
                .child(
                    div().id("commit-files-scroll").h(px(160.)).overflow_y_scroll().p_2().bg(panel)
                        .child(div().flex().flex_col().children(file_rows)),
                )
                .child(crate::render_diff_pane(app, cx, panel, border, fg, accent))
                .into_any_element()
        }
    };

    div().flex().flex_1().min_w_0().bg(bg)
        .child(left_list)
        .child(detail)
        .into_any_element()
}

fn empty_state(ic: IconName, label: String) -> gpui_kit::gpui::AnyElement {
    div().flex().flex_col().items_center().justify_center().py_8().gap_2()
        .child(icon(ic, 24.))
        .child(div().text_xs().child(label))
        .into_any_element()
}

fn render_sidebar_group_page(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    group: &str,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let title = match group {
        "branches" => tr("Branches"),
        "tags" => tr("Tags"),
        _ => tr("Stash"),
    };
    let (subtitle, add_label, add_key) = match group {
        "branches" => (tr("Local and remote branches"), Some(tr("New Branch")), "prompt:new_branch"),
        "tags" => (tr("Tags"), Some(tr("New Tag")), "prompt:new_tag"),
        _ => (tr("Stash"), Some(tr("Stash")), "prompt:stash"),
    };
    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    match group {
        "branches" => {
            let favs = app.state.settings.favorite_branches.clone();
            let mut bs: Vec<_> = app.state.branches.iter().collect();
            bs.sort_by_key(|b| (!favs.contains(&b.name), b.name.clone()));
            for b in bs {
                let n = b.name.clone();
                let cur = b.current;
                let fav = favs.contains(&b.name);
                let remote = b.is_remote;
                let mut right: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
                if !cur {
                    right.push(tbtn(format!("br-co-{n}"), tr("Checkout"), cx, {
                        let n2 = n.clone(); move |this| this.state.action(&format!("checkout:{n2}"))
                    }).into_any_element());
                    if !remote {
                        right.push(tbtn(format!("br-mg-{n}"), tr("Merge"), cx, {
                            let n2 = n.clone(); move |this| this.state.action(&format!("merge_branch:{n2}"))
                        }).into_any_element());
                        right.push(tbtn(format!("br-rb-{n}"), tr("Rebase"), cx, {
                            let n2 = n.clone(); move |this| this.state.action(&format!("rebase_onto:{n2}"))
                        }).into_any_element());
                        right.push(tbtn(format!("br-del-{n}"), tr("Delete"), cx, {
                            let n2 = n.clone(); move |this| this.state.action(&format!("delete_branch:{n2}"))
                        }).into_any_element());
                    }
                }
                right.push(tbtn(format!("br-fav-{n}"), if fav { "★" } else { "☆" }, cx, {
                    let n2 = n.clone(); move |this| this.state.action(&format!("favorite_branch:{n2}"))
                }).into_any_element());
                rows.push(item_row(
                    n.clone(),
                    format!("{}{}", if cur { "● " } else { "   " }, n),
                    Some(b.short_head().to_string()),
                    if cur { accent.opacity(0.16) } else { panel },
                    right, cx,
                ));
            }
        }
        "tags" => {
            for t in &app.state.tags {
                let n = t.name.clone();
                let short = t.short_commit().to_string();
                let n2 = n.clone();
                rows.push(item_row(n.clone(), n, Some(short), panel,
                    vec![tbtn(format!("tag-del-{n2}"), tr("Delete"), cx, move |this| {
                        this.state.action(&format!("delete_tag:{n2}"))
                    }).into_any_element()], cx));
            }
        }
        _ => {
            for s in &app.state.stashes {
                let idx = s.index;
                let label = format!("{}  {}", s.spec(), s.message);
                rows.push(item_row(s.spec(), label, None, panel, vec![
                    tbtn(format!("st-ap-{idx}"), tr("Apply"), cx, move |this| { this.state.action(&format!("stash_apply:{idx}")); }).into_any_element(),
                    tbtn(format!("st-pp-{idx}"), tr("Pop"), cx, move |this| { this.state.action(&format!("stash_pop:{idx}")); }).into_any_element(),
                    tbtn(format!("st-dp-{idx}"), tr("Drop"), cx, move |this| { this.state.action(&format!("stash_drop:{idx}")); }).into_any_element(),
                ], cx));
            }
        }
    }
    if rows.is_empty() {
        rows.push(empty_state(IconName::Folder, tr("No items")));
    }
    let mut bar = div().flex().items_center().gap_2().h(px(34.)).px_2().bg(panel).border_b_1().border_color(border)
        .child(div().text_xs().text_color(fg.opacity(0.6)).child(subtitle));
    if let Some(al) = add_label {
        let ak: String = add_key.to_string();
        bar = bar.child(div().flex_1()).child(tbtn("grp-add", al, cx, move |this| { this.state.action(&ak); }));
    }
    div().flex().flex_col().flex_1().min_w_0().bg(panel)
        .child(bar.into_any_element())
        .child(div().id("grp-scroll").flex_1().min_h_0().overflow_y_scroll().p_1().child(div().flex().flex_col().children(rows)))
        .into_any_element()
}

fn item_row(
    key: String,
    label: String,
    right_text: Option<String>,
    bg: Hsla,
    actions: Vec<gpui_kit::gpui::AnyElement>,
    _cx: &Context<GitLoomApp>,
) -> gpui_kit::gpui::AnyElement {
    div().flex().items_center().gap_3().h(px(34.)).px_3().rounded_md().bg(bg)
        .child(div().flex_1().text_xs().overflow_hidden().whitespace_nowrap().child(label))
        .when_some(right_text, |d, t| d.child(div().text_xs().text_color(Hsla { a: 0.6, ..bg }).child(t)))
        .children(actions)
        .into_any_element()
}

fn render_list_page(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    which: &str,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let title = match which {
        "worktrees" => tr("Worktree"),
        "remotes" => tr("Remotes"),
        _ => tr("Submodules"),
    };
    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    match which {
        "worktrees" => {
            for w in &app.state.worktrees {
                let p = w.path.clone();
                let label = format!("{}{}", if w.main { "★  " } else { "     " }, w.path);
                rows.push(item_row(p.clone(), label, w.branch.clone(), panel, vec![
                    tbtn(format!("wt-rm-{p}"), tr("Remove"), cx, move |this| { this.state.action(&format!("worktree_remove:{p}")); }).into_any_element(),
                ], cx));
            }
        }
        "remotes" => {
            for r in &app.state.remotes {
                let n = r.name.clone();
                let label = format!("{}   {}", n, r.fetch_url);
                rows.push(item_row(n.clone(), label, None, panel, vec![
                    tbtn(format!("rm-f-{n}"), tr("Fetch"), cx, {
                        let n2 = n.clone(); move |this| this.state.action(&format!("remote_fetch:{n2}"))
                    }).into_any_element(),
                    tbtn(format!("rm-d-{n}"), tr("Remove"), cx, {
                        let n2 = n.clone(); move |this| this.state.action(&format!("remote_remove:{n2}"))
                    }).into_any_element(),
                ], cx));
            }
        }
        _ => {
            for s in &app.state.submodules {
                let p = s.path.clone();
                rows.push(item_row(p.clone(), format!("{}  ({})", s.path, s.state), Some(s.sha.chars().take(9).collect::<String>()), panel, vec![
                    tbtn(format!("sm-u-{p}"), tr("Update"), cx, move |this| { this.state.action(&format!("submodule_update:{p}")); }).into_any_element(),
                ], cx));
            }
        }
    }
    if rows.is_empty() {
        rows.push(empty_state(IconName::Folder, tr("No items")));
    }
    let bar = div().flex().items_center().gap_2().h(px(34.)).px_2().bg(panel).border_b_1().border_color(border)
        .child(action_btn("list-refresh", tr("Refresh"), "refresh", cx))
        .when(which == "worktrees", |d| d.child(action_btn("wt-new", tr("New Worktree"), "prompt:worktree_add", cx)))
        .when(which == "remotes", |d| d.child(action_btn("rm-new", tr("Add Remote"), "prompt:remote_add", cx)))
        .when(which == "submodules", |d| d.child(action_btn("sm-all-upd", tr("Update"), "submodule_update", cx)))
        .into_any_element();
    div().flex().flex_col().flex_1().min_w_0().bg(panel)
        .child(
            div().flex().items_center().h(px(34.)).px_3().bg(panel).border_b_1().border_color(border)
                .child(div().text_sm().child(title.clone()))
                .child(div().flex_1())
                .child(bar),
        )
        .child(div().id("list-page-scroll").flex_1().min_h_0().overflow_y_scroll().p_1().child(div().flex().flex_col().children(rows)))
        .into_any_element()
}

fn render_prs_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, panel: Hsla, border: Hsla, fg: Hsla, _accent: Hsla) -> gpui_kit::gpui::AnyElement {
    let body = if app.state.pr_list.trim().is_empty() {
        empty_state(IconName::GitPullRequest, tr("No pull requests"))
    } else {
        div().flex().flex_col().p_3().text_xs().children(
            app.state.pr_list.lines().map(|l| div().py_1().child(l.to_string()).into_any_element()).collect::<Vec<_>>()
        ).into_any_element()
    };
    div().flex().flex_col().flex_1().min_w_0().bg(panel)
        .child(
            div().flex().items_center().gap_2().h(px(34.)).px_2().bg(panel).border_b_1().border_color(border)
                .child(div().text_xs().child(tr("Pull Requests")))
                .child(action_btn("pr-refresh", tr("Refresh"), "refresh", cx))
                .into_any_element(),
        )
        .child(div().id("prs-scroll").flex_1().min_h_0().overflow_y_scroll().child(body))
        .into_any_element()
}

fn render_console_page(app: &GitLoomApp, cx: &Context<GitLoomApp>, panel: Hsla, border: Hsla, fg: Hsla, accent: Hsla) -> gpui_kit::gpui::AnyElement {
    let rows: Vec<_> = app.state.console.iter().rev().take(400).map(|(is_cmd, line)| {
        div().px_3().py_px().text_xs()
            .text_color(if *is_cmd { accent } else { fg.opacity(0.85) })
            .whitespace_nowrap()
            .child(line.clone())
            .into_any_element()
    }).collect::<Vec<_>>();
    div().flex().flex_col().flex_1().min_w_0().bg(panel)
        .child(
            div().flex().items_center().gap_2().h(px(34.)).px_2().bg(panel).border_b_1().border_color(border)
                .child(div().text_xs().child(tr("Console")))
                .child(div().flex_1())
                .child(tbtn("console-clear", tr("Clear"), cx, |this| this.state.console.clear()))
                .into_any_element(),
        )
        .child(div().id("console-scroll").flex_1().min_h_0().overflow_y_scroll().p_2()
            .child(if rows.is_empty() { empty_state(IconName::Terminal, tr("No commands executed yet")) } else { div().flex().flex_col().children(rows).into_any_element() }))
        .into_any_element()
}
