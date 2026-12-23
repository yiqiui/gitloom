//! The Git log: commit graph, filters, commit details and the files of the selected commit.

use egui::{pos2, vec2, Align, Align2, Layout, Rect, Sense, Stroke, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{format_log_date, replace_separator, Commit};

use crate::app::{Dialog, GitLoomApp, LogScope};
use crate::ui::{diff_view, icons::{self, Icon}, widgets::{self, pal, blend, Col, FLEX}};

const ROW_H: f32 = 22.0;
const LANE_W: f32 = 12.0;
const FOOTER: f32 = 26.0;

pub fn toolbar(app: &mut GitLoomApp, ui: &mut Ui) {
    if widgets::icon_button(ui, Icon::Search, false, &tr("Go to Hash")) {
        app.dialogs.push(Dialog::GoToHash { value: String::new() });
    }
    if widgets::icon_button(ui, Icon::Refresh, false, &tr("Refresh")) {
        app.refresh(true);
    }
    if widgets::icon_button(ui, Icon::History, app.log.timeline, &tr("Timeline View")) {
        app.log.timeline = !app.log.timeline;
    }
    widgets::icon_menu(ui, Icon::More, &tr("More Actions"), |ui| {
        widgets::menu_start(ui);
        if widgets::menu_check(ui, &tr("Show Hash Column"), app.log.show_hash, "") {
            app.log.show_hash = !app.log.show_hash;
        }
        if widgets::menu_check(ui, &tr("Show Branch Names"), app.log.show_branches, "") {
            app.log.show_branches = !app.log.show_branches;
        }
        if widgets::menu_check(ui, &tr("Show Diff Preview"), app.log.preview, "") {
            app.log.preview = !app.log.preview;
        }
        widgets::menu_sep(ui);
        if widgets::menu_item(ui, &tr("Clear Filters"), "", true) {
            app.log.text.clear();
            app.log.scope = LogScope::All;
            app.reload_log();
        }
    });
}

pub fn show(app: &mut GitLoomApp, ui: &mut Ui) {
    let full = ui.max_rect();
    let bar = Rect::from_min_size(full.min, vec2(full.width(), 34.0));
    widgets::line(ui.painter(), bar.left_bottom(), bar.right_bottom(), pal().separator);
    {
        let mut c = ui.new_child(
            UiBuilder::new().id_salt(ui.next_auto_id())
                .max_rect(bar.shrink2(vec2(8.0, 4.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        c.spacing_mut().item_spacing.x = 8.0;
        match widgets::segmented(
            &mut c,
            &[
                (&tr("All branches"), app.log.scope == LogScope::All),
                (&tr("Current branch"), app.log.scope == LogScope::Current),
            ],
            "log_scope",
        ) {
            Some(0) if app.log.scope != LogScope::All => {
                app.log.scope = LogScope::All;
                app.reload_log();
            }
            Some(1) if app.log.scope != LogScope::Current => {
                app.log.scope = LogScope::Current;
                app.reload_log();
            }
            _ => {}
        }
        let field = Rect::from_min_size(c.cursor().min, vec2((c.available_width() - 10.0).max(120.0), 26.0));
        let mut f = c.new_child(UiBuilder::new().id_salt(c.next_auto_id()).max_rect(field).layout(Layout::left_to_right(Align::Center)));
        let resp = widgets::search_field(&mut f, &mut app.log.text, &tr("Filter by message, user:name, branch:name or hash"));
        if resp.changed() {
            app.reload_log();
        }
    }
    let area = Rect::from_min_size(pos2(full.left(), bar.bottom()), vec2(full.width(), full.bottom() - bar.bottom()));
    // IDEA's diff preview is a strip along the bottom of the whole log.
    let preview_on = app.log.preview && app.log.selected.is_some();
    let top_h = if preview_on {
        let min_top = 160.0_f32.min(area.height() * 0.6);
        let max_top = (area.height() - 120.0_f32.min(area.height() * 0.35)).max(min_top);
        widgets::clampf(app.log.preview_split * area.height(), min_top, max_top)
    } else {
        area.height()
    };
    let top = Rect::from_min_size(area.min, vec2(area.width(), top_h));
    // In narrow layouts (bottom dock / floating window) give the whole area to the
    // commit list instead of squeezing the details pane into a negative width.
    let details_w = 320.0;
    let min_list = 430.0;
    if top.width() < min_list + details_w + 40.0 {
        commit_list(app, ui, top);
        return;
    }
    let max_list = (top.width() - details_w - 6.0).max(min_list);
    let list_w = widgets::clampf(app.log.list_w * top.width(), min_list, max_list);
    let list = Rect::from_min_size(top.min, vec2(list_w, top.height()));
    let handle = Rect::from_min_size(pos2(list.right(), top.top()), vec2(6.0, top.height()));
    let d = widgets::drag_handle(ui, egui::Id::new("log_split"), handle, true);
    app.log.list_w = widgets::clampf((list_w + d) / top.width(), min_list / top.width(), max_list / top.width());
    widgets::line(ui.painter(), pos2(handle.center().x, top.top()), pos2(handle.center().x, top.bottom()), pal().separator);
    commit_list(app, ui, list);
    details(app, ui, Rect::from_min_size(pos2(handle.right(), top.top()), vec2(top.right() - handle.right(), top.height())));
    if !preview_on {
        return;
    }
    let split = Rect::from_min_size(pos2(area.left(), top.bottom()), vec2(area.width(), 6.0));
    let d = widgets::drag_handle(ui, egui::Id::new("log_preview_split"), split, false);
    app.log.preview_split = widgets::clampf((top_h + d) / area.height(), 0.2, 0.85);
    widgets::line(ui.painter(), split.left_center(), split.right_center(), pal().separator);
    let bottom = Rect::from_min_size(pos2(area.left(), split.bottom()), vec2(area.width(), area.bottom() - split.bottom()));
    let Some(commit) = app.log.selected.and_then(|i| app.log.commits.get(i).cloned()) else {
        return;
    };
    let (files, a, b) = app.commit_diff(&commit);
    match files.get(app.log.file_sel.unwrap_or(0)) {
        Some(f) => diff_view::show(app, ui, bottom, &f.req, &a, &b, false),
        None => {
            ui.painter().rect_filled(bottom, 0.0, pal().bg);
            widgets::empty_hint(ui, bottom, &tr("No differences"));
        }
    }
}

fn commit_list(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    let lanes = app
        .log
        .graph
        .iter()
        .map(|g| g.lanes_in.len().max(g.lanes_out.len()))
        .max()
        .unwrap_or(1);
    let graph_w = (lanes as f32 * LANE_W + 14.0).min(230.0).max(26.0);
    let mut cols = vec![
        Col { title: "Graph", width: graph_w },
        Col { title: "Message", width: FLEX },
        Col { title: "Author", width: 150.0 },
        Col { title: "Date", width: 120.0 },
    ];
    if app.log.show_hash {
        cols.push(Col { title: "Hash", width: 92.0 });
    }
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), 24.0));
    ui.painter().rect_filled(header, 0.0, p.panel);
    let head_cells = widgets::col_rects(&cols, header);
    for (c, cell) in cols.iter().zip(head_cells.iter()) {
        widgets::row_text(ui.painter(), *cell, cell.left() + 8.0, &tr(c.title), widgets::font(), p.text_dim);
        widgets::line(ui.painter(), cell.right_top(), cell.right_bottom(), p.separator);
    }
    widgets::line(ui.painter(), header.left_bottom(), header.right_bottom(), p.separator);
    let list = Rect::from_min_size(pos2(rect.left(), header.bottom()), vec2(rect.width(), rect.height() - 24.0));
    let mut c = ui.new_child(UiBuilder::new().id_salt(ui.next_auto_id()).max_rect(list).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(list);
    c.spacing_mut().item_spacing.y = 0.0;
    let n = app.log.commits.len();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_viewport(&mut c, |ui, viewport| {
            let origin = ui.cursor().min;
            let rows_h = n as f32 * ROW_H + FOOTER;
            if n > 0 && viewport.max.y > rows_h - ROW_H * 3.0 {
                app.load_more_log();
            }
            if app.log.scroll_to {
                if let Some(i) = app.log.selected {
                    let top = origin.y + i as f32 * ROW_H - viewport.min.y;
                    ui.scroll_to_rect(Rect::from_min_size(pos2(origin.x, top), vec2(list.width(), ROW_H)), Some(Align::Center));
                }
                app.log.scroll_to = false;
            }
            if n == 0 {
                let hint = if app.log.loading { tr("Loading...") } else { tr("No commits found") };
                widgets::empty_hint(ui, Rect::from_min_size(origin, vec2(list.width(), 120.0)), &hint);
                return;
            }
            // Only the rows in view get widgets; the rest of the list is blank space of the same height.
            let clip = ui.clip_rect();
            let first = ((clip.top() - origin.y) / ROW_H).floor().max(0.0) as usize;
            let last = (((clip.bottom() - origin.y) / ROW_H).ceil() as usize + 1).min(n);
            ui.add_space(first as f32 * ROW_H);
            for r in first..last {
                // A scope per row keeps its ids tied to the row, not to its place on screen.
                ui.push_id(r, |ui| commit_row(ui, app, r, &cols));
            }
            ui.add_space((n - last) as f32 * ROW_H + FOOTER);
            let footer = Rect::from_min_size(pos2(origin.x, origin.y + n as f32 * ROW_H), vec2(list.width(), FOOTER));
            footer_row(ui, app, footer);
        });
}

fn footer_row(ui: &mut Ui, app: &mut GitLoomApp, rect: Rect) {
    let p = pal();
    if app.log.exhausted || app.log.commits.is_empty() {
        return;
    }
    let resp = ui.interact(rect, egui::Id::new("log_more"), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, p.hover);
    }
    let label = if app.log.loading { tr("Loading...") } else { tr("Load more commits") };
    widgets::text(ui.painter(), rect.center(), Align2::CENTER_CENTER, &label, widgets::font(), p.accent);
    if resp.clicked() {
        app.load_more_log();
    }
}

/// One commit: graph lanes, a dot, refs, message, author, date and hash.
fn commit_row(ui: &mut Ui, app: &mut GitLoomApp, i: usize, cols: &[Col]) {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let commit = app.log.commits[i].clone();
    let graph = app.log.graph.get(i).cloned().unwrap_or_default();
    let selected = app.log.selected == Some(i);
    let on_head = app.log.on_head.contains(&commit.hash) || app.log.scope == LogScope::Current;
    let lane = p.lanes[i % p.lanes.len()];
    let bg = if selected { p.selection } else { blend(p.bg, lane, 0.07) };
    ui.painter().rect_filled(rect, 0.0, bg);
    // Timeline view: draw a date marker when the day changes.
    if app.log.timeline {
        let day = format_log_date(commit.commit_time).split(' ').next().unwrap_or("").to_string();
        let prev = if i > 0 { app.log.commits.get(i - 1).map(|c| format_log_date(c.commit_time).split(' ').next().unwrap_or("").to_string()) } else { None };
        if prev.as_deref() != Some(day.as_str()) {
            widgets::line(ui.painter(), pos2(rect.left(), rect.top()), pos2(rect.right(), rect.top()), p.text_faint);
            widgets::row_text(ui.painter(), rect, rect.left() + 4.0, &day, widgets::small(), p.text_dim);
        }
    }
    let painter = ui.painter();
    let x_of = |k: usize| rect.left() + 9.0 + k as f32 * LANE_W + LANE_W / 2.0;
    let (y0, y1, yc) = (rect.top(), rect.bottom(), rect.center().y);
    let color_of = |id: usize| p.lanes[id % p.lanes.len()];
    let path = |pts: Vec<egui::Pos2>, color| painter.add(egui::Shape::line(pts, Stroke::new(2.0f32, color)));
    for (k, lane_in) in graph.lanes_in.iter().enumerate() {
        match *lane_in {
            Some(id) if id == i => {
                let color = color_of(id);
                if k == graph.pos {
                    widgets::line(&painter, pos2(x_of(k), y0), pos2(x_of(k), yc), color);
                } else {
                    path(vec![pos2(x_of(k), y0), pos2(x_of(k), y0 + (yc - y0) * 0.5), pos2(x_of(graph.pos), yc)], color);
                }
            }
            Some(other) => widgets::line(&painter, pos2(x_of(k), y0), pos2(x_of(k), y1), color_of(other)),
            None => {}
        }
    }
    for (k, lane_out) in graph.lanes_out.iter().enumerate() {
        let Some(pid) = *lane_out else { continue };
        if graph.lanes_in.get(k).copied().flatten() != Some(pid) {
            let color = color_of(pid);
            if k == graph.pos {
                widgets::line(&painter, pos2(x_of(k), yc), pos2(x_of(k), y1), color);
            } else {
                path(vec![pos2(x_of(graph.pos), yc), pos2(x_of(graph.pos), yc + (y1 - yc) * 0.5), pos2(x_of(k), y1)], color);
            }
        } else if k != graph.pos && graph.parent_lanes.contains(&k) {
            // A parent that already runs through another lane: join it.
            path(vec![pos2(x_of(graph.pos), yc), pos2(x_of(graph.pos), yc + (y1 - yc) * 0.5), pos2(x_of(k), y1)], color_of(pid));
        }
    }
    let is_head = commit.refs.iter().any(|r| r.starts_with("HEAD"));
    painter.circle_filled(pos2(x_of(graph.pos), yc), 6.0, bg);
    painter.circle_filled(pos2(x_of(graph.pos), yc), 3.8, color_of(i));
    if is_head {
        painter.circle_stroke(pos2(x_of(graph.pos), yc), 5.4, Stroke::new(1.5f32, p.text));
    }
    let cells = widgets::col_rects(cols, rect);
    let text = if on_head { p.text } else { p.text_dim };
    let mut x = cells[1].left() + 6.0;
    if app.log.show_branches {
        let mut width = 0.0;
        for r in commit.clean_refs() {
            let (label, color) = match r.strip_prefix("tag: ") {
                Some(t) => (t.to_string(), p.warning),
                None if r.contains('/') => (r.clone(), p.text_dim),
                None => (r.clone(), p.accent),
            };
            let w = widgets::row_text(&painter, cells[1], x + width, &label, widgets::font(), color);
            width += w + 10.0;
        }
        x += width;
    }
    widgets::row_text(&painter, cells[1], x, &commit.subject, widgets::font(), text);
    widgets::row_text(&painter, cells[2], cells[2].left() + 8.0, &commit.author_name, widgets::font(), text);
    widgets::row_text(&painter, cells[3], cells[3].left() + 8.0, &format_log_date(commit.commit_time), widgets::font(), text);
    if let Some(h) = cells.get(4) {
        widgets::row_text(&painter, *h, h.left() + 8.0, commit.short_hash(), widgets::mono_small(), p.text_dim);
    }
    let resp = resp.on_hover_text(commit.message());
    if resp.clicked() {
        let modifiers = ui.ctx().input(|inp| inp.modifiers);
        if modifiers.ctrl || modifiers.command || modifiers.shift {
            if app.log.multi.contains(&i) { app.log.multi.remove(&i); }
            else { app.log.multi.insert(i); }
        } else {
            app.log.multi.clear();
            app.select_commit(i);
        }
    }
    if resp.double_clicked() {
        app.open_commit_diff(&commit);
    }
    resp.context_menu(|ui| commit_menu(app, ui, &commit));
}

fn commit_menu(app: &mut GitLoomApp, ui: &mut Ui, c: &Commit) {
    widgets::menu_start(ui);
    if widgets::menu_item(ui, &tr("Show Diff"), "Ctrl+D", true) {
        app.open_commit_diff(c);
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Checkout Revision"), "", true) {
        let rev = c.hash.clone();
        let message = tr("You are about to switch to a detached revision. Proceed?");
        let action: crate::app::BoxAction = Box::new(move |app: &mut GitLoomApp| app.checkout_revision(&rev));
        app.confirm(tr("Checkout"), message, tr("Checkout"), false, action);
    }
    if widgets::menu_item(ui, &tr("New Branch..."), "", true) {
        app.new_branch_dialog(Some(c.hash.clone()));
    }
    if widgets::menu_item(ui, &tr("New Tag..."), "", true) {
        app.tag_dialog(Some(c.hash.clone()));
    }
    widgets::menu_sep(ui);
    let busy = app.status.in_progress.is_some();
    if widgets::menu_item(ui, &tr("Cherry-Pick"), "", !busy) {
        app.cherry_pick(&c.hash);
    }
    if widgets::menu_item(ui, &tr("Revert Commit"), "", !busy) {
        app.revert(&c.hash);
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Interactive Rebase from Here..."), "", !busy) {
        app.open_rebase_todo(&c.hash);
    }
    if widgets::menu_item(ui, &tr("Optimize commits"), "", !busy) {
        app.optimize_commits(&c.hash, &c.subject);
    }
    let is_head = app.status.oid.as_deref() == Some(c.hash.as_str());
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Undo Commit..."), "", is_head && !busy) {
        let subject = c.subject.clone();
        let message = trf("Are you sure you want to undo the commit \"{msg}\"? The changes will stay in the working tree.", &[("msg", &subject)]);
        let action: crate::app::BoxAction = Box::new(|app: &mut GitLoomApp| app.undo_commit());
        app.confirm(tr("Undo Commit"), message, tr("Undo"), false, action);
    }
    if widgets::menu_item(ui, &tr("Edit Commit Message..."), "", is_head && !busy) {
        app.tab = crate::app::ToolTab::Commit;
        app.commit.message = c.message();
        app.commit.amend = true;
    }
    if widgets::menu_item(ui, &tr("Reset Current Branch to Here..."), "", !busy) {
        app.reset_dialog(&c.hash, &c.subject);
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Copy Revision Number"), "", true) {
        app.copy_text(ui.ctx(), &c.hash);
    }
    if widgets::menu_item(ui, &tr("Copy Short Revision Number"), "", true) {
        app.copy_text(ui.ctx(), c.short_hash());
    }
    if widgets::menu_item(ui, &tr("Compare Versions"), "", app.log.multi.len() >= 2) {
        app.compare_selected_commits();
    }
    if widgets::menu_item(ui, &tr("Open Commit on {host}"), "", true) {
        app.open_commit_on_host(&c.hash);
    }
    if widgets::menu_item(ui, &tr("Copy Subject"), "", true) {
        app.copy_text(ui.ctx(), &c.subject);
    }
    if widgets::menu_item(ui, &tr("Copy Message"), "", true) {
        app.copy_text(ui.ctx(), &c.message());
    }
}

fn details(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    let Some(i) = app.log.selected else {
        ui.painter().rect_filled(rect, 0.0, p.bg);
        widgets::empty_hint(ui, rect, &tr("Select a commit to see its details"));
        return;
    };
    let Some(commit) = app.log.commits.get(i).cloned() else {
        return;
    };
    ui.painter().rect_filled(rect, 0.0, p.bg);
    info(app, ui, rect, &commit);
}

fn info(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, c: &Commit) {
    let p = pal();
    let mut sc = ui.new_child(UiBuilder::new().id_salt(ui.next_auto_id()).max_rect(rect).layout(Layout::top_down(Align::Min)));
    sc.set_clip_rect(rect);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .id_salt("log_details")
        .show(&mut sc, |ui| {
            ui.set_clip_rect(rect);
            ui.set_width(rect.width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(c.short_hash()).font(widgets::mono()).color(p.text_dim)));
                if widgets::icon_button(ui, Icon::Clone, false, &tr("Copy Revision Number")) {
                    app.copy_text(ui.ctx(), &c.hash);
                }
                if widgets::icon_button(ui, Icon::Diff, false, &tr("Show Diff")) {
                    app.open_commit_diff(c);
                }
            });
            ui.add(egui::Label::new(egui::RichText::new(&c.subject).font(widgets::bold()).color(p.text)).wrap_mode(egui::TextWrapMode::Wrap));
            if !c.body.trim().is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(c.body.trim_end()).font(widgets::font()).color(p.text_dim)).wrap_mode(egui::TextWrapMode::Wrap));
            }
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                widgets::dim_label(ui, &format!("{} ", tr("Author:")));
                ui.label(egui::RichText::new(format!("{} <{}>", c.author_name, c.author_email)).font(widgets::font()).color(p.text));
            });
            ui.horizontal_wrapped(|ui| {
                widgets::dim_label(ui, &format!("{} ", tr("Date:")));
                ui.label(egui::RichText::new(gitloom_core::model::format_date_time(c.commit_time)).font(widgets::font()).color(p.text));
            });
            if c.committer_name != c.author_name || c.committer_email != c.author_email {
                ui.horizontal_wrapped(|ui| {
                    widgets::dim_label(ui, &format!("{} ", tr("Committer:")));
                    ui.label(egui::RichText::new(format!("{} <{}>", c.committer_name, c.committer_email)).font(widgets::font()).color(p.text));
                });
            }
            if !c.parents.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    widgets::dim_label(ui, &format!("{} ", tr("Parents:")));
                    for h in &c.parents {
                        let short = h.get(..9).unwrap_or(h).to_string();
                        if widgets::chip(ui, &short, p.accent).clicked() {
                            app.go_to_hash(h);
                        }
                    }
                });
            }
            let refs = c.clean_refs();
            if !refs.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    widgets::dim_label(ui, &format!("{} ", tr("Branches and tags:")));
                    for r in refs {
                        let (label, color, is_tag) = match r.strip_prefix("tag: ") {
                            Some(t) => (t.to_string(), p.warning, true),
                            None => (r.clone(), p.accent, false),
                        };
                        if widgets::chip(ui, &label, color).clicked() && !is_tag && !r.contains('/') {
                            app.checkout(&r);
                        }
                    }
                });
            }
            ui.add_space(4.0);
            file_rows(app, ui, c);
            ui.add_space(8.0);
        });
}

fn file_rows(app: &mut GitLoomApp, ui: &mut Ui, c: &Commit) {
    let p = pal();
    let (files, a, b) = app.commit_diff(c);
    widgets::section_header_label(ui, &trf("Changes ({n})", &[("n", &files.len().to_string())]));
    if app.log.loading_files.contains(&c.hash) {
        widgets::dim_label(ui, &tr("Loading..."));
        return;
    }
    if files.is_empty() {
        widgets::dim_label(ui, &tr("There are no file changes in this commit"));
        return;
    }
    for (k, f) in files.iter().enumerate() {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), widgets::ROW), Sense::click());
        let selected = app.log.file_sel == Some(k);
        if selected {
            ui.painter().rect_filled(rect, 0.0, p.selection);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, p.hover);
        }
        let color = p.status_color(f.status);
        icons::draw(ui.painter(), Icon::File, Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(15.0, 15.0)), color);
        let name = f.name.rsplit('/').next().unwrap_or(&f.name);
        let nw = widgets::row_text(ui.painter(), rect, rect.left() + 25.0, name, widgets::font(), color);
        let dir = match f.name.rfind('/') {
            Some(k) => replace_separator(&f.name[..k]),
            None => String::new(),
        };
        if !dir.is_empty() {
            widgets::row_text(ui.painter(), rect, rect.left() + 25.0 + nw + 6.0, &dir, widgets::font(), p.text_dim);
        }
        let resp = resp.on_hover_text(replace_separator(&f.name));
        if resp.clicked() {
            app.log.file_sel = Some(k);
        }
        if resp.double_clicked() {
            app.open_diff_window(c.subject.clone(), a.clone(), b.clone(), files.clone(), k);
        }
        let path = f.name.clone();
        let status = f.status;
        resp.context_menu(|ui| {
            widgets::menu_start(ui);
            if widgets::menu_item(ui, &tr("Show Diff"), "", true) {
                app.open_diff_window(c.subject.clone(), a.clone(), b.clone(), files.clone(), k);
            }
            widgets::menu_sep(ui);
            if widgets::menu_item(ui, &tr("Show History"), "", true) {
                app.open_file_history(&path);
            }
            if widgets::menu_item(ui, &tr("Annotate"), "", status != 'D') {
                app.open_blame(&path);
            }
            widgets::menu_sep(ui);
            if widgets::menu_item(ui, &tr("Copy Path"), "", true) {
                app.copy_text(ui.ctx(), &replace_separator(&path));
            }
        });
    }
}
