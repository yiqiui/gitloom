//! The Stashes dialog: list of stashes with IDEA's apply, view, drop and branch actions.

use egui::{pos2, vec2, Align, Layout, Rect, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{format_date_time, Stash};

use crate::app::{Dialog, GitLoomApp};
use crate::ui::{icons::{self, Icon}, widgets::{self, pal, Col, FLEX}};

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.stashes {
        return;
    }
    let p = pal();
    let mut close = false;
    egui::Window::new(tr("Stashes"))
        .id(egui::Id::new("stashes_window"))
        .default_size([820.0, 450.0])
        .vscroll(false)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(640.0, 320.0));
            let full = ui.max_rect();
            if app.stashes_loading && app.stashes.is_empty() {
                widgets::dim_label(ui, &tr("Loading..."));
                return;
            }
            let stashes = app.stashes.clone();
            let sel = app.stash_sel;
            let cols = [
                Col { title: "Message", width: FLEX },
                Col { title: "Date", width: 150.0 },
                Col { title: "User", width: 130.0 },
            ];
            let panel_w = 190.0;
            let list = Rect::from_min_size(full.min, vec2(full.width() - panel_w, full.height() - 42.0));
            let mut c = ui.new_child(UiBuilder::new().max_rect(list).layout(Layout::top_down(Align::Min)));
            c.set_clip_rect(list);
            widgets::table_header(&mut c, &cols);
            let body = Rect::from_min_size(pos2(list.left(), list.top() + 24.0), vec2(list.width(), list.height() - 24.0));
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut c, |ui| {
                    ui.set_clip_rect(body);
                    ui.set_width(body.width());
                    if stashes.is_empty() {
                        widgets::dim_label(ui, &tr("There are no stashes"));
                    }
                    for s in &stashes {
                        let (r, resp) = widgets::select_row(ui, widgets::ROW, sel == Some(s.index));
                        let cells = widgets::col_rects(&cols, r);
                        icons::draw(ui.painter(), Icon::Stash, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(15.0, 15.0)), p.text_dim);
                        widgets::row_text(ui.painter(), cells[0], r.left() + 26.0, &s.message, widgets::font(), p.text);
                        widgets::row_text(ui.painter(), cells[1], cells[1].left() + 8.0, &format_date_time(s.time), widgets::font(), p.text_dim);
                        widgets::row_text(ui.painter(), cells[2], cells[2].left() + 8.0, &s.author, widgets::font(), p.text_dim);
                        let resp = resp.on_hover_text(s.short_hash().to_string());
                        if resp.clicked() {
                            app.stash_sel = Some(s.index);
                        }
                        if resp.double_clicked() {
                            app.stash_sel = Some(s.index);
                            app.open_stash_diff(s.index);
                        }
                        let s = s.clone();
                        resp.context_menu(|ui| {
                            widgets::menu_start(ui);
                            if widgets::menu_item(ui, &tr("View"), "", true) {
                                app.open_stash_diff(s.index);
                            }
                            if widgets::menu_item(ui, &tr("Apply"), "", true) {
                                app.stash_apply(s.index, false);
                            }
                            if widgets::menu_item(ui, &tr("Pop"), "", true) {
                                app.stash_apply(s.index, true);
                            }
                            widgets::menu_sep(ui);
                            if widgets::menu_item(ui, &tr("Drop"), "", true) {
                                app.stash_drop(s.index);
                            }
                        });
                    }
                });
            let panel = Rect::from_min_size(pos2(list.right() + 14.0, full.top()), vec2(panel_w - 14.0, list.height()));
            action_panel(app, ui, panel, sel);
            let bottom = Rect::from_min_size(pos2(full.left(), list.bottom() + 8.0), vec2(full.width(), 30.0));
            let mut b = ui.new_child(UiBuilder::new().max_rect(bottom).layout(Layout::right_to_left(Align::Center)));
            if widgets::button(&mut b, &tr("Close")) {
                close = true;
            }
        });
    if close {
        app.windows.stashes = false;
    }
}

fn action_panel(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, sel: Option<usize>) {
    let mut c = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(2.0, 0.0)))
            .layout(Layout::top_down(Align::Min)),
    );
    c.spacing_mut().item_spacing.y = 6.0;
    let w = rect.width() - 4.0;
    let has = sel.is_some();
    let act = |ui: &mut Ui, label: &str, enabled: bool| {
        if enabled {
            ui.add_sized([w, 28.0], egui::Button::new(label)).clicked()
        } else {
            ui.add_sized([w, 28.0], egui::Button::new(label).sense(egui::Sense::hover()));
            false
        }
    };
    if act(&mut c, &tr("View"), has) {
        app.open_stash_diff(sel.unwrap_or(0));
    }
    if act(&mut c, &tr("Apply"), has) {
        app.stash_apply(sel.unwrap_or(0), false);
    }
    if act(&mut c, &tr("Pop"), has) {
        app.stash_apply(sel.unwrap_or(0), true);
    }
    if act(&mut c, &tr("Unshelve"), has) {
        app.unshelve(sel.unwrap_or(0));
    }
    if act(&mut c, &tr("New Branch..."), has) {
        app.dialogs.push(Dialog::StashBranch { index: sel.unwrap_or(0), name: String::new() });
    }
    c.add_space(10.0);
    if act(&mut c, &tr("Drop"), has) {
        app.stash_drop(sel.unwrap_or(0));
    }
    if act(&mut c, &tr("Clear All"), !app.stashes.is_empty()) {
        app.stash_clear();
    }
}

