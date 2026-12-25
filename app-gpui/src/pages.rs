//! Unified page layouts for GitLoom GPUI.
//! All pages share the macOS System Settings / WeChat desktop card & list rhythm.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::gpui::{Context, Hsla, MouseButton, SharedString, div, px};
use gpui_kit::prelude::*;
use gpui_kit::component::scroll::ScrollableElement;

use gitloom_core::i18n::tr;

use crate::{GitLoomApp, design, state::Tab};

fn list_card(
    title: &'static str,
    subtitle: Option<&str>,
    rows: Vec<gpui_kit::gpui::AnyElement>,
    toolbar: gpui_kit::gpui::AnyElement,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
) -> gpui_kit::gpui::AnyElement {
    // Split rows into pages of 16 so each card stays a comfortable, bounded height.
    let per_page = 9;
    let total = (rows.len() + per_page - 1) / per_page;
    let total = total.max(1);
    let mut iter = rows.into_iter();
    let mut cards: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    let mut bar = Some(toolbar);
    for i in 0..total {
        let row_items: Vec<_> = iter.by_ref().take(per_page).collect();
        let bar_here = bar.take();
        let body: gpui_kit::gpui::AnyElement = if row_items.is_empty() {
            div().flex().flex_col().items_center().justify_center().h(px(100.))
                .text_xs().text_color(fg.opacity(0.45))
                .child(div().child("Nothing here yet"))
                .into_any_element()
        } else {
            div().flex().flex_col().h(px(324.)).children(row_items).into_any_element()
        };
        cards.push(
            div().flex().flex_col().w(px(design::CARD_W)).rounded_lg().border_1().border_color(border)
                .bg(panel).p_4()
                .child(
                    div().flex().flex_col().gap_px().mb_2()
                        .child(div().text_sm().child(if total > 1 { format!("{} · {}", title, i + 1) } else { title.to_string() }).into_any_element())
                        .when_some(subtitle, |d, sub| {
                            d.child(div().text_xs().text_color(fg.opacity(0.5)).child(sub.to_string()).into_any_element())
                        })
                        .into_any_element(),
                )
                .when_some(bar_here, |d, b| d.child(b))
                .child(body)
                .into_any_element(),
        );
    }
    div().flex().flex_col().gap_3().children(cards).into_any_element()
}

fn list_row(
    cells: Vec<gpui_kit::gpui::AnyElement>,
    selected: bool,
    border: Hsla,
    accent: Hsla,
    idx: usize,
    total: usize,
    on_click: impl Fn(&mut GitLoomApp) + 'static,
    cx: &Context<GitLoomApp>,
) -> gpui_kit::gpui::AnyElement {
    div().flex().items_center().gap_3().h(px(34.)).px_2().rounded_md()
        .bg(if selected { accent.opacity(0.18) } else { Hsla { a: 0.0, h: 0., s: 0., l: 0. } })
        .when(idx + 1 < total, |d| d.border_b_1().border_color(border.opacity(0.4)))
        .children(cells)
        .on_mouse_down(MouseButton::Left, cx.listener(
            move |this, _, _, _| on_click(this)
        ))
        .into_any_element()
}

fn toolbar(actions: Vec<gpui_kit::gpui::AnyElement>) -> gpui_kit::gpui::AnyElement {
    div().flex().items_center().gap_2().pb_2().children(actions).into_any_element()
}

pub fn render_page(
    app: &GitLoomApp,
    tab: Tab,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    match tab {
        Tab::Log => render_log(app, cx, panel, border, fg, accent),
        Tab::Branches => render_branches(app, cx, panel, border, fg, accent),
        Tab::Worktree => render_worktree(app, cx, panel, border, fg, accent),
        Tab::Stashes => render_stashes(app, cx, panel, border, fg, accent),
        Tab::Tags => render_tags(app, cx, panel, border, fg, accent),
        Tab::Remotes => render_remotes(app, cx, panel, border, fg, accent),
        Tab::Submodules => render_submodules(app, cx, panel, border, fg, accent),
        Tab::PullRequests => render_prs(app, cx, panel, border, fg, accent),
        Tab::Console => render_console(app, cx, panel, border, fg, accent),
        _ => div().into_any_element(),
    }
}

fn render_log(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let items: Vec<_> = app.state.commits.iter().take(150).collect();
    let n = items.len();
    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    for (i, c) in items.iter().enumerate() {
        let hash = c.hash.clone();
        rows.push(list_row(
            vec![
                div().w(px(80.)).flex_shrink_0().flex().justify_end().text_xs()
                    .text_color(accent).child(c.short_hash().to_string()).into_any_element(),
                div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap()
                    .text_xs().child(c.subject.clone()).into_any_element(),
                div().w(px(110.)).flex_shrink_0().text_xs().text_color(fg.opacity(0.6))
                    .child(c.author_name.clone()).into_any_element(),
                div().w(px(110.)).flex_shrink_0().text_xs().text_color(fg.opacity(0.45))
                    .child(gitloom_core::model::format_log_date(c.author_time)).into_any_element(),
            ],
            false, border, accent, i, n,
            move |this| this.state.action(&format!("checkout_hash:{hash}")),
            cx,
        ));
    }
    let actions = toolbar(vec![
        app.tool_btn("fetch", tr("Fetch"), cx, |this| { this.state.action("fetch") }).into_any_element(),
        app.tool_btn("pull", tr("Pull"), cx, |this| { this.state.action("pull") }).into_any_element(),
        app.tool_btn("sync", tr("Sync"), cx, |this| { this.state.action("sync") }).into_any_element(),
        div().flex_1().into_any_element(),
        app.tool_btn("log-search", tr("Search"), cx, |this| { this.state.action("prompt:log_filter") }).into_any_element(),
    ]);
    div().flex().flex_col().p_5().gap_3()
        .child(design::page_header(tr("Git Log"), Some("Commit history and branch graph"), vec![], fg))
        .child(list_card("Commits", Some("Click a commit to check it out"), rows, actions, panel, border, fg))
        .into_any_element()
}

fn render_branches(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let favs = &app.state.settings.favorite_branches;
    let mut sorted: Vec<_> = app.state.branches.iter().collect();
    sorted.sort_by_key(|b| (!favs.contains(&b.name), b.name.clone()));
    let n = sorted.len();
    let mut rows: Vec<gpui_kit::gpui::AnyElement> = Vec::new();
    for (i, b) in sorted.iter().enumerate() {
        let fav = favs.contains(&b.name);
        let mut cells: Vec<gpui_kit::gpui::AnyElement> = vec![
            div().w(px(16.)).flex_shrink_0().text_color(accent)
                .child(if b.current { "●" } else if fav { "★" } else { "○" }).into_any_element(),
            div().w(px(190.)).flex_shrink_0().text_xs().child(b.name.clone()).into_any_element(),
            div().w(px(80.)).flex_shrink_0().text_xs().text_color(accent)
                .child(b.short_head().to_string()).into_any_element(),
            div().flex_1().into_any_element(),
        ];
        let name = b.name.clone();
        if !b.current {
            for (tag, label, prefix) in [
                ("co", tr("Checkout"), "checkout:"),
                ("merge", tr("Merge"), "merge_branch:"),
                ("rb", tr("Rebase"), "rebase_onto:"),
                ("rm", tr("Delete"), "delete_branch:"),
            ] {
                let n2 = name.clone();
                let p = prefix.to_string();
                cells.push(app.tool_btn(format!("{tag}-br-{name}"), label, cx, move |this| {
                    this.state.action(&format!("{p}{n2}"))
                }).into_any_element());
            }
        }
        let n3 = name.clone();
        cells.push(app.tool_btn(format!("fav-br-{name}"), if fav { "Unpin" } else { "Pin" }, cx, move |this| {
            this.state.action(&format!("favorite_branch:{n3}"))
        }).into_any_element());
        rows.push(list_row(cells, b.current, border, accent, i, n, |_| {}, cx));
    }
    let actions = toolbar(vec![
        app.tool_btn("new-branch", tr("New Branch"), cx, |this| { this.state.action("prompt:new_branch") }).into_any_element(),
        app.tool_btn("checkout-rev", tr("Checkout Revision"), cx, |this| { this.state.action("prompt:checkout_rev") }).into_any_element(),
    ]);
    div().flex().flex_col().p_5().gap_3()
        .child(design::page_header(tr("Branches"), Some("Local and remote branches, favorites pinned to top"), vec![], fg))
        .child(list_card("Branches", None, rows, actions, panel, border, fg))
        .into_any_element()
}

fn simple_page(
    app: &GitLoomApp,
    title: &'static str,
    subtitle: &str,
    actions: Vec<gpui_kit::gpui::AnyElement>,
    rows: Vec<gpui_kit::gpui::AnyElement>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
) -> gpui_kit::gpui::AnyElement {
    div().flex().flex_col().p_5().gap_3()
        .child(design::page_header(title, Some(subtitle), vec![], fg))
        .child(list_card(title, None, rows, toolbar(actions), panel, border, fg))
        .into_any_element()
}

fn render_worktree(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let items = &app.state.worktrees;
    let n = items.len();
    let mut rows = Vec::new();
    for (i, w) in items.iter().enumerate() {
        let path = w.path.clone();
        rows.push(list_row(vec![
            div().w(px(340.)).flex_shrink_0().text_xs().child(w.path.clone()).into_any_element(),
            div().flex_1().text_xs().text_color(fg.opacity(0.6)).child(w.branch.clone().unwrap_or_default()).into_any_element(),
            if w.main { div().text_xs().text_color(accent).child("Main").into_any_element() } else { div().into_any_element() },
            app.tool_btn(format!("wt-rm-{path}"), "Remove", cx, move |this| {
                this.state.action(&format!("worktree_remove:{path}"))
            }).into_any_element(),
        ], false, border, accent, i, n, |_| {}, cx));
    }
    simple_page(app, "Worktree", "Manage linked working directories",
        vec![
            app.tool_btn("wt-add", tr("New Worktree"), cx, |this| { this.state.action("prompt:worktree_add") }).into_any_element(),
            app.tool_btn("wt-prune", "Prune", cx, |this| { this.state.action("worktree_prune") }).into_any_element(),
        ], rows, panel, border, fg)
}

fn render_stashes(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let items = &app.state.stashes;
    let n = items.len();
    let mut rows = Vec::new();
    for (i, s) in items.iter().enumerate() {
        let idx = s.index;
        rows.push(list_row(vec![
            div().w(px(90.)).flex_shrink_0().text_xs().text_color(accent).child(s.spec()).into_any_element(),
            div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_xs().child(s.message.clone()).into_any_element(),
            app.tool_btn(format!("st-apply-{idx}"), "Apply", cx, move |this| { this.state.action(&format!("stash_apply:{idx}")) }).into_any_element(),
            app.tool_btn(format!("st-pop-{idx}"), "Pop", cx, move |this| { this.state.action(&format!("stash_pop:{idx}")) }).into_any_element(),
            app.tool_btn(format!("st-drop-{idx}"), "Drop", cx, move |this| { this.state.action(&format!("stash_drop:{idx}")) }).into_any_element(),
        ], false, border, accent, i, n, |_| {}, cx));
    }
    simple_page(app, "Stash", "Saved working copy snapshots",
        vec![
            app.tool_btn("stash-new", tr("Stash"), cx, |this| { this.state.action("prompt:stash") }).into_any_element(),
            app.tool_btn("stash-pop0", "Pop", cx, |this| { this.state.action("stash_pop") }).into_any_element(),
        ], rows, panel, border, fg)
}

fn render_tags(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let items = &app.state.tags;
    let n = items.len();
    let mut rows = Vec::new();
    for (i, t) in items.iter().enumerate() {
        let name = t.name.clone();
        rows.push(list_row(vec![
            div().w(px(90.)).flex_shrink_0().text_xs().text_color(accent).child(t.short_commit().to_string()).into_any_element(),
            div().flex_1().text_xs().child(t.name.clone()).into_any_element(),
            app.tool_btn(format!("tag-rm-{name}"), "Delete", cx, move |this| {
                this.state.action(&format!("delete_tag:{name}"))
            }).into_any_element(),
        ], false, border, accent, i, n, |_| {}, cx));
    }
    simple_page(app, "Tags", "Named points in history",
        vec![app.tool_btn("tag-new", tr("New Tag"), cx, |this| { this.state.action("prompt:new_tag") }).into_any_element()],
        rows, panel, border, fg)
}

fn render_remotes(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let items = &app.state.remotes;
    let n = items.len();
    let mut rows = Vec::new();
    for (i, r) in items.iter().enumerate() {
        let name = r.name.clone();
        let (n1, n2) = (name.clone(), name.clone());
        rows.push(list_row(vec![
            div().w(px(110.)).flex_shrink_0().text_xs().text_color(accent).child(r.name.clone()).into_any_element(),
            div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_xs().child(r.fetch_url.clone()).into_any_element(),
            app.tool_btn(format!("r-fetch-{name}"), "Fetch", cx, move |this| {
                this.state.action(&format!("remote_fetch:{n1}"))
            }).into_any_element(),
            app.tool_btn(format!("r-rm-{name}"), "Remove", cx, move |this| {
                this.state.action(&format!("remote_remove:{n2}"))
            }).into_any_element(),
        ], false, border, accent, i, n, |_| {}, cx));
    }
    simple_page(app, "Remotes", "Configured remote repositories",
        vec![app.tool_btn("remote-add", tr("Add Remote"), cx, |this| { this.state.action("prompt:remote_add") }).into_any_element()],
        rows, panel, border, fg)
}

fn render_submodules(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let items = &app.state.submodules;
    let n = items.len();
    let mut rows = Vec::new();
    for (i, s) in items.iter().enumerate() {
        rows.push(list_row(vec![
            div().w(px(40.)).flex_shrink_0().text_xs().text_color(accent).child(s.state.to_string()).into_any_element(),
            div().flex_1().text_xs().child(s.path.clone()).into_any_element(),
            div().w(px(100.)).flex_shrink_0().text_xs().text_color(fg.opacity(0.5))
                .child(s.sha.chars().take(9).collect::<String>()).into_any_element(),
        ], false, border, accent, i, n, |_| {}, cx));
    }
    simple_page(app, "Submodules", "Nested Git repositories",
        vec![app.tool_btn("sub-update", "Update", cx, |this| { this.state.action("submodule_update") }).into_any_element()],
        rows, panel, border, fg)
}

fn render_prs(
    app: &GitLoomApp,
    _cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let empty = app.state.pr_list.trim().is_empty();
    let rows = if empty { vec![] } else {
        vec![div().text_xs().child(app.state.pr_list.clone()).into_any_element()]
    };
    simple_page(app, "Pull Requests", "GitHub pull requests via gh CLI",
        vec![], rows, panel, border, fg)
}

fn render_console(
    app: &GitLoomApp,
    cx: &Context<GitLoomApp>,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
    accent: Hsla,
) -> gpui_kit::gpui::AnyElement {
    let n = app.state.console.len();
    let mut rows = Vec::new();
    for (i, (is_cmd, line)) in app.state.console.iter().rev().take(200).enumerate() {
        rows.push(
            div().flex().px_2().py_px()
                .when(i + 1 < n, |d| d.border_b_1().border_color(border.opacity(0.35)))
                .child(div().flex_1().whitespace_nowrap().overflow_hidden().text_xs()
                    .text_color(if *is_cmd { accent } else { fg.opacity(0.8) })
                    .child(line.clone()))
                .into_any_element(),
        );
    }
    simple_page(app, "Console", "Git command output",
        vec![app.tool_btn("console-clear", "Clear", cx, |this| { this.state.console.clear() }).into_any_element()],
        rows, panel, border, fg)
}
