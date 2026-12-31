//! Focused editing surfaces for multi-hunk conflict resolution and history actions.
//! Applying a result goes through GitLoomState and the repository service.

use gitloom_core::model::{MergeSegment, Side};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::theme::Theme;
use gpui_kit::gpui::{div, px, AnyElement, Context, FontWeight, Window};
use gpui_kit::prelude::*;
use gitloom_core::i18n::{tr, trf};

use crate::app_view::{icon, Palette};
use crate::GitLoomApp;
use gpui_kit::gpui::{ElementId,SharedString};

fn row_action(
    label: impl Into<SharedString>, id: impl Into<ElementId>,
    on: impl Fn(&mut GitLoomApp, &mut Context<GitLoomApp>) + 'static,
    primary: bool, enabled: bool, cx: &mut Context<GitLoomApp>,
) -> Button {
    let base = Button::new(id).label(label).h(px(28.)).px_3().text_xs();
    let base = if primary { base.primary() } else { base.ghost().border_1() };
    base.when(!enabled, |b| b.opacity(0.4)).on_click(cx.listener(move |app, _, window, cx| {
        if enabled { let _ = window; on(app, cx); }
    }))
}

fn action(
    label: impl Into<SharedString>, id: impl Into<ElementId>,
    on: impl Fn(&mut GitLoomApp, &mut Context<GitLoomApp>) + 'static,
    primary: bool, enabled: bool, cx: &mut Context<GitLoomApp>,
) -> Button {
    // Preserve the visible fixed width when Button builds its computed layout;
    // the button is only enabled for calls that have a current target.
    row_action(label, id, on, primary, enabled, cx)
}

fn close(app: &mut GitLoomApp, cx: &mut Context<GitLoomApp>) {
    app.state.close_context_menu();
    app.state.prompt = None;
    app.state.confirm = None;
    app.state.menu = None;
    cx.notify();
}

pub(crate) fn modal_open(app: &GitLoomApp) -> bool {
    app.state.conflict_resolver_open || app.state.context_menu.is_some()
        || app.state.branch_menu.is_some()
        || app.state.prompt.is_some() || app.state.confirm.is_some()
        || !app.state.rebase_plan.is_empty()
}

/// Keep a hunk edit in the shared input across unrelated frame invalidations.
/// Explicit selection does not overwrite a custom result; only hunk polling and
/// explicit reset/re-open may refresh the file from Git.
pub(crate) fn sync_inline_editor(app: &mut GitLoomApp, window: &mut Window, cx: &mut Context<GitLoomApp>) {
    let target = app.state.conflict_file.as_ref().and_then(|f| {
        f.editing.then(|| f.selected_line.map(|line| (f.path.clone(), line))).flatten()
    });
    let text = target.as_ref().map(|(path, _)| app.state.conflict_input_text(path, target.as_ref().unwrap().1));
    let body = text.clone();
    if target.is_none() { app.inline_version_seen_prompt = None; }
    let prompt_same = target.is_some() && target == app.inline_version_seen;
    if prompt_same && text == app.inline_version_seen_prompt { return; }
    app.inline_version_seen = target.clone();
    app.inline_version_seen_prompt = body;
    if let Some(initial) = text {
        app.prompt_input.update(cx, |input, cx| input.set_value(initial, window, cx));
        app.inline_focus = true;
    }
}

fn preview_lines(
    label: impl Into<SharedString>, text: &str, color: gpui_kit::gpui::Hsla,
    back: gpui_kit::gpui::Hsla, muted: gpui_kit::gpui::Hsla, mono: &SharedString, p: &Palette,
) -> AnyElement {
    let children: Vec<AnyElement> = if text.is_empty() {
        vec![div().h(px(22.)).px_2().text_size(px(11.)).text_color(muted).child(tr("(empty)")).into_any_element()]
    } else {
        vec![div().flex().flex_col().children(text.split('\n').map(|l| div().min_h(px(21.)).px_2().whitespace_nowrap().text_size(px(12.)).text_color(color).child(l.to_string()))).into_any_element()]
    };
    div().min_w_0().flex_1().flex().flex_col().rounded_md().overflow_hidden().bg(back).font_family(mono.clone())
        .child(div().h(px(24.)).px_2().flex().items_center().border_b_1().border_color(p.border_soft).text_xs().text_color(color).font_weight(FontWeight::SEMIBOLD).child(label.into()))
        .children(children).into_any_element()
}

pub(crate) fn render_resolver(app: &GitLoomApp, cx: &mut Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let st = &app.state;
    let mono = Theme::global(cx).mono_font_family.clone();
    let mut names: Vec<AnyElement> = Vec::new();
    for (index, path) in st.conflict_paths.iter().enumerate() {
        let active = st.conflict_selected == index;
        let done = st.conflict_status.get(path) == Some(&"applied");
        let path_for_click = path.clone();
        let file_icon = crate::icon_art::file_glyph(path, 15.);
        names.push(Button::new(format!("conflict-path-{path}")).label("").ghost().h(px(32.)).px_2().rounded_md().w_full().justify_start()
            .when(active, |b| b.bg(p.selection))
            .on_click(cx.listener(move |this, _, _, cx| { this.select_resolver_file(path_for_click.clone(), cx); }))
            .child(div().flex().items_center().gap_2().min_w_0().w_full()
                .when(done, |d| d.child(icon(IconName::Check, 13.).text_color(p.ok)))
                .when(!done, |d| d.child(file_icon))
                .child(div().flex_1().min_w_0().truncate().text_color(if active { p.accent } else { p.fg }).child(path.clone()))
                .when(done, |d| d.child(div().text_xs().flex_shrink_0().text_color(p.ok).child(tr("Staged")))))
            .into_any_element());
    }
    let sidebar = div().w(px(230.)).h_full().flex_shrink_0().flex().flex_col().gap_1().p_2().border_r_1().border_color(p.border_soft).bg(p.panel)
        .child(div().px_2().py_1().text_xs().text_color(p.muted).child(tr("Merge conflicts"))).children(names)
        .child(div().flex_1())
        .child(div().px_2().py_2().text_xs().text_color(p.muted).child(trf("{} files have conflicts that prevent a successful merge", &[("{}", &st.conflict_paths.len().to_string())])))
        .into_any_element();
    let mut panel = div().flex_1().min_w_0().min_h_0().flex().flex_col();
    if let Some(err) = st.conflict_error.as_ref().or_else(|| st.error.as_ref().filter(|_| st.conflict_resolver_open)).or_else(|| st.conflict_notice.as_ref()) {
        panel = panel.child(div().px_4().py_2().bg(p.del_bg).text_color(p.del_fg).text_size(px(12.)).child(err.clone()));
    }
    let mut footer: Vec<AnyElement> = Vec::new();
    if st.conflict_loading && st.conflict_file.is_none() {
        panel = panel.child(div().p_5().text_color(p.muted).child(tr("Loading...")));
    } else if let Some(file) = &st.conflict_file {
        let applied = st.conflict_status.get(&file.path) == Some(&"applied");
        let pending = file.pending();
        panel = panel.child(div().flex().items_center().gap_2().px_4().py_2().border_b_1().border_color(p.border_soft)
            .child(div().text_size(px(12.)).min_w_0().truncate().child(file.path.clone()))
            .child(div().flex_1())
            .child(div().text_xs().text_color(if pending == 0 { p.ok } else { p.warning }).child(if applied { tr("Staged") } else if pending == 0 { tr("Resolved") } else { tr("Merge conflicts") }))
            .child(div().text_xs().text_color(p.muted).child(format!("{} / {}", file.conflict_count() - pending, file.conflict_count()))));
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut hunk = 0usize;
        for (i, seg) in file.segments.iter().enumerate() {
            let MergeSegment::Conflict { ours, base, theirs, resolved, custom } = seg else { continue; };
            let active = file.selected_line == Some(i);
            let row_id = i;
            let pick = action(tr("Accept Yours"), format!("conflict-ours-{i}"), move |app, cx| { app.state.conflict_pick(row_id, Some(Side::Ours)); cx.notify(); }, resolved == &Some(Side::Ours) && custom.is_none(), true, cx);
            let take = action(tr("Accept Theirs"), format!("conflict-theirs-{i}"), move |app, cx| { app.state.conflict_pick(row_id, Some(Side::Theirs)); cx.notify(); }, resolved == &Some(Side::Theirs) && custom.is_none(), true, cx);
            let both = action(tr("Both"), format!("conflict-both-{i}"), move |app, cx| { app.state.conflict_pick_both(row_id); cx.notify(); }, false, true, cx);
            let reset = action(tr("Reset"), format!("conflict-reset-{i}"), move |app, cx| { app.state.conflict_pick(row_id, None); cx.notify(); }, false, true, cx);
            let confirm = action(tr("Apply"), format!("conflict-apply-{i}"), move |app, cx| { app.state.conflict_save_custom(app.inline_input_value.clone()); cx.notify(); }, true, active, cx);
            let heading = div().flex().items_center().gap_2().px_3().pt_2().pb_1()
                .child(action(format!("# {}", hunk + 1), format!("conflict-row-{i}"), move |app, cx| { app.state.conflict_choose_line(row_id); cx.notify(); }, true, active, cx))
                .when(custom.is_some(), |d| d.child(div().text_xs().text_color(p.accent).child(tr("Edited"))));
            rows.push(div().rounded_md().bg(p.panel).border_1().border_color(if active { p.accent } else { p.border_soft }).flex().flex_col().gap_1()
                .child(heading)
                .child(div().px_2().flex().flex_col().gap_2()
                    .child(div().flex().gap_2().items_start()
                        .child(preview_lines(tr("Local"), ours, p.add_fg, p.add_bg, p.muted, &mono, p))
                        .child(preview_lines(tr("Base"), base, if base.is_empty() { p.faint } else { p.fg }, p.field, p.muted, &mono, p))
                        .child(preview_lines(tr("Incoming"), theirs, p.del_fg, p.del_bg, p.muted, &mono, p)))
                    .when(active, |d| d.child(div().flex().items_center().gap_2()
                        .child(div().text_xs().text_color(p.muted).child(tr("Result")))
                        .child(div().flex_1().min_w_0().child(Input::new(&app.prompt_input).bordered(true).h(px(28.)))))
                        .child(div().text_xs().text_color(p.faint).child(tr("Edit the two lines, then click Apply.")))))
                .child(div().flex().items_center().gap_1().px_2().pb_2().pt_1().border_t_1().border_color(p.border_soft).child(pick).child(take).child(both).child(div().flex_1()).child(reset).child(confirm)).into_any_element());
            hunk += 1;
        }
        if rows.is_empty() {
            let msg = if !file.segments.is_empty() { "No line conflicts in this file. Review the preview before applying." } else if !st.conflict_three_way.as_ref().is_some_and(|tw| tw.binary) { "No line conflicts in this file. Review the preview before applying." } else { "This binary conflict has no per-hunk editor. Choose a version from the conflict banner." };
            panel = panel.child(div().flex_1().min_h_0().p_4().text_color(p.muted).child(tr(msg)));
        } else {
            panel = panel.child(div().flex().flex_col().gap_2().flex_1().min_h_0().p_3().children(rows));
        }
        let all_filled = !file.segments.is_empty() && file.segments.iter().all(|s| s.resolved_text().is_some());
        footer.push(div().flex_1().min_w_0().text_xs().text_color(if all_filled && pending == 0 { p.ok } else { p.warning }).truncate()
            .child(if applied { tr("Staged") } else if pending == 0 { tr("Resolved") } else { tr("Merge result is incomplete. Resolve every conflict or manually edit the result.") }).into_any_element());
        if pending == 0 && !all_filled && !file.segments.is_empty() {
            footer.push(action(tr("Both"), "resolver-both", move |app, _| app.state.conflict_fill_empty_combinations(), false, true, cx).into_any_element());
        }
        if pending == 0 && !applied && !file.segments.is_empty() {
            footer.push(action(tr("Apply"), "resolver-apply", move |app, _| { if let Some(file) = app.state.conflict_file.as_ref() { app.state.apply_conflict(file.path.clone()); } }, true, true, cx).into_any_element());
        }
    }
    footer.push(action(tr("Continue"), "resolver-continue", |app, cx| { app.state.conflict_resolver_open = false; app.state.action("continue"); cx.notify(); }, true, !st.pending_operations(), cx).into_any_element());
    let footer = div().flex().items_center().gap_2().px_4().py_3().border_t_1().border_color(p.border_soft).children(footer);
    let body = div().flex().flex_1().min_h_0().child(sidebar).child(panel).into_any_element();
    let title = tr("Merge conflicts");
    let heading = trf("{} files have conflicts that prevent a successful merge", &[("{}", &st.conflict_paths.len().to_string())]);
    modal(app, cx, p, title, heading, 1040., div().flex().flex_col().flex_1().min_h_0().child(body).child(footer).into_any_element())
}

fn modal(app: &GitLoomApp, cx: &mut Context<GitLoomApp>, p: &Palette, title: impl Into<SharedString>, heading: impl Into<SharedString>, width: f32, body: AnyElement) -> AnyElement {
    div().id("review-modal").absolute().inset_0().flex().items_center().justify_center().bg(gpui_kit::gpui::hsla(0., 0., 0., 0.52))
        .child(div().w(px(width)).max_w_full().max_h_full().flex().flex_col().rounded_lg().bg(p.raised).border_1().border_color(p.border).shadow_lg()
            .child(div().flex().items_center().gap_2().px_4().py_3().border_b_1().border_color(p.border_soft)
                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title.into()))
                .child(div().flex_1().min_w_0().text_right().text_size(px(11.)).text_color(p.muted).child(heading.into()))
                .child(action(tr("Close"), "review-close", |app, cx| { app.state.conflict_resolver_open = false; app.state.prompt = None; app.state.confirm = None; app.state.rebase_plan.clear(); app.state.close_context_menu(); cx.notify(); }, false, true, cx)))
            .child(body))
        .into_any_element()
}

pub(crate) fn render_history_menu(app: &GitLoomApp, cx: &mut Context<GitLoomApp>, p: &Palette, viewport: gpui_kit::gpui::Size<gpui_kit::gpui::Pixels>) -> AnyElement {
    let Some((commit, pos)) = app.state.context_menu.clone() else { return div().into_any_element(); };
    let menu_w = 332.0_f32;
    let est_h = (app.state.commit_menu.len() as f32 * 29.0) + 64.0;
    let max_left = (f32::from(viewport.width) - menu_w - 10.0).max(8.0);
    let max_top = (f32::from(viewport.height) - est_h - 10.0).max(8.0);
    let left = f32::from(pos.x).clamp(8.0, max_left);
    let top = f32::from(pos.y).clamp(8.0, max_top);
    let header = div()
        .px_3()
        .py_2()
        .flex()
        .items_center()
        .gap_2()
        .text_xs()
        .text_color(p.muted)
        .child(format!("{} · {}", commit.short_hash(), commit.author_name))
        .child(div().flex_1().min_w_0().truncate().child(commit.subject.clone()));
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut previous = "";
    for (i, cmd) in app.state.commit_menu.iter().enumerate() {
        let action_id = cmd.action.clone();
        let enabled = cmd.enabled;
        let group = if action_id.starts_with("history_copy_") { "copy" }
            else if action_id.starts_with("history_reword") || action_id.starts_with("history_drop") { "rewrite" }
            else if action_id.starts_with("history_reset_") { "reset" }
            else if action_id.starts_with("history_") { "replay" }
            else { "other" };
        if i > 0 && group != previous && group != "rewrite" && previous != "rewrite" {
            rows.push(div().h(px(1.)).mx_2().my(px(2.)).bg(p.border_soft).into_any_element());
        }
        previous = group;
        let shortcut = app.state.commit_menu_shortcut(&action_id).unwrap_or_default();
        let label = tr(cmd.label);
        let menu_label = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().min_w_0().truncate().child(label.clone()))
            .when(!shortcut.is_empty(), |d| d.child(div().flex_shrink_0().text_xs().text_color(if enabled { p.faint } else { p.faint }).child(shortcut)));
        let button = if enabled {
            Button::new(format!("commit-menu-{action_id}")).accessibility_label(label).ghost().h(px(26.)).w_full().justify_start().px_2().rounded_md().text_size(px(12.)).child(menu_label)
                .when(cmd.danger, |b| b.text_color(p.danger)).on_click(cx.listener(move |this, _, _, cx| this.run_commit_command(&action_id, cx)))
        } else {
            Button::new(format!("commit-menu-disabled-{action_id}")).accessibility_label(label).ghost().h(px(26.)).w_full().justify_start().px_2().rounded_md().text_size(px(12.)).text_color(p.faint).child(menu_label)
        };
        rows.push(button.into_any_element());
    }
    let menu = div()
        .id("commit-context-menu")
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(menu_w))
        .flex()
        .flex_col()
        .py_1()
        .px_1()
        .rounded_lg()
        .bg(p.raised)
        .border_1()
        .border_color(p.border)
        .shadow_lg()
        .on_mouse_down(gpui_kit::gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(gpui_kit::gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(header)
        .child(div().h(px(1.)).mx_2().mb_1().bg(p.border_soft))
        .children(rows);
    div()
        .id("history-menu-backdrop")
        .absolute()
        .inset_0()
        .on_mouse_down(gpui_kit::gpui::MouseButton::Left, cx.listener(|this, _, _, cx| {
            this.state.close_context_menu();
            cx.notify();
        }))
        .on_mouse_down(gpui_kit::gpui::MouseButton::Right, cx.listener(|this, _, _, cx| {
            this.state.close_context_menu();
            cx.notify();
        }))
        .child(menu)
        .into_any_element()
}

pub(crate) fn render_branch_menu(app: &GitLoomApp, cx: &mut Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let Some(name) = app.state.branch_menu.clone() else { return div().into_any_element(); };
    let Some(branch) = app.state.branches.iter().find(|b| b.name == name).cloned() else {
        return div().into_any_element();
    };
    let busy = app.state.pending_operations();
    let mut commands: Vec<(String, &str, bool, bool)> = Vec::new();
    if !branch.current {
        commands.push((format!("checkout:{}", branch.name), "Checkout", !busy, false));
        commands.push((format!("checkout_rebase:{}", branch.name), "Checkout with Rebase", !busy, false));
    }
    commands.push((format!("new_branch_from:{}", branch.head), "New Branch", !busy, false));
    if branch.upstream.is_some() || !branch.current {
        let target = branch.upstream.clone().unwrap_or_else(|| branch.name.clone());
        commands.push((format!("fast_forward:{}", target), "Fast-forward", !busy, false));
    }
    if branch.is_remote {
        commands.push((format!("prompt:rename_remote_branch:{}", branch.name), "Rename Remote Branch…", !busy, false));
    }
    if !branch.is_remote {
        commands.push((format!("prompt:rename_branch:{}", branch.name), "Rename Branch", !busy, false));
        commands.push((format!("prompt:set_upstream:{}", branch.name), "Set Upstream", !busy, false));
        commands.push((format!("push_branch:{}", branch.name), "Push Branch…", !busy, false));
        if !branch.current {
            commands.push((format!("merge_branch:{}", branch.name), "Merge", !busy, false));
            commands.push((format!("merge_options:{}", branch.name), "Merge Options…", !busy, false));
            commands.push((format!("merge_no_commit:{}", branch.name), "Merge (no commit)", !busy, false));
            commands.push((format!("rebase_onto:{}", branch.name), "Rebase", !busy, false));
            commands.push((format!("rebase_merges:{}", branch.name), "Rebase (keep merges)", !busy, false));
            commands.push((format!("delete_branch:{}", branch.name), "Delete", !busy, true));
        }
    }

    let mut rows: Vec<AnyElement> = Vec::new();
    for (action_id, label, enabled, danger) in commands {
        let label = tr(label);
        let item = div().w_full().min_w_0().flex().items_center().justify_start().child(label.clone());
        let button = if enabled {
            Button::new(format!("branch-menu-{action_id}"))
                .accessibility_label(label)
                .ghost()
                .h(px(30.))
                .w_full()
                .justify_start()
                .px_2()
                .rounded_md()
                .text_size(px(12.))
                .child(item)
                .when(danger, |b| b.text_color(p.danger))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.branch_menu = None;
                    this.state.action(&action_id);
                    cx.notify();
                }))
        } else {
            Button::new(format!("branch-menu-disabled-{action_id}"))
                .accessibility_label(label)
                .ghost()
                .h(px(30.))
                .w_full()
                .justify_start()
                .px_2()
                .rounded_md()
                .text_size(px(12.))
                .text_color(p.faint)
                .child(item)
        };
        rows.push(div().flex().items_center().w_full().px_1().child(div().flex_1().min_w_0().child(button)).into_any_element());
    }

    let mut heading = branch.name.clone();
    if branch.current {
        heading.push_str(" · ");
        heading.push_str(&tr("Current branch"));
    } else if branch.is_remote {
        heading.push_str(" · ");
        heading.push_str(&tr("Remote"));
    }
    let menu = div().id("branch-context-menu").w(px(300.)).flex().flex_col().py_1().gap(px(2.)).children(rows);
    modal(app, cx, p, tr("Branch"), heading, 340., menu.into_any_element())
}

pub(crate) fn render_change_menu(app: &GitLoomApp, cx: &mut Context<GitLoomApp>, p: &Palette) -> AnyElement {
    let Some((path, _pos)) = app.state.change_menu.clone() else {
        return div().into_any_element();
    };
    let entry = app.state.changes.iter().find(|c| c.path == path).cloned();
    let busy = app.state.pending_operations();
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let mut commands: Vec<(String, String, bool)> = Vec::new();
    if let Some(c) = &entry {
        if c.staged {
            commands.push((format!("change_unstage:{path}"), tr("Unstage"), !busy));
        } else {
            commands.push((format!("change_stage:{path}"), tr("Stage"), !busy));
        }
        commands.push((format!("change_discard:{path}"), tr("Discard Changes"), !busy));
    }
    commands.push((format!("change_ignore:{path}"), tr("Ignore (.gitignore)"), !busy));
    commands.push((format!("change_ignore_exclude:{path}"), tr("Ignore Locally (info/exclude)"), !busy));
    commands.push((format!("change_patch:{path}"), tr("Create Patch"), !busy));
    commands.push((format!("change_local_history:{path}"), tr("Local History…"), true));
    let mut rows: Vec<AnyElement> = Vec::new();
    for (action, label, enabled) in commands {
        let button = if enabled {
            Button::new(format!("change-menu-{action}"))
                .accessibility_label(label.clone())
                .ghost()
                .h(px(28.))
                .w_full()
                .justify_start()
                .px_3()
                .text_size(px(12.))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.change_menu = None;
                    this.state.action(&action);
                    cx.notify();
                }))
        } else {
            Button::new(format!("change-menu-disabled-{action}"))
                .ghost()
                .h(px(28.))
                .w_full()
                .justify_start()
                .px_3()
                .text_size(px(12.))
                .text_color(p.faint)
                .child(label)
        };
        rows.push(button.into_any_element());
    }
    let menu = div().id("change-context-menu").w_full().flex().flex_col().py_1().px_1().gap(px(2.)).children(rows);
    modal(app, cx, p, tr("File"), name, 300., menu.into_any_element())
}
