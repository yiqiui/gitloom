//! The Commit tool window: changes list, commit message and the diff preview.

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{ChangeEntry, InProgress};
use gitloom_core::service::Progress;

use crate::app::{GitLoomApp, ToolTab};
use crate::ui::{diff_view, icons::{self, Icon}, widgets::{self, pal}};

/// Change groups in IDEA's order.
const GROUPS: [&str; 4] = ["Merge Conflicts", "Staged", "Changes", "Unversioned Files"];

fn group_of(e: &ChangeEntry) -> usize {
    if e.conflicted {
        0
    } else if e.staged {
        1
    } else if e.untracked {
        3
    } else {
        2
    }
}

pub fn toolbar(app: &mut GitLoomApp, ui: &mut Ui) {
    if widgets::icon_button(ui, Icon::Refresh, false, &tr("Refresh")) {
        app.refresh(false);
    }
    if widgets::icon_button(ui, Icon::Fetch, false, &tr("Fetch")) {
        app.fetch();
    }
    if widgets::icon_button(ui, Icon::Pull, false, &tr("Pull")) {
        app.pull();
    }
    if widgets::icon_button(ui, Icon::Push, false, &tr("Push")) {
        app.push_current(false);
    }
    if widgets::icon_button(ui, Icon::Split, app.commit.preview, &tr("Show Diff Preview")) {
        app.commit.preview = !app.commit.preview;
    }
    widgets::icon_menu(ui, Icon::More, &tr("More Actions"), |ui| {
        widgets::menu_start(ui);
        if widgets::menu_item(ui, &tr("Commit..."), "Ctrl+K", true) {
            app.do_commit(false);
        }
        if widgets::menu_item(ui, &tr("Commit and Push..."), "", true) {
            app.do_commit(true);
        }
        widgets::menu_sep(ui);
        if widgets::menu_item(ui, &tr("Rollback..."), "Ctrl+Alt+Z", !app.commit.selected.is_empty()) {
            let entries = app.commit.selected.clone();
            app.rollback(entries);
        }
        if widgets::menu_item(ui, &tr("Stash Changes..."), "", !app.status.files.is_empty()) {
            app.stash_dialog();
        }
        if widgets::menu_item(ui, &tr("Resolve Conflicts..."), "", !app.status.conflicts().is_empty()) {
            app.open_conflicts();
        }
    });
}

pub fn show(app: &mut GitLoomApp, ui: &mut Ui) {
    let full = ui.max_rect();
    let mut top = full.top();
    if let Some(kind) = app.status.in_progress {
        let rect = Rect::from_min_size(pos2(full.left(), top), vec2(full.width(), 34.0));
        banner(app, ui, rect, kind);
        top += 34.0;
    }
    let area = Rect::from_min_size(pos2(full.left(), top), vec2(full.width(), full.bottom() - top));
    if !app.commit.preview {
        left_pane(app, ui, area);
        return;
    }
    let max_left = (area.width() - 380.0).max(300.0);
    let left_w = app.commit.left_w.clamp(300.0, max_left);
    let left = Rect::from_min_size(area.min, vec2(left_w, area.height()));
    let handle = Rect::from_min_size(pos2(left.right(), area.top()), vec2(6.0, area.height()));
    app.commit.left_w = (left_w + widgets::drag_handle(ui, egui::Id::new("commit_split"), handle, true)).clamp(300.0, max_left);
    widgets::line(ui.painter(), pos2(handle.center().x, area.top()), pos2(handle.center().x, area.bottom()), pal().separator);
    left_pane(app, ui, left);
    let right = Rect::from_min_size(pos2(handle.right(), area.top()), vec2(area.right() - handle.right(), area.height()));
    right_pane(app, ui, right);
}

fn banner(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, kind: InProgress) {
    let p = pal();
    ui.painter().rect_filled(rect, 0.0, p.warning.gamma_multiply(0.16));
    widgets::line(ui.painter(), rect.left_bottom(), rect.right_bottom(), p.separator);
    let label = match kind {
        InProgress::Merge => tr("Merge in progress"),
        InProgress::Rebase => tr("Rebase in progress"),
        InProgress::CherryPick => tr("Cherry-pick in progress"),
        InProgress::Revert => tr("Revert in progress"),
    };
    icons::draw(ui.painter(), Icon::Warning, Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(16.0, 16.0)), p.warning);
    let w = widgets::row_text(ui.painter(), rect, rect.left() + 30.0, &label, widgets::font(), p.text);
    let conflicts = app.status.conflicts().len();
    if conflicts > 0 {
        let hint = trf("{n} files have conflicts that prevent a successful merge", &[("n", &conflicts.to_string())]);
        let max = rect.width() / 2.0;
        widgets::row_text(ui.painter(), rect, rect.left() + 30.0 + w + 12.0, &widgets::elide(ui.painter(), &hint, widgets::font(), max), widgets::font(), p.text_dim);
    }
    let mut bar = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    if widgets::button(&mut bar, &tr("Abort")) {
        app.progress(Progress::Abort);
    }
    if kind.can_skip() && widgets::button(&mut bar, &tr("Skip")) {
        app.progress(Progress::Skip);
    }
    if widgets::button(&mut bar, &tr("Continue")) {
        app.progress(Progress::Continue);
    }
}

fn left_pane(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    let total = rect.height();
    let min_list = 90.0_f32.min(total * 0.45);
    let min_msg = 140.0_f32.min(total * 0.42);
    let max_msg = (total - min_list - 5.0).max(min_msg);
    let msg_h = widgets::clampf(app.commit.msg_h * total, min_msg, max_msg);
    let list_h = total - msg_h - 5.0;
    // Paint the changes list and message pane into explicit screen rects via
    // separate children, both clipped to their own rect so nothing overlaps.
    let list = Rect::from_min_size(rect.min, vec2(rect.width(), list_h));
    let handle = Rect::from_min_size(pos2(rect.left(), list.bottom()), vec2(rect.width(), 5.0));
    let msg = Rect::from_min_size(pos2(rect.left(), handle.bottom()), vec2(rect.width(), total - list_h - 5.0));
    let d = widgets::drag_handle(ui, egui::Id::new("commit_vsplit"), handle, false);
    app.commit.msg_h = ((msg_h + d) / total.max(1.0)).clamp(0.2, 0.85);
    {
        let mut c = ui.new_child(UiBuilder::new().max_rect(list).layout(Layout::top_down(Align::Min)));
        c.set_clip_rect(list);
        changes_list(app, &mut c, list);
    }
    widgets::line(ui.painter(), pos2(handle.left(), handle.center().y), pos2(handle.right(), handle.center().y), p.separator);
    {
        let mut c = ui.new_child(UiBuilder::new().max_rect(msg).layout(Layout::top_down(Align::Min)));
        c.set_clip_rect(msg);
        message_pane(app, &mut c, msg);
    }
}

fn changes_list(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(rect);
    // Arrow keys move the selection while the pointer is over the list.
    let over = ui.ctx().input(|i| i.pointer.latest_pos().is_some_and(|pos| rect.contains(pos)));
    if over {
        let (down, up) = ui.ctx().input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp)));
        if down || up {
            let entries = app.commit.entries.clone();
            let cur = app.commit.selected.last().and_then(|s| entries.iter().position(|e| e.key() == s.key()));
            let next = match (cur, down) {
                (Some(i), true) => Some(i + 1),
                (Some(i), false) => i.checked_sub(1),
                (None, _) => Some(0),
            };
            app.commit.selected = next.and_then(|i| entries.get(i)).cloned().into_iter().collect();
        }
    }
    let active = app.commit.active_cl.clone().unwrap_or_else(|| "Default".to_string());
    egui::ScrollArea::vertical().show(&mut c, |ui| {
        // IDEA-style changelist bar at the top of the changes list.
        let mut chosen: Option<String> = None;
        ui.horizontal(|ui| {
            ui.menu_button(&active, |ui| {
                ui.set_min_width(160.0);
                if ui.selectable_label(active == "Default", "Default").clicked() { chosen = Some("Default".into()); }
                for cl in app.commit.changelists.clone() {
                    if ui.selectable_label(active == cl, &cl).clicked() { chosen = Some(cl); }
                }
            });
            if ui.small_button(tr("New Changelist")).clicked() { app.new_changelist_dialog(); }
            if active != "Default" {
                if ui.small_button(tr("Rename")).clicked() { app.rename_changelist_dialog(&active); }
                if ui.small_button(tr("Delete")).clicked() { app.delete_changelist(&active); }
            }
        });
        if let Some(cl) = chosen {
            app.commit.active_cl = if cl == "Default" { None } else { Some(cl) };
            app.save_settings();
        }
        ui.separator();
        ui.set_clip_rect(rect);
        ui.set_width(rect.width());
        let entries: Vec<ChangeEntry> = app.commit.entries.iter()
            .filter(|e| app.changelist_of(&e.path) == active)
            .cloned()
            .collect();
        if entries.is_empty() {
            ui.add_space(10.0);
            widgets::dim_label(ui, &tr("No changes to commit"));
            return;
        }
        let groups: &[&str] = if app.settings.staging_area {
            &GROUPS
        } else {
            &["Merge Conflicts", "Changes", "Unversioned Files"]
        };
        for key in groups {
            let items: Vec<ChangeEntry> = entries.iter().filter(|e| {
                if !app.settings.staging_area && group_of(e) == 1 { return false; }
                let g = if group_of(e) == 1 && !app.settings.staging_area { 2 } else { group_of(e) };
                g == key_position(key)
            }).cloned().collect();
            if items.is_empty() {
                continue;
            }
            let mut open = !app.commit.collapsed.contains(key);
            widgets::section_header(ui, key, Some(items.len()), &mut open);
            if open {
                app.commit.collapsed.remove(key);
            } else {
                app.commit.collapsed.insert(key);
            }
            if !open {
                continue;
            }
            for e in &items {
                change_row(app, ui, e);
            }
        }
    });
    let _ = p;
}

fn key_position(key: &str) -> usize {
    GROUPS.iter().position(|k| *k == key).unwrap_or(2)
}

fn status_color(e: &ChangeEntry) -> egui::Color32 {
    let p = pal();
    if e.conflicted {
        p.conflict
    } else if e.untracked {
        // Unversioned files commit like added ones but are colored their own way.
        p.untracked
    } else if e.added {
        p.added
    } else if e.deleted {
        p.deleted
    } else if e.renamed {
        p.renamed
    } else {
        p.modified
    }
}

fn change_row(app: &mut GitLoomApp, ui: &mut Ui, e: &ChangeEntry) {
    let p = pal();
    let key = e.key();
    let selected = app.commit.selected.iter().any(|s| s.key() == key);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), widgets::ROW), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 0.0, p.selection);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, p.hover);
    }
    if !e.conflicted {
        let cb = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(16.0, 16.0));
        let checked = app.is_checked(e);
        if widgets::checkbox(ui, ui.id().with(("commit_cb", key.clone())), cb, checked) {
            app.set_checked(e, !checked);
        }
    } else {
        icons::draw(ui.painter(), Icon::Warning, Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(16.0, 16.0)), p.conflict);
    }
    let color = status_color(e);
    icons::draw(ui.painter(), Icon::File, Rect::from_center_size(pos2(rect.left() + 40.0, rect.center().y), vec2(15.0, 15.0)), color);
    let x = rect.left() + 54.0;
    // IDEA-style right-aligned status badge (M/A/D/R/U/!) so state is scannable
    // even at a glance, with the path elided to leave room for it.
    let badge = if e.conflicted {
        "!"
    } else if e.untracked {
        "U"
    } else if e.added {
        "A"
    } else if e.deleted {
        "D"
    } else if e.renamed {
        "R"
    } else {
        "M"
    };
    let badge_x = rect.right() - 20.0;
    widgets::text(
        ui.painter(),
        pos2(badge_x, rect.center().y),
        egui::Align2::CENTER_CENTER,
        badge,
        widgets::small(),
        color,
    );
    let path_w = (badge_x - 12.0 - x).max(40.0);
    let w = widgets::row_text(ui.painter(), rect, x, &widgets::elide(ui.painter(), e.file_name(), widgets::font(), path_w), widgets::font(), color);
    if !e.parent_dir().is_empty() {
        let dir_w = (badge_x - 12.0 - x - w - 6.0).max(0.0);
        if dir_w > 20.0 {
            widgets::row_text(ui.painter(), rect, x + w + 6.0, &widgets::elide(ui.painter(), &e.parent_dir(), widgets::font(), dir_w), widgets::font(), p.text_dim);
        }
    }
    let resp = resp.on_hover_text(e.display_path());
    if resp.clicked() || resp.secondary_clicked() {
        app.commit.selected = vec![e.clone()];
    }
    if resp.double_clicked() {
        open_diff(app, e);
    }
    resp.context_menu(|ui| change_menu(app, ui, e));
}

fn open_diff(app: &mut GitLoomApp, e: &ChangeEntry) {
    let req = app.change_req(e);
    let (l, r) = app.change_labels(e);
    let name = e.path.clone();
    let target = crate::app::DiffTarget { name, status: if e.added { 'A' } else if e.deleted { 'D' } else { 'M' }, req };
    app.open_diff_window(e.display_path(), l, r, vec![target], 0);
}

fn change_menu(app: &mut GitLoomApp, ui: &mut Ui, e: &ChangeEntry) {
    widgets::menu_start(ui);
    if widgets::menu_item(ui, &tr("Show Diff"), "Ctrl+D", !e.deleted || e.staged || e.untracked) {
        open_diff(app, e);
    }
    if e.conflicted {
        widgets::menu_sep(ui);
        if widgets::menu_item(ui, &tr("Resolve Conflicts..."), "", true) {
            app.open_conflicts();
        }
        return;
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Rollback..."), "Ctrl+Alt+Z", true) {
        app.rollback(vec![e.clone()]);
    }
    if e.untracked {
        if widgets::menu_item(ui, &tr("Add to Git"), "", true) {
            app.stage(vec![e.path.clone()]);
        }
    } else if e.staged {
        if widgets::menu_item(ui, &tr("Unstage"), "", true) {
            app.unstage(vec![e.path.clone()]);
        }
    } else {
        if widgets::menu_item(ui, &tr("Stage"), "", true) {
            app.stage(vec![e.path.clone()]);
        }
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Show History"), "", !e.untracked) {
        app.open_file_history(&e.path);
    }
    if widgets::menu_item(ui, &tr("Annotate"), "", !e.deleted && !e.untracked) {
        app.open_blame(&e.path);
    }
    if widgets::menu_item(ui, &tr("Show in File Manager"), "", !e.deleted) {
        app.reveal(&e.path);
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Copy Path"), "", true) {
        app.copy_text(ui.ctx(), &e.display_path());
    }
    if widgets::menu_item(ui, &tr("Copy File Name"), "", true) {
        app.copy_text(ui.ctx(), e.file_name());
    }
    widgets::menu_sep(ui);
    let path = e.path.clone();
    if widgets::menu_item(ui, &tr("Move to Default"), "", true) {
        app.move_to_changelist(&[path.clone()], None);
        app.save_settings();
    }
    for cl in app.commit.changelists.clone() {
        let p = path.clone();
        if widgets::menu_item(ui, &format!("{}: {}", tr("Move to Changelist..."), cl), "", true) {
            app.move_to_changelist(&[p], Some(&cl));
            app.save_settings();
        }
    }
    if widgets::menu_item(ui, &tr("New Changelist..."), "", true) {
        app.new_changelist_dialog();
    }
}

fn message_pane(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    // Native vertical flow: header, checks, editor, options, buttons — no manual
    // height subtraction or screen-space child rects that could overlap or clip.
    {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            widgets::dim_label(ui, &tr("Commit Message"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::button(ui, &tr("Reanalyze")) {
                    app.reanalyze_commit();
                }
                let mut recent: Vec<String> = app.settings.commit_messages.clone();
                for k in app.log.commits.iter().take(15) {
                    if !recent.contains(&k.subject) { recent.push(k.subject.clone()); }
                }
                recent.truncate(15);
                widgets::icon_menu(ui, Icon::History, &tr("Recent commit messages"), |ui| {
                    widgets::menu_start(ui);
                    if recent.is_empty() {
                        widgets::menu_item(ui, &tr("No recent messages"), "", false);
                    }
                    for s in &recent {
                        if widgets::menu_item(ui, s, "", true) {
                            app.commit.message = s.clone();
                        }
                    }
                });
            });
        });
        if app.commit.checks_run {
            let failed = app.commit.checks.iter().filter(|c| !c.ok).count();
            let summary = if failed == 0 {
                tr("Commit checks passed")
            } else {
                trf("{n} commit check(s) failed", &[("n", &failed.to_string())])
            };
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, p.field_bg);
            widgets::outline(ui.painter(), r, p.field_border);
            let painter = ui.painter().with_clip_rect(r);
            widgets::text(&painter, pos2(r.left() + 8.0, r.top() + 12.0), egui::Align2::LEFT_CENTER,
                &summary, widgets::small(), if failed == 0 { p.success } else { p.error });
            if let Some(check) = app.commit.checks.first() {
                let color = if check.ok { p.success } else { p.error };
                widgets::text(&painter, pos2(r.left() + 8.0, r.top() + 28.0), egui::Align2::LEFT_CENTER,
                    &format!("{} {}", if check.ok { "✓" } else { "✗" }, check.message), widgets::small(), color);
            }
        }
        // Editor fills the remaining height, bounded by a minimum so it never vanishes.
        let remaining = (ui.available_height() - 76.0).max(44.0);
        let resp = ui.add_sized(
            [ui.available_width(), remaining],
            egui::TextEdit::multiline(&mut app.commit.message)
                .font(egui::TextStyle::Monospace)
                .desired_rows(1)
                .frame(true),
        );
        app.commit.message_focused = resp.has_focus();
        let cw = widgets::text_w(ui.painter(), "M", widgets::mono());
        let x = resp.rect.left() + 6.0 + 72.0 * cw;
        let inner = resp.rect.shrink2(vec2(6.0, 3.0));
        if x < inner.right() {
            widgets::line(&ui.painter().with_clip_rect(inner), pos2(x, inner.top()), pos2(x, inner.bottom()), p.text_faint);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let mut author = app.commit.author.is_some();
            if ui.checkbox(&mut author, tr("Author")).changed() {
                app.commit.author = if author { Some((String::new(), String::new())) } else { None };
            }
            ui.checkbox(&mut app.commit.amend, tr("Amend commit"));
            if ui.checkbox(&mut app.commit.signoff, tr("Sign off")).changed() {
                app.save_settings();
            }
        });
        if let Some((name, email)) = app.commit.author.as_mut() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(name).hint_text(tr("Author name")).desired_width(170.0));
                ui.add(egui::TextEdit::singleline(email).hint_text(tr("Author email")).desired_width(220.0));
            });
        }
        ui.horizontal(|ui| {
            widgets::dropdown_button(ui, &tr("Commit"), |ui| {
                widgets::menu_start(ui);
                if widgets::menu_item(ui, &tr("Commit"), "Ctrl+Enter", true) {
                    app.do_commit(false);
                }
                widgets::menu_sep(ui);
                if widgets::menu_item(ui, &tr("Create Patch..."), "", true) { app.create_patch_working(); }
            });
            widgets::dropdown_button(ui, &tr("Commit and Push"), |ui| {
                widgets::menu_start(ui);
                if widgets::menu_item(ui, &tr("Commit and Push..."), "", true) {
                    app.do_commit(true);
                }
                widgets::menu_item(ui, &tr("Commit and Push (Active Changelist)"), "", false);
            });
            if app.commit.amend && widgets::button(ui, &tr("Cancel")) {
                app.commit.message.clear();
                app.commit.amend = false;
            }
        });
    }
    let _ = rect;
}

fn right_pane(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    let selected = app.commit.selected.first().cloned();
    match selected {
        None => {
            ui.painter().rect_filled(rect, 0.0, p.bg);
            widgets::empty_hint(ui, rect, &tr("Select a file to view its diff"));
        }
        Some(e) => {
            let req = app.change_req(&e);
            let (l, r) = app.change_labels(&e);
            diff_view::show(app, ui, rect, &req, &l, &r, true);
        }
    }
}

/// Keyboard shortcut target: focus the commit tool window.
pub fn focus_commit(app: &mut GitLoomApp, ctx: &egui::Context) {
    app.select_tool(ctx, ToolTab::Commit);
    app.commit.message_focused = true;
    ctx.memory_mut(|m| m.request_focus(egui::Id::new("commit_message_edit")));
}
