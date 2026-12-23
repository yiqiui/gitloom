//! Modal dialogs: confirmations, small forms, the conflicts dialog, settings and about.

use egui::{Rect, pos2, vec2, Align, Align2, Color32, Layout, Order, Sense, Ui};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{replace_separator, Side};

use crate::app::{Dialog, GitLoomApp, Notice, PushBranch};
use crate::ui::{conflict, icons::{self, Icon}, settings_ui, widgets::{self, pal}};

pub fn show(app: &mut GitLoomApp, ctx: &egui::Context) {
    if app.dialogs.is_empty() {
        return;
    }
    // Foreground popups must not stay above a newly opened modal dialog.
    app.ops_popup = false;
    app.branches_popup = false;
    // Dimming backdrop at Middle (above the main window, below/tooltip under dialogs).
    // Non-interactive so it never swallows clicks meant for dialog buttons.
    egui::Area::new(egui::Id::new("dialog_backdrop"))
        .order(Order::Middle)
        .interactable(false)
        .fixed_pos(ctx.screen_rect().min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_black_alpha(70));
        });
    // Only the top dialog takes part in the layout.
    let Some(d) = app.dialogs.pop() else {
        return;
    };
    match d {
        Dialog::Confirm { title, message, ok, danger, action } => {
            let p = pal();
            let mut confirmed = false;
            let _still_open = form(ctx, "dlg_confirm", title, 470.0, |ui| {
                ui.add_space(2.0);
                widgets::wrap_label(ui, &message, p.text);
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if danger {
                        if widgets::danger_button(ui, &ok) {
                            confirmed = true;
                        }
                    } else if widgets::primary_button(ui, &ok) {
                        confirmed = true;
                    }
                    widgets::button(ui, &tr("Cancel"));
                });
            });
            if confirmed {
                action(app);
            }
            // Any other outcome (Cancel, X, Esc) closes the dialog: do not re-push.
        }
        Dialog::NewBranch { from, name, checkout, error } => {
            let (mut from, mut name, mut checkout, mut error) = (from, name, checkout, error);
            let mut create = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_new_branch", tr("New Branch"), 480.0, |ui| {
                field(ui, &tr("Name:"), &mut name, &tr("Branch name"));
                field(ui, &tr("From:"), &mut from, "HEAD");
                ui.add_space(4.0);
                ui.checkbox(&mut checkout, tr("Checkout branch"));
                error_label(ui, &error);
                if ok_cancel(ui, &tr("Create"), true, &mut close) {
                    create = true;
                }
            });
            if create {
                if let Err(e) = app.create_branch(&name, &from, checkout) {
                    error = Some(e);
                    app.dialogs.push(Dialog::NewBranch { from, name, checkout, error });
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::NewBranch { from, name, checkout, error });
            }
        }
        Dialog::RenameBranch { old, name } => {
            let (old, mut name) = (old, name);
            let mut rename = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_rename_branch", tr("Rename Branch"), 480.0, |ui| {
                field(ui, &tr("Name:"), &mut name, &tr("Branch name"));
                ui.add_space(8.0);
                if ok_cancel(ui, &tr("Rename"), true, &mut close) {
                    rename = true;
                }
            });
            if rename {
                if let Err(e) = app.rename_branch(&old, &name) {
                    app.show_error(tr("Rename Branch"), e);
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::RenameBranch { old, name });
            }
        }
        Dialog::Tag { target, name, message, force, error } => {
            let (mut target, mut name, mut message, mut force, mut error) = (target, name, message, force, error);
            let mut create = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_tag", tr("New Tag"), 480.0, |ui| {
                field(ui, &tr("Name:"), &mut name, &tr("Tag name"));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(tr("Message (leave empty for a lightweight tag):")).font(widgets::font()).color(pal().text_dim));
                ui.add(egui::TextEdit::multiline(&mut message).desired_rows(3).desired_width(ui.available_width()).font(egui::TextStyle::Monospace));
                field(ui, &tr("Commit:"), &mut target, "HEAD");
                ui.checkbox(&mut force, tr("Overwrite existing tag"));
                error_label(ui, &error);
                if ok_cancel(ui, &tr("Create Tag"), true, &mut close) {
                    create = true;
                }
            });
            if create {
                if let Err(e) = app.create_tag(&name, &target, &message, force) {
                    error = Some(e);
                    app.dialogs.push(Dialog::Tag { target, name, message, force, error });
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::Tag { target, name, message, force, error });
            }
        }
        Dialog::Stash { message, untracked, keep_index, selected_only } => {
            let (mut message, mut untracked, mut keep_index, mut selected_only) = (message, untracked, keep_index, selected_only);
            let mut create = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_stash", tr("Stash Changes"), 480.0, |ui| {
                field(ui, &tr("Message:"), &mut message, &tr("Stash message"));
                ui.add_space(4.0);
                ui.checkbox(&mut untracked, tr("Include untracked files"));
                ui.checkbox(&mut keep_index, tr("Keep index"));
                ui.checkbox(&mut selected_only, tr("Stash only selected files"));
                if widgets::button(ui, &tr("Shelve Changes")) {
                    app.shelve(&message);
                    close = true;
                }
                ui.add_space(8.0);
                if ok_cancel(ui, &tr("Create Stash"), true, &mut close) {
                    create = true;
                }
            });
            if create {
                app.stash_push(&message, untracked, keep_index, selected_only);
            } else if close {
                // shelved
            } else if still_open && !close {
                app.dialogs.push(Dialog::Stash { message, untracked, keep_index, selected_only });
            }
        }
        Dialog::StashBranch { index, name } => {
            let mut name = name;
            let mut create = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_stash_branch", tr("New Branch from Stash"), 480.0, |ui| {
                ui.add_space(2.0);
                widgets::wrap_label(ui, &trf("A new branch is created from the commit stash@{{{index}}} was made on, the stash is applied to it, and the stash is dropped.", &[("index", &index.to_string())]), pal().text_dim);
                ui.add_space(8.0);
                field(ui, &tr("Name:"), &mut name, &tr("Branch name"));
                ui.add_space(8.0);
                if ok_cancel(ui, &tr("Create Branch"), true, &mut close) {
                    create = true;
                }
            });
            if create {
                if let Err(e) = app.stash_branch(index, &name) {
                    app.dialogs.push(Dialog::StashBranch { index, name: String::new() });
                    app.show_error(tr("New Branch from Stash"), e);
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::StashBranch { index, name });
            }
        }
        Dialog::Reset { hash, subject, mode } => {
            let mut mode = mode;
            let mut go = false;
            let mut confirmed_hard = false;
            let p = pal();
            let mut close = false;
            let still_open = form(ctx, "dlg_reset", tr("Reset Current Branch to Here"), 520.0, |ui| {
                ui.add_space(2.0);
                widgets::wrap_label(ui, &trf("The current branch will be reset to the selected commit: {msg}", &[("msg", &subject)]), p.text);
                ui.add_space(10.0);
                ui.radio_value(&mut mode, 0, tr("Soft: keep all changes staged"));
                ui.radio_value(&mut mode, 1, tr("Mixed: keep changes in the working tree"));
                ui.radio_value(&mut mode, 2, tr("Hard: discard all changes"));
                if mode == 2 {
                    ui.add_space(6.0);
                    ui.checkbox(&mut confirmed_hard, tr("I understand Hard reset permanently discards all uncommitted changes"));
                }
                ui.add_space(12.0);
                let enabled = mode != 2 || confirmed_hard;
                if ok_cancel(ui, &tr("Reset"), enabled, &mut close) {
                    go = true;
                }
            });
            if go {
                app.reset(&hash, mode);
            } else if still_open && !close {
                app.dialogs.push(Dialog::Reset { hash, subject, mode });
            }
        }
        Dialog::RemoteRefspecs { name, mut fetch, mut push, error } => {
            let p = pal();
            let mut error = error;
            let mut save = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_remote_refspecs", tr("Custom Refspecs"), 520.0, |ui| {
                widgets::dim_label(ui, &name);
                field(ui, &tr("Fetch refspec:"), &mut fetch, "+refs/heads/*:refs/remotes/origin/*");
                field(ui, &tr("Push refspec:"), &mut push, "refs/heads/*:refs/heads/*");
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                save = ok_cancel(ui, &tr("Save"), true, &mut close);
            });
            if save {
                if let Err(e) = app.save_remote_refspecs(&name, &fetch, &push) { error = Some(e); }
                app.dialogs.push(Dialog::RemoteRefspecs { name, fetch, push, error });
            } else if still_open && !close {
                app.dialogs.push(Dialog::RemoteRefspecs { name, fetch, push, error });
            }
        }
        Dialog::Remote { original, name, url, push_url, separate_push, error } => {
            let (original, mut name, mut url, mut push_url, mut separate_push, mut error) =
                (original, name, url, push_url, separate_push, error);
            let mut save = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_remote", if original.is_some() { tr("Edit Remote") } else { tr("Add Remote") }, 520.0, |ui| {
                field(ui, &tr("Name:"), &mut name, "origin");
                field(ui, &tr("URL:"), &mut url, "https://");
                ui.add_space(4.0);
                ui.checkbox(&mut separate_push, tr("Use a different URL for pushing"));
                if separate_push {
                    field(ui, &tr("Push URL:"), &mut push_url, "https://");
                }
                error_label(ui, &error);
                if ok_cancel(ui, &tr("Save"), true, &mut close) {
                    save = true;
                }
            });
            if save {
                if let Err(e) = app.remote_saved(original.as_deref(), &name, &url, &push_url, separate_push) {
                    error = Some(e);
                    app.dialogs.push(Dialog::Remote { original, name, url, push_url, separate_push, error });
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::Remote { original, name, url, push_url, separate_push, error });
            }
        }
        Dialog::WorktreeMove { old, new_path, error } => {
            let p = pal();
            let mut new_path = new_path;
            let mut error = error;
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_worktree_move", tr("Move Worktree"), 480.0, |ui| {
                field(ui, &tr("New path:"), &mut new_path, &tr("New worktree directory"));
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                if ok_cancel(ui, &tr("Move"), !new_path.trim().is_empty(), &mut close) { go = true; }
            });
            if go {
                app.worktree_move(&old, new_path);
            } else if still_open && !close {
                app.dialogs.push(Dialog::WorktreeMove { old, new_path, error });
            }
        }
        Dialog::Worktree { dir, branch, new_branch, base, error } => {
            let (mut dir, mut branch, mut new_branch, mut base, mut error) = (dir, branch, new_branch, base, error);
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_worktree", tr("Add Worktree"), 520.0, |ui| {
                browse_row(app, ui, &tr("Directory:"), &mut dir);
                ui.add_space(4.0);
                ui.radio_value(&mut new_branch, true, tr("Create a new branch"));
                ui.radio_value(&mut new_branch, false, tr("Check out an existing branch"));
                field(ui, &tr("Branch:"), &mut branch, &tr("Branch name"));
                field(ui, &tr("Start point:"), &mut base, "HEAD");
                error_label(ui, &error);
                if ok_cancel(ui, &tr("Create"), true, &mut close) {
                    go = true;
                }
            });
            if go {
                if let Err(e) = app.worktree_add(&dir, &branch, new_branch, &base) {
                    error = Some(e);
                    app.dialogs.push(Dialog::Worktree { dir, branch, new_branch, base, error });
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::Worktree { dir, branch, new_branch, base, error });
            }
        }
        Dialog::Clone { url, dir, running, error } => {
            let (mut url, mut dir, mut running, mut error) = (url, dir, running, error);
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_clone", tr("Clone Repository"), 540.0, |ui| {
                field(ui, &tr("URL:"), &mut url, "https://github.com/user/repository.git");
                browse_row(app, ui, &tr("Directory:"), &mut dir);
                error_label(ui, &error);
                if running {
                    ui.add_space(8.0);
                    widgets::dim_label(ui, &tr("Cloning..."));
                } else {
                    ui.add_space(8.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::primary_button(ui, &tr("Clone")) {
                            go = true;
                        }
                        if widgets::button(ui, &tr("Cancel")) { close = true; }
                    });
                }
            });
            if go {
                let target = dir.trim().to_string();
                if url.trim().is_empty() || target.is_empty() {
                    error = Some(tr("URL and directory are required"));
                    app.dialogs.push(Dialog::Clone { url, dir, running: false, error });
                } else {
                    running = true;
                    app.dialogs.push(Dialog::Clone { url: url.clone(), dir: dir.clone(), running, error: None });
                    app.settings.default_clone_dir = Some(dir.clone());
                    app.save_settings();
                    app.start_clone(url.trim().to_string(), std::path::PathBuf::from(target));
                }
            } else if running {
                // Keep showing progress until the result arrives.
                app.dialogs.push(Dialog::Clone { url, dir, running, error });
            } else if still_open && !close {
                app.dialogs.push(Dialog::Clone { url, dir, running, error });
            }
        }
        Dialog::Push { mut branches, force } => {
            let mut force = force;
            let p = pal();
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_push", tr("Push Commits"), 560.0, |ui| {
                let header = vec![widgets::Col { title: "Branch", width: widgets::FLEX }, widgets::Col { title: "Commits", width: 150.0 }];
                ui.add_space(2.0);
                let cells = widgets::table_header(ui, &header);
                let _ = cells;
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    ui.set_width(540.0);
                    for b in branches.iter_mut() {
                        let (r, _) = widgets::select_row(ui, widgets::ROW, b.include);
                        let cells = widgets::col_rects(&header, r);
                        let cb = Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(16.0, 16.0));
                        if widgets::checkbox(ui, ui.id().with(("push", b.name.clone())), cb, b.include) {
                            b.include = !b.include;
                        }
                        widgets::row_text(ui.painter(), cells[0], r.left() + 28.0, &format!("{} \u{2192} {}/{}", b.name, b.remote, b.name), widgets::font(), p.text);
                        let commits = if b.upstream.is_none() || b.gone {
                            tr("New branch")
                        } else {
                            format!("\u{2191}{}", b.ahead)
                        };
                        widgets::row_text(ui.painter(), cells[1], cells[1].left() + 8.0, &commits, widgets::font(), if b.behind > 0 && !force { p.error } else { p.success });
                        if b.behind > 0 && !force {
                            ui.painter().rect_filled(r, 0.0, Color32::TRANSPARENT);
                        }
                    }
                });
                if branches.iter().any(|b| b.include && b.behind > 0) && !force {
                    widgets::wrap_label(ui, &tr("Some selected branches are behind their remotes. The push will be rejected unless it is forced."), p.error);
                }
                ui.add_space(4.0);
                ui.checkbox(&mut force, tr("Force push (rewrite remote history)"));
                ui.add_space(8.0);
                if ok_cancel(ui, &tr("Push"), true, &mut close) {
                    go = true;
                }
            });
            if go {
                app.push(branches, force);
            } else if still_open && !close {
                app.dialogs.push(Dialog::Push { branches, force });
            }
        }
        Dialog::MergeChoice { upstream } => {
            let p = pal();
            let mut choice: Option<bool> = None;
            let mut close = false;
            let still_open = form(ctx, "dlg_merge_choice", tr("Update Project"), 520.0, |ui| {
                ui.add_space(2.0);
                widgets::wrap_label(ui, &trf("The current branch and {name} have diverged, and the local commits cannot be fast-forwarded.\nChoose how to integrate the remote changes:", &[("name", &upstream)]), p.text);
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button(ui, &tr("Rebase")) {
                        choice = Some(true);
                    }
                    if widgets::primary_button(ui, &tr("Merge")) {
                        choice = Some(false);
                    }
                    if widgets::button(ui, &tr("Cancel")) { close = true; }
                });
            });
            if let Some(rebase) = choice {
                app.merge_choice(&upstream, rebase);
            } else if still_open && !close {
                app.dialogs.push(Dialog::MergeChoice { upstream });
            }
        }
        Dialog::Conflicts { mut files, mut selected, mut error } => {
            let mut close = false;
            let mut open = true;
            egui::Window::new(tr("Conflicts"))
                .id(egui::Id::new("dlg_conflicts"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                        .frame(egui::Frame::new().fill(pal().panel).stroke(egui::Stroke::new(1.0_f32, pal().border)).corner_radius(10.0))
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.add_space(6.0);
                    if conflict::dialog(app, ui, &mut files, &mut selected, &mut error) {
                        close = true;
                    }
                });
            if !close && open {
                app.dialogs.push(Dialog::Conflicts { files, selected, error });
            }
        }
        Dialog::Prompt { title, label, value, ok, action } => {
            let mut value = value;
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_prompt", title.clone(), 460.0, |ui| {
                field(ui, &label, &mut value, "");
                if ok_cancel(ui, &ok, true, &mut close) { go = true; }
            });
            if go {
                let a = action;
                a(app, value);
            } else if still_open && !close {
                app.dialogs.push(Dialog::Prompt { title: title.clone(), label, value, ok, action });
            }
        }
        Dialog::BlameRevision { path, value } => {
            let mut value = value;
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_blame_revision", tr("Annotate Revision"), 480.0, |ui| {
                field(ui, &tr("Revision:"), &mut value, &tr("Branch, tag or commit hash"));
                if ok_cancel(ui, &tr("Annotate"), !value.trim().is_empty(), &mut close) { go = true; }
            });
            if go {
                let rev = value.trim().to_string();
                app.open_blame_at(&path, Some(&rev));
            } else if still_open && !close {
                app.dialogs.push(Dialog::BlameRevision { path, value });
            }
        }
        Dialog::RebaseTodo { mut steps, base, error } => {
            use gitloom_core::service::{RebaseAction, RebaseStep};
            let p = pal();
            let mut close = false;
            let mut go = false;
            let mut error = error;
            let still_open = form(ctx, "dlg_rebase_todo", tr("Interactive Rebase"), 760.0, |ui| {
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                ui.label(tr("Commits from the chosen one to HEAD, oldest first. Click an action to change it."));
                let mut remove = None;
                let mut move_up = None;
                let mut move_down = None;
                for (i, step) in steps.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let label = format!("{} {}", step.action.verb(), if step.hash.len() > 9 { &step.hash[..9] } else { &step.hash });
                        if widgets::button(ui, &label) {
                            step.action = match step.action {
                                RebaseAction::Pick => RebaseAction::Reword,
                                RebaseAction::Reword => RebaseAction::Squash,
                                RebaseAction::Squash => RebaseAction::Fixup,
                                RebaseAction::Fixup => RebaseAction::Drop,
                                RebaseAction::Drop => RebaseAction::Edit,
                                RebaseAction::Edit => RebaseAction::Exec,
                                RebaseAction::Exec => RebaseAction::Break,
                                RebaseAction::Break => RebaseAction::Label,
                                RebaseAction::Label => RebaseAction::Autosquash,
                                RebaseAction::Autosquash => RebaseAction::Pick,
                            };
                        }
                        if step.action == RebaseAction::Reword || step.action == RebaseAction::Squash {
                            let msg = step.message.get_or_insert_with(String::new);
                            ui.add(egui::TextEdit::singleline(msg).hint_text(tr("Commit message")).desired_width(300.0));
                        }
                        if step.action == RebaseAction::Exec || step.action == RebaseAction::Label {
                            let val = step.message.get_or_insert_with(String::new);
                            ui.add(egui::TextEdit::singleline(val).hint_text(tr("Command or label")).desired_width(300.0));
                        }
                        if widgets::button(ui, "↑") { move_up = Some(i); }
                        if widgets::button(ui, "↓") { move_down = Some(i); }
                        if widgets::button(ui, "✕") { remove = Some(i); }
                    });
                }
                if let Some(i) = remove { steps.remove(i); }
                if let Some(i) = move_up { if i > 0 { steps.swap(i, i - 1); } }
                if let Some(i) = move_down { if i + 1 < steps.len() { steps.swap(i, i + 1); } }
                ui.horizontal(|ui| {
                    if widgets::button(ui, &tr("Insert Break")) {
                        steps.push(RebaseStep { hash: "break".into(), action: RebaseAction::Break, message: None });
                    }
                    if widgets::button(ui, &tr("Optimize commits")) {
                        if let Some(first) = steps.first() {
                            let hash = first.hash.clone();
                            let msg = steps.first().and_then(|s| s.message.clone()).unwrap_or_else(|| tr("Optimized commit"));
                            app.optimize_commits(&hash, &msg);
                            close = true;
                        }
                    }
                    ui.label(trf("Optimize preview: pick {n} + fixup {m} remaining", &[("n", &steps.first().map(|s| s.hash.chars().take(9).collect::<String>()).unwrap_or_default()), ("m", &(steps.len().saturating_sub(1)).to_string())]));
                    if widgets::button(ui, &tr("Start Rebase")) { go = true; }
                    if widgets::button(ui, &tr("Close")) { close = true; }
                });
            });
            if go {
                match app.run_rebase_todo(base.clone(), &steps) {
                    Ok(()) => close = true,
                    Err(e) => { error = Some(e); app.dialogs.push(Dialog::RebaseTodo { steps, base, error }); }
                }
            } else if close {
                // closed
            } else if still_open {
                app.dialogs.push(Dialog::RebaseTodo { steps, base, error });
            }
        }
        Dialog::ApplyPatch { file, preview, mut three_way, error } => {
            let p = pal();
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_apply_patch", tr("Apply Patch"), 620.0, |ui| {
                widgets::dim_label(ui, &file.display().to_string());
                if let Some(pre) = &preview {
                    ui.add(egui::TextEdit::multiline(&mut pre.clone()).desired_rows(8).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                } else { widgets::dim_label(ui, &tr("Loading...")); }
                ui.checkbox(&mut three_way, tr("3-way merge"));
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                ui.horizontal(|ui| {
                    go = widgets::button(ui, &tr("Apply"));
                    close = widgets::button(ui, &tr("Close"));
                });
            });
            if go { app.apply_patch(file.clone(), three_way); }
            if close || !still_open { /* closed */ }
            else { app.dialogs.push(Dialog::ApplyPatch { file, preview, three_way, error }); }
        }
        Dialog::BlameEdit { rev, path, text, error } => {
            let p = pal();
            let mut close = false;
            let still_open = form(ctx, "dlg_blame_edit", trf("Edit at {rev}", &[("rev", &rev)]), 720.0, |ui| {
                widgets::dim_label(ui, &path);
                if let Some(t) = &text {
                    let mut editable = t.clone();
                    ui.add(egui::TextEdit::multiline(&mut editable).desired_rows(16).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                    if ui.button(tr("Open in Editor")).clicked() {
                        // Write a temp copy of this revision and open it in the system editor.
                        let tmp = std::env::temp_dir().join(format!("gitloom-blame-{}.txt", rev.chars().take(9).collect::<String>()));
                        let _ = std::fs::write(&tmp, editable);
                        #[cfg(windows)] { let _ = std::process::Command::new("notepad").arg(&tmp).spawn(); }
                        #[cfg(target_os = "macos")] { let _ = std::process::Command::new("open").arg(&tmp).spawn(); }
                        #[cfg(all(unix, not(target_os = "macos")))] { let _ = std::process::Command::new("xdg-open").arg(&tmp).spawn(); }
                    }
                } else { widgets::dim_label(ui, &tr("Loading...")); }
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                close = widgets::button(ui, &tr("Close"));
            });
            if close || !still_open { /* closed */ }
            else { app.dialogs.push(Dialog::BlameEdit { rev, path, text, error }); }
        }
        Dialog::Shortcuts => {
            let mut close = false;
            let before = app.dialogs.len();
            let still_open = form(ctx, "dlg_shortcuts", tr("Keyboard Shortcuts"), 560.0, |ui| {
                ui.columns(3, |cols| {
                    cols[0].strong(tr("Action"));
                    cols[1].strong(tr("Shortcut"));
                    cols[2].strong(tr("Change"));
                });
                ui.separator();
                let mut ids: Vec<String> = vec!["commit".into(), "commit_push".into(), "push".into(), "pull".into(),
                    "fetch".into(), "update".into(), "refresh".into(), "rollback".into(), "diff".into(),
                    "find".into(), "ops".into()];
                for (a, _) in app.settings.keymap.iter() { if !ids.contains(a) { ids.push(a.clone()); } }
                ids.sort();
                for id in ids {
                    let binding = app.settings.keymap.get(&id).cloned().unwrap_or_else(|| default_binding(&id));
                    let conflict = gitloom_core::settings::conflicting_action(&app.settings.keymap, &id, &binding);
                    ui.columns(3, |cols| {
                        cols[0].label(shortcut_action_name(&id));
                        let (mark, color) = match &conflict {
                            Some(other) => (format!("❌ {}", shortcut_action_name(other)), pal().error),
                            None => ("✅".to_string(), pal().success),
                        };
                        cols[1].horizontal(|ui| {
                            ui.label(egui::RichText::new(mark).color(color));
                            ui.label(egui::RichText::new(binding).monospace());
                        });
                        if cols[2].button(tr("Change")).clicked() {
                            app.dialogs.push(crate::app::Dialog::KeyRecorder { action: id.clone(), error: None });
                        }
                    });
                }
                close = ui.button(tr("Close")).clicked();
            });
            if should_repush(!close && still_open, before, app.dialogs.len()) {
                app.dialogs.push(Dialog::Shortcuts);
            }
        }
        Dialog::KeyRecorder { action, error } => {
            let p = pal();
            let mut captured = None;
            let still_open = form(ctx, "dlg_key_recorder", tr("Record Key"), 420.0, |ui| {
                widgets::dim_label(ui, &trf("Press a key combination for {action}", &[("action", &action)]));
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                ui.add_space(10.0);
                if ui.button(tr("Cancel")).clicked() { captured = Some(String::new()); }
            });
            // Capture the next key press (ignore plain Escape so Cancel works).
            // Capture every key the runtime keymap can parse (A-Z, F1-F12, Enter,
            // Escape, Space, Backtick, Tab), not a fixed whitelist.
            const RECORDABLE: &[egui::Key] = &[
                egui::Key::A, egui::Key::B, egui::Key::C, egui::Key::D, egui::Key::E,
                egui::Key::F, egui::Key::G, egui::Key::H, egui::Key::I, egui::Key::J,
                egui::Key::K, egui::Key::L, egui::Key::M, egui::Key::N, egui::Key::O,
                egui::Key::P, egui::Key::Q, egui::Key::R, egui::Key::S, egui::Key::T,
                egui::Key::U, egui::Key::V, egui::Key::W, egui::Key::X, egui::Key::Y, egui::Key::Z,
                egui::Key::F1, egui::Key::F2, egui::Key::F3, egui::Key::F4,
                egui::Key::F5, egui::Key::F6, egui::Key::F7, egui::Key::F8,
                egui::Key::F9, egui::Key::F10, egui::Key::F11, egui::Key::F12,
                egui::Key::Enter, egui::Key::Space, egui::Key::Backtick, egui::Key::Tab,
            ];
            ctx.input(|i| {
                let m = i.modifiers;
                for &k in RECORDABLE {
                    if i.key_pressed(k) {
                        let mut parts = Vec::new();
                        if m.ctrl || m.command { parts.push("Ctrl"); }
                        if m.shift { parts.push("Shift"); }
                        if m.alt { parts.push("Alt"); }
                        parts.push(key_binding_name(k));
                        captured = Some(parts.join("+"));
                        break;
                    }
                }
            });
            if let Some(binding) = captured {
                if !binding.is_empty() {
                    let conflict = gitloom_core::settings::conflicting_action(&app.settings.keymap, &action, &binding);
                    if let Some(other) = conflict {
                        let msg = trf("Shortcut {key} is already used by {action}", &[("key", &binding), ("action", &other)]);
                        app.dialogs.push(Dialog::KeyRecorder { action, error: Some(msg) });
                    } else {
                        app.settings.keymap.insert(action.clone(), binding);
                        app.save_settings();
                    }
                }
            } else if still_open {
                app.dialogs.push(Dialog::KeyRecorder { action, error });
            }
        }
        Dialog::FindAction { mut query } => {
            let commands: &[(&str, &str)] = &[
                ("commit", "Commit"),
                ("commit_push", "Commit and Push"),
                ("push", "Push"),
                ("pull", "Pull"),
                ("fetch", "Fetch"),
                ("update", "Update Project"),
                ("refresh", "Refresh"),
                ("commit_tab", "Tool Window: Commit"),
                ("log_tab", "Tool Window: Git Log"),
                ("worktree_tab", "Tool Window: Worktree"),
                ("console_tab", "Tool Window: Console"),
                ("stash", "Stash Changes..."),
                ("tags", "Tags..."),
                ("remotes", "Manage Remotes..."),
                ("submodules", "Submodules..."),
                ("pr", "Pull Requests..."),
                ("pr_create", "Create Pull Request..."),
                ("worktrees", "Worktrees..."),
                ("resolve", "Resolve Conflicts..."),
                ("rollback", "Rollback..."),
                ("patch", "Create Patch..."),
                ("apply_patch", "Apply Patch..."),
                ("ops", "Git Operations Popup"),
                ("find", "Find Action..."),
                ("hook_pre", "Run Pre-commit Hook"),
                ("hook_post", "Run Post-commit Hook"),
            ];
            let needle = query.trim().to_lowercase();
            let mut chosen = None;
            let mut all: Vec<(String, String)> = commands.iter()
                .map(|(a, b)| ((*a).to_string(), (*b).to_string())).collect();
            all.extend(app.settings.custom_actions.iter()
                .map(|(k, v)| (format!("custom_action:{k}"), format!("{}: {k} ({v})", tr("Custom Actions")))));
            let still_open = form(ctx, "dlg_find_action", tr("Find Action"), 520.0, |ui| {
                ui.add(egui::TextEdit::singleline(&mut query).hint_text(tr("Type a command name")).desired_width(f32::INFINITY));
                ui.add_space(4.0);
                let matches: Vec<_> = all.iter().filter(|(_, label)| {
                    if needle.is_empty() {
                        return true;
                    }
                    let translated = tr(label).to_lowercase();
                    label.to_lowercase().contains(&needle) || translated.contains(&needle)
                }).collect();
                if matches.is_empty() { widgets::dim_label(ui, &tr("No matching actions")); }
                for (id, label) in matches {
                    let shown = tr(label);
                    if widgets::text_button(ui, &shown) { chosen = Some(id.clone()); }
                }
            });
            if let Some(id) = chosen { app.run_command(&id); }
            else if !still_open || !query.is_empty() {
                // Keep the dialog open while the user types; Esc closes it.
            }
            if still_open { app.dialogs.push(Dialog::FindAction { query }); }
        }
        Dialog::MergeOptions { mut branch, mut strategy, mut strategy_option, mut ff_only, mut no_ff, mut squash, mut no_commit, mut message, mut error } => {
            let p = pal();
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_merge_options", tr("Merge Options"), 520.0, |ui| {
                field(ui, &tr("Branch:"), &mut branch, &tr("Branch to merge into the current branch"));
                field(ui, &tr("Strategy (-s):"), &mut strategy, "ort, recursive, ours, theirs");
                field(ui, &tr("Strategy option (-X):"), &mut strategy_option, "ours, theirs, patience");
                ui.add_space(4.0);
                ui.checkbox(&mut ff_only, tr("Fast-forward only"));
                ui.checkbox(&mut no_ff, tr("No fast-forward: always create a merge commit"));
                ui.checkbox(&mut squash, tr("Squash commits"));
                ui.checkbox(&mut no_commit, tr("Do not commit automatically"));
                ui.add_space(4.0);
                widgets::dim_label(ui, &tr("Merge message (leave empty to use git's default):"));
                ui.add(egui::TextEdit::multiline(&mut message).desired_rows(3).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                go = ok_cancel(ui, &tr("Merge"), !branch.trim().is_empty(), &mut close);
            });
            if go {
                match app.merge_with_options(&branch, ff_only, no_ff, squash, no_commit, &message, &strategy, &strategy_option) {
                    Ok(()) => {}
                    Err(e) => {
                        error = Some(e);
                        app.dialogs.push(Dialog::MergeOptions { branch, strategy, strategy_option, ff_only, no_ff, squash, no_commit, message, error });
                    }
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::MergeOptions { branch, strategy, strategy_option, ff_only, no_ff, squash, no_commit, message, error });
            }
        }
        Dialog::PullRequestDetail { number, detail, comments, mut comment, mut review_path, mut review_line, error } => {
            let p = pal();
            let mut close = false;
            let mut go = false;
            let still_open = form(ctx, "dlg_pr_detail", trf("Pull Request #{n}", &[("n", &number)]), 620.0, |ui| {
                if let Some(d) = &detail { widgets::wrap_label(ui, d, p.text); }
                else { widgets::dim_label(ui, &tr("Loading...")); }
                ui.add_space(6.0);
                widgets::dim_label(ui, &tr("Comments"));
                if let Some(c) = &comments { widgets::wrap_label(ui, c, p.text); }
                else { widgets::dim_label(ui, &tr("Loading...")); }
                ui.add(egui::TextEdit::singleline(&mut comment).hint_text(tr("Add a comment...")).desired_width(f32::INFINITY));
                if widgets::button(ui, &tr("Post Comment")) && !comment.trim().is_empty() {
                    app.post_pr_comment(&number, &comment);
                    comment.clear();
                }
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut review_path).hint_text(tr("File path")).desired_width(240.0));
                    ui.add(egui::TextEdit::singleline(&mut review_line).hint_text(tr("Line")).desired_width(60.0));
                    if widgets::button(ui, &tr("Inline Review")) && !review_path.is_empty() && !comment.trim().is_empty() {
                        let line = review_line.parse::<u32>().unwrap_or(1);
                        app.post_pr_review_inline(&number, &review_path, line, &comment);
                        comment.clear();
                        review_path.clear();
                        review_line.clear();
                    }
                });
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                if widgets::button(ui, &tr("Open in Browser")) { go = true; }
                if widgets::button(ui, &tr("Close")) { close = true; }
            });
            if go {
                // Prefer the canonical URL returned by `gh pr view`; fall back to the repo's host.
                let from_detail = detail.as_deref().and_then(|d| {
                    let i = d.find("\"url\"")?;
                    let rest = &d[i + 6..];
                    let a = rest.find('"')? + 1;
                    let b = a + rest[a..].find('"')?;
                    Some(rest[a..b].to_string())
                });
                let url = from_detail.unwrap_or_else(|| app.pr_url(&number));
                if url.is_empty() {
                    app.notify(Notice::Warning, tr("Cannot determine the hosting service for this repository"), None);
                } else {
                    app.open_url(&url);
                }
            }
            if close || !still_open { /* closed */ }
            else { app.dialogs.push(Dialog::PullRequestDetail { number, detail, comments, comment, review_path, review_line, error }); }
        }
        Dialog::PullRequestCreate { title, base, body, error } => {
            let mut title = title;
            let mut base = base;
            let mut body = body;
            let mut error = error;
            let mut go = false;
            let mut browser = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_pr_create", tr("Create Pull Request"), 560.0, |ui| {
                let p = pal();
                field(ui, &tr("Title:"), &mut title, "");
                field(ui, &tr("Target branch:"), &mut base, "");
                widgets::dim_label(ui, &tr("Description:"));
                ui.add(egui::TextEdit::multiline(&mut body).desired_rows(4).desired_width(f32::INFINITY));
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                ui.horizontal(|ui| {
                    if widgets::button(ui, &tr("Open in Browser")) { browser = true; }
                    if ok_cancel(ui, &tr("Create Pull Request"), !title.trim().is_empty(), &mut close) { go = true; }
                });
            });
            if browser {
                app.open_pr_compare(&base);
            } else if go {
                match app.create_pull_request(&title, &base, &body) {
                    Ok(()) => {}
                    Err(e) => {
                        error = Some(e);
                        app.dialogs.push(Dialog::PullRequestCreate { title, base, body, error });
                    }
                }
            } else if still_open && !close {
                app.dialogs.push(Dialog::PullRequestCreate { title, base, body, error });
            }
        }
        Dialog::PullRequests { list, number, error } => {
            let mut number = number;
            let mut error = error;
            let mut go = false;
            let mut refresh = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_pr", tr("Pull Requests"), 620.0, |ui| {
                let p = pal();
                if let Some(t) = &list {
                    if t.trim().is_empty() {
                        widgets::dim_label(ui, &tr("No pull requests found"));
                    } else {
                        for line in t.lines() {
                            let parts: Vec<&str> = line.split('\t').collect();
                            if parts.len() >= 4 {
                                let label = format!("#{} {} [{}] ({})", parts[0], parts[1], parts[2], parts[3]);
                                if widgets::text_button(ui, &label) { app.open_pr_detail(parts[0]); }
                            } else {
                                widgets::wrap_label(ui, line, p.text);
                            }
                        }
                    }
                } else {
                    widgets::dim_label(ui, &tr("Loading..."));
                }
                ui.add_space(6.0);
                field(ui, &tr("PR number:"), &mut number, &tr("Pull request number"));
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
                ui.horizontal(|ui| {
                    if widgets::button(ui, &tr("Refresh")) { refresh = true; }
                    if ok_cancel(ui, &tr("Checkout"), !number.trim().is_empty(), &mut close) { go = true; }
                });
            });
            if refresh {
                app.dialogs.push(Dialog::PullRequests { list: None, number, error });
                app.open_pull_requests();
            } else if go {
                app.pr_checkout(&number);
            } else if still_open && !close {
                app.dialogs.push(Dialog::PullRequests { list, number, error });
            }
        }
        Dialog::Submodules { list, error } => {
            let mut error = error;
            let mut close = false;
            let mut refresh = false;
            let mut act: Option<(u8, String)> = None;
            let still_open = form(ctx, "dlg_submodules", tr("Submodules"), 620.0, |ui| {
                let p = pal();
                if list.is_empty() {
                    widgets::dim_label(ui, &tr("This repository has no submodules"));
                }
                for sm in list.iter() {
                    ui.horizontal(|ui| {
                        let state = match sm.state { '+' => "changed", '-' => "not initialized", 'U' => "conflict", _ => "in sync" };
                        widgets::wrap_label(ui, &format!("{}  [{}]  {}", sm.path, state, sm.describe), p.text);
                        if widgets::button(ui, &tr("Update")) { act = Some((0, sm.path.clone())); }
                        if widgets::button(ui, &tr("Latest")) { act = Some((1, sm.path.clone())); }
                        if widgets::button(ui, &tr("Init")) { act = Some((2, sm.path.clone())); }
                        if widgets::button(ui, &tr("Deinit")) { act = Some((3, sm.path.clone())); }
                        if widgets::button(ui, &tr("Remove")) { act = Some((4, sm.path.clone())); }
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if widgets::button(ui, &tr("Sync")) { act = Some((5, String::new())); }
                    if widgets::button(ui, &tr("Refresh")) { refresh = true; }
                    if widgets::button(ui, &tr("Close")) { close = true; }
                });
                if let Some(e) = &error { widgets::wrap_label(ui, e, p.error); }
            });
            if let Some((k, path)) = act {
                match k {
                    0 => app.submodule_update(&path),
                    1 => app.submodule_update_remote(&path),
                    2 => app.submodule_init(&path),
                    3 => app.submodule_deinit(&path),
                    4 => app.submodule_remove(&path),
                    _ => app.submodule_sync(),
                }
                refresh = true;
            }
            if refresh {
                app.dialogs.push(Dialog::Submodules { list, error });
                app.open_submodules();
            } else if close {
                // closed
            } else if still_open {
                app.dialogs.push(Dialog::Submodules { list, error });
            }
        }
        Dialog::GoToHash { value } => {
            let mut value = value;
            let mut go = false;
            let mut close = false;
            let still_open = form(ctx, "dlg_goto_hash", tr("Go to Hash"), 480.0, |ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut value).desired_width(ui.available_width() - 140.0).hint_text(tr("Commit hash or its prefix")).margin(egui::Margin::symmetric(8, 4)));
                    if widgets::button(ui, &tr("Go")) {
                        go = true;
                    }
                    if widgets::button(ui, &tr("Cancel")) {
                        close = true;
                    }
                });
            });
            let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
            if go || (enter && !value.trim().is_empty()) {
                app.select_tool(ctx, crate::app::ToolTab::Log);
                app.go_to_hash(&value);
            } else if still_open && !close {
                app.dialogs.push(Dialog::GoToHash { value });
            }
        }
        Dialog::Error { title, message } => {
            let p = pal();
            let mut close = false;
            let still_open = form(ctx, "dlg_error", title.clone(), 560.0, |ui| {
                ui.add_space(2.0);
                let text = egui::RichText::new(message.as_str()).font(widgets::mono()).color(if message.contains('\n') { p.text } else { p.text });
                ui.add(egui::TextEdit::multiline(&mut { message.clone() }).desired_rows(3.min(message.lines().count().max(1)) as usize).desired_width(ui.available_width()).font(egui::TextStyle::Monospace).frame(false).interactive(false));
                let _ = text;
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::primary_button(ui, &tr("OK")) {
                        close = true;
                    }
                });
            });
            if !close && still_open {
                app.dialogs.push(Dialog::Error { title: title.clone(), message });
            }
        }
        Dialog::Settings => {
            let mut open = true;
            let before = app.dialogs.len();
            settings_ui::dialog(app, ctx, &mut open);
            if should_repush(open, before, app.dialogs.len()) {
                app.dialogs.push(Dialog::Settings);
            }
        }
        Dialog::About => {
            let p = pal();
            let mut close = false;
            let before = app.dialogs.len();
            let ap = pal();
            let still_open = {
                let mut open = true;
                egui::Window::new(tr("About GitLoom"))
                    .id(egui::Id::new("dlg_about"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                                .fixed_size([520.0, 520.0])
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .frame(egui::Frame::new().fill(ap.panel)
                        .stroke(egui::Stroke::new(1.0, ap.border))
                        .corner_radius(10.0)
                        .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(110) })
                        .inner_margin(egui::Margin::symmetric(14, 10)))
                    .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                    icons::draw(ui.painter(), Icon::Logo, rect, p.accent);
                    ui.add_space(6.0);
                    ui.strong(egui::RichText::new("GitLoom").size(18.0).color(p.text));
                    ui.add_space(2.0);
                    widgets::dim_label(ui, &tr("A Git client with the feel of IntelliJ IDEA"));
                    ui.add_space(8.0);
                    let version = concat!("v", env!("CARGO_PKG_VERSION"));
                    ui.label(egui::RichText::new(version).monospace().color(p.accent));
                    ui.label(egui::RichText::new("Rust + egui  ·  Apache-2.0").small().color(p.text_dim));
                    ui.add_space(10.0);
                });
                ui.separator();
                ui.add_space(6.0);
                // Project links (GitHub repo, releases, changelog).
                ui.horizontal(|ui| {
                    let links = [
                        (tr("GitHub Repository"), "https://github.com/yiqiui/gitloom"),
                        (tr("Releases"), "https://github.com/yiqiui/gitloom/releases"),
                        (tr("Changelog"), "https://github.com/yiqiui/gitloom/blob/main/CHANGELOG.md"),
                    ];
                    for (label, url) in links {
                        if ui.link(label).on_hover_text(url).clicked() {
                            app.open_url(url);
                        }
                        ui.add_space(10.0);
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if widgets::button(ui, &tr("Keyboard Shortcuts")) { app.dialogs.push(Dialog::Shortcuts); }
                    if widgets::button(ui, &tr("Settings...")) { app.dialogs.push(Dialog::Settings); }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.label(egui::RichText::new(tr("Recent Changes")).strong().color(p.text));
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(90.0)
                    .show(ui, |ui| {
                        let notes = [
                            "0.1.10: IDEA-style VCS change index (mtime+size diff cache), status bar, M/A/D/R/U/! badges",
                            "0.1.10: Fixed Cancel buttons across 19 dialogs, modal backdrop click swallowing, shortcut conflict ✅/❌",
                            "0.1.10: Fixed 10-language i18n column offset, Tags/Remotes/Stashes window layouts, pre-commit hook",
                            "0.1.10: Six target support (Windows/macOS/Linux x64+ARM64), ~40 automated tests",
                        ];
                        for n in notes {
                            ui.label(egui::RichText::new(format!("• {n}")).small().color(p.text_dim));
                        }
                    });
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::primary_button(ui, &tr("OK")) { close = true; }
                    if widgets::button(ui, &tr("Cancel")) { close = true; }
                });
                    });
                open
            };
            if should_repush(!close && still_open, before, app.dialogs.len()) {
                app.dialogs.push(Dialog::About);
            }
        }
    }
}

/// A centered modal window with a single column of controls. Returns whether it is still open.
fn form(ctx: &egui::Context, id: &str, title: String, width: f32, body: impl FnOnce(&mut Ui)) -> bool {
    let mut open = true;
    // Keep every modal within the viewport and scrollable, so long forms (rebase todo,
    // shortcuts, PR lists) never clip their action buttons off-screen.
    let screen_h = ctx.screen_rect().height();
    let max_h = (screen_h - 80.0).max(240.0);
    let p = pal();
    egui::Window::new(title)
        .id(egui::Id::new(id))
        .collapsible(false)
        .resizable(false)
        .max_size([width + 40.0, max_h])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::new()
                .fill(p.panel)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(10.0)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 24,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(110),
                })
                .inner_margin(egui::Margin::symmetric(14, 10)),
        )
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.add_space(4.0);
            // Only scroll when the body actually exceeds the available height;
            // otherwise the footer sits flush inside the window.
            let available = ui.available_height();
            if available < max_h - 110.0 {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| body(ui));
            } else {
                body(ui);
            }
        });
    open
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([100.0, 26.0], egui::Label::new(egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()).hint_text(hint.to_string()).margin(egui::Margin::symmetric(8, 4)));
    });
}

fn browse_row(app: &GitLoomApp, ui: &mut Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.add_sized([100.0, 26.0], egui::Label::new(egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        let resp = ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width() - 86.0).margin(egui::Margin::symmetric(8, 4)));
        if ui.add_sized([80.0, 26.0], egui::Button::new(tr("Browse..."))).clicked() {
            if let Some(dir) = app.pick_folder() {
                *value = dir.display().to_string();
            }
            resp.request_focus();
        }
    });
}

fn error_label(ui: &mut Ui, error: &Option<String>) {
    if let Some(e) = error {
        ui.add_space(6.0);
        widgets::wrap_label(ui, e, pal().error);
    }
}

/// Right aligned OK / Cancel buttons. Returns `(ok, cancel)`.
fn ok_cancel(ui: &mut Ui, ok: &str, enabled: bool, close: &mut bool) -> bool {
    let mut ok_clicked = false;
    ui.add_space(12.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if enabled {
            if widgets::primary_button(ui, ok) {
                ok_clicked = true;
            }
        } else {
            ui.add_enabled(false, egui::Button::new(ok));
        }
        if widgets::button(ui, &tr("Cancel")) {
            *close = true;
        }
    });
    if ok_clicked { *close = true; }
    ok_clicked
}

#[allow(dead_code)]
fn _unused(_: Notice, _: Side, _: PushBranch) -> String {
    replace_separator("")
}

#[allow(dead_code)]
fn _unused2() -> bool {
    false
}

/// Stable name for a key used in persisted bindings (must match `parse_binding`).
fn key_binding_name(k: egui::Key) -> &'static str {
    use egui::Key::*;
    match k {
        A => "A", B => "B", C => "C", D => "D", E => "E", F => "F", G => "G",
        H => "H", I => "I", J => "J", K => "K", L => "L", M => "M", N => "N",
        O => "O", P => "P", Q => "Q", R => "R", S => "S", T => "T", U => "U",
        V => "V", W => "W", X => "X", Y => "Y", Z => "Z",
        F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6",
        F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12",
        Enter => "Enter", Space => "Space", Backtick => "Backtick", Tab => "Tab",
        _ => "?",
    }
}

/// Decides whether a modal that re-pushes itself to stay open should do so.
///
/// A modal is popped before rendering. Children (e.g. the KeyRecorder opened by a
/// "Change" button) are pushed onto the stack during rendering. If the parent then
/// re-pushes itself, it lands on top of the child and hides it forever. So the parent
/// must only re-push when no child was added this frame.
fn should_repush(open: bool, stack_len_before: usize, stack_len_after: usize) -> bool {
    open && stack_len_after == stack_len_before
}

fn default_binding(id: &str) -> String {
    match id {
        "commit" => "Ctrl+K", "commit_push" => "Ctrl+Shift+Enter", "push" => "Ctrl+Shift+K",
        "pull" => "Ctrl+P", "fetch" => "Ctrl+F", "update" => "Ctrl+T",
        "refresh" => "Ctrl+Alt+Y", "rollback" => "Ctrl+Alt+Z", "diff" => "Ctrl+D",
        "find" => "Ctrl+Shift+A", "ops" => "Alt+`", _ => "",
    }.to_string()
}

fn shortcut_action_name(id: &str) -> String {
    match id {
        "commit" => tr("Commit"), "commit_push" => tr("Commit and Push"), "push" => tr("Push"),
        "pull" => tr("Pull"), "fetch" => tr("Fetch"), "update" => tr("Update Project"),
        "refresh" => tr("Refresh"), "rollback" => tr("Rollback"), "diff" => tr("Show Diff"),
        "find" => tr("Find Action..."), "ops" => tr("Git Operations Popup"),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::should_repush;

    #[test]
    fn modal_repushes_itself_when_still_open_and_no_child() {
        // Normal case: dialog is open, nothing else opened → stay open.
        assert!(should_repush(true, 0, 0));
    }

    #[test]
    fn modal_does_not_repush_over_a_child_dialog() {
        // Regression: Settings/Shortcuts opened a KeyRecorder (stack grew by one).
        // Re-pushing would bury the child and make "Change" appear to do nothing.
        assert!(!should_repush(true, 1, 2));
    }

    #[test]
    fn modal_does_not_repush_when_closed() {
        assert!(!should_repush(false, 0, 0));
    }

    #[test]
    fn every_ok_cancel_dialog_closes_on_cancel() {
        // Source-level invariant: every dialog that uses ok_cancel(..., &mut close)
        // must guard its re-push with `!close`, otherwise Cancel silently no-ops.
        let src = include_str!("dialogs.rs");
        let callers = src.matches("ok_cancel(ui, ").count();
        let guards = src.matches("still_open && !close").count();
        assert!(callers >= 16, "expected >=16 ok_cancel callers, got {callers}");
        assert!(guards >= 16, "expected >=16 cancel guards, got {guards}");
    }
}
