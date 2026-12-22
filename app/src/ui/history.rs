//! The "File History" window: the commits that touched one file, with the diff of the selected one.

use egui::{pos2, vec2, Align, Layout, Rect, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{format_date_time, replace_separator, HistoryEntry};
use gitloom_core::service::EMPTY_TREE;

use crate::app::{DiffTarget, GitLoomApp};
use crate::ui::{diff_view, icons::{self, Icon}, widgets::{self, pal, Col, FLEX}};

fn targets(path: &str, entries: &[HistoryEntry]) -> Vec<DiffTarget> {
    entries
        .iter()
        .map(|e| {
            let file = e.change.as_ref().map(|c| c.path.clone()).unwrap_or_else(|| path.to_string());
            let status = e.change.as_ref().map(|c| c.status).unwrap_or('M');
            DiffTarget {
                name: file.clone(),
                status,
                req: gitloom_core::model::DiffRequest::new(gitloom_core::model::DiffSpec::Revisions {
                    a: e.commit.parents.first().cloned().unwrap_or_else(|| EMPTY_TREE.to_string()),
                    b: e.commit.hash.clone(),
                    old_path: e.change.as_ref().and_then(|c| c.old_path.clone()),
                    path: file,
                    status,
                }),
            }
        })
        .collect()
}

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.history {
        return;
    }
    let p = pal();
    let path = app.history.path.clone();
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let mut open = true;
    egui::Window::new(trf("History: {name}", &[("name", &name)]))
        .id(egui::Id::new("history_window"))
        .open(&mut open)
        .default_size([960.0, 620.0])
        .min_size([640.0, 360.0])
        .max_size([1100.0, 760.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .vscroll(false)
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let top = Rect::from_min_size(full.min, vec2(full.width(), 26.0));
            widgets::row_text(ui.painter(), top, top.left() + 2.0, &replace_separator(&path), widgets::font(), p.text_dim);
            widgets::line(ui.painter(), top.left_bottom(), top.right_bottom(), p.separator);
            let area = Rect::from_min_size(pos2(full.left(), top.bottom()), vec2(full.width(), full.bottom() - top.bottom()));
            let total = area.height();
            let list_h = widgets::clampf(app.history.split * total, 60.0, (total - 80.0).max(61.0));
            let list_rect = Rect::from_min_size(area.min, vec2(area.width(), list_h - 3.0));
            let handle = Rect::from_min_size(pos2(area.left(), list_rect.bottom()), vec2(area.width(), 6.0));
            app.history.split = ((list_h + widgets::drag_handle(ui, egui::Id::new("history_split"), handle, false)) / total).clamp(0.1, 0.9);
            let diff = Rect::from_min_size(pos2(area.left(), handle.bottom()), vec2(area.width(), area.bottom() - handle.bottom()));
            list(app, ui, list_rect, &path, &name);
            diff_pane(app, ui, diff, &path);
        });
    if !open {
        app.windows.history = false;
    }
}

fn list(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, path: &str, name: &str) {
    let p = pal();
    let cols = [
        Col { title: "Message", width: FLEX },
        Col { title: "Date", width: 150.0 },
        Col { title: "Author", width: 140.0 },
        Col { title: "Hash", width: 90.0 },
    ];
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(rect);
    widgets::table_header(&mut c, &cols);
    let body = Rect::from_min_size(pos2(rect.left(), rect.top() + 24.0), vec2(rect.width(), rect.height() - 24.0));
    let entries = app.history.entries.clone();
    let sel = app.history.selected;
    let loading = app.history.loading;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .id_salt("history_list")
        .show(&mut c, |ui| {
            ui.set_clip_rect(body);
            ui.set_width(body.width());
            if loading && entries.is_empty() {
                widgets::dim_label(ui, &tr("Loading..."));
            } else if entries.is_empty() {
                widgets::dim_label(ui, &tr("There is no history for this file"));
            }
            for (i, e) in entries.iter().enumerate() {
                let (r, resp) = widgets::select_row(ui, widgets::ROW, sel == Some(i));
                let cells = widgets::col_rects(&cols, r);
                let color = e.change.as_ref().map(|c| p.status_color(c.status)).unwrap_or(p.text);
                icons::draw(ui.painter(), Icon::File, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(15.0, 15.0)), color);
                let mut x = r.left() + 26.0;
                x += widgets::row_text(ui.painter(), cells[0], x, &e.commit.subject, widgets::font(), p.text);
                if let Some(old) = e.change.as_ref().and_then(|c| c.old_path.as_deref()) {
                    widgets::row_text(ui.painter(), cells[0], x + 8.0, &trf("(renamed from {name})", &[("name", old)]), widgets::font(), p.renamed);
                }
                widgets::row_text(ui.painter(), cells[1], cells[1].left() + 8.0, &format_date_time(e.commit.commit_time), widgets::font(), p.text_dim);
                widgets::row_text(ui.painter(), cells[2], cells[2].left() + 8.0, &e.commit.author_name, widgets::font(), p.text_dim);
                widgets::row_text(ui.painter(), cells[3], cells[3].left() + 8.0, e.commit.short_hash(), widgets::mono_small(), p.text_dim);
                if resp.clicked() {
                    app.history.selected = Some(i);
                }
                if resp.double_clicked() {
                    app.history.selected = Some(i);
                    let title = trf("History: {name}", &[("name", name)]);
                    app.open_diff_window(title, "HEAD".to_string(), "WORKTREE".to_string(), targets(path, &entries), i);
                }
                let commit = e.commit.clone();
                resp.context_menu(|ui| {
                    widgets::menu_start(ui);
                    if widgets::menu_item(ui, &tr("Show Diff"), "", true) {
                        let (files, a, b) = app.commit_diff(&commit);
                        app.open_diff_window(commit.subject.clone(), a, b, files, 0);
                    }
                    if widgets::menu_item(ui, &tr("Copy Revision Number"), "", true) {
                        app.copy_text(ui.ctx(), &commit.hash);
                    }
                });
            }
        });
}

fn diff_pane(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, path: &str) {
    let p = pal();
    let entries = &app.history.entries;
    let Some(e) = app.history.selected.and_then(|i| entries.get(i).cloned()) else {
        ui.painter().rect_filled(rect, 0.0, p.bg);
        widgets::empty_hint(ui, rect, &tr("Select a revision to see its diff"));
        return;
    };
    let all = targets(path, std::slice::from_ref(&e));
    let Some(t) = all.first() else {
        widgets::empty_hint(ui, rect, &tr("There are no file changes in this revision"));
        return;
    };
    let a = e.commit.parents.first().map(|h| h.get(..9).unwrap_or(h).to_string()).unwrap_or_else(|| "000000000".to_string());
    diff_view::show(app, ui, rect, &t.req, &a, e.commit.short_hash(), false);
}
