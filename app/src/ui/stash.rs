//! The Stashes dialog: list of stashes with IDEA's apply, view, drop and branch actions.

use egui::Rect;
use gitloom_core::i18n::tr;
use gitloom_core::model::format_date_time;

use crate::app::{Dialog, GitLoomApp};
use crate::ui::{
    icons::{self, Icon},
    widgets::{self, pal, Col, FLEX},
};

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.stashes {
        return;
    }
    let p = pal();
    let mut close = false;
    egui::Window::new(tr("Stashes"))
        .id(egui::Id::new("stashes_window"))
        .collapsible(false)
        .fixed_size([780.0, 420.0])
        .constrain(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(egui::Frame::new().fill(p.panel)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(10.0)
            .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(110) })
            .inner_margin(egui::Margin::symmetric(12, 10)))
        .show(ctx, |ui| {
            let sel = app.stash_sel;
            if app.stashes_loading && app.stashes.is_empty() {
                widgets::dim_label(ui, &tr("Loading..."));
                return;
            }

            // Action bar above the list; every button stays inside the window frame.
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, &tr("Stash Changes...")) {
                    app.stash_dialog();
                }
                ui.separator();
                let has = sel.is_some();
                if has && widgets::button(ui, &tr("View")) {
                    app.open_stash_diff(sel.unwrap_or(0));
                }
                if has && widgets::button(ui, &tr("Apply")) {
                    app.stash_apply(sel.unwrap_or(0), false);
                }
                if has && widgets::button(ui, &tr("Pop")) {
                    app.stash_apply(sel.unwrap_or(0), true);
                }
                if has && widgets::button(ui, &tr("Unshelve")) {
                    app.unshelve(sel.unwrap_or(0));
                }
                if has && widgets::button(ui, &tr("New Branch...")) {
                    app.dialogs.push(Dialog::StashBranch { index: sel.unwrap_or(0), name: String::new() });
                }
                if has && widgets::button(ui, &tr("Drop")) {
                    app.stash_drop(sel.unwrap_or(0));
                }
                if !app.stashes.is_empty() && widgets::button(ui, &tr("Clear All")) {
                    app.stash_clear();
                }
            });
            ui.separator();

            let stashes = app.stashes.clone();
            let cols = [
                Col { title: "Message", width: FLEX },
                Col { title: "Date", width: 150.0 },
                Col { title: "User", width: 130.0 },
            ];
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(400.0)
                .show(ui, |ui| {
                    widgets::table_header(ui, &cols);
                    if stashes.is_empty() {
                        widgets::dim_label(ui, &tr("There are no stashes"));
                    }
                    for s in &stashes {
                        let (r, resp) = widgets::select_row(ui, widgets::ROW, sel == Some(s.index));
                        let cells = widgets::col_rects(&cols, r);
                        icons::draw(ui.painter(), Icon::Stash, Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), egui::vec2(15.0, 15.0)), p.text_dim);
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

            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, &tr("Close")) {
                    close = true;
                }
            });
        });
    if close {
        app.windows.stashes = false;
    }
}
