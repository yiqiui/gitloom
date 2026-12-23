//! The Tags dialog: every tag with IDEA's create, delete and push actions.

use egui::Rect;
use gitloom_core::i18n::tr;
use gitloom_core::model::{format_date_time, Tag};

use crate::app::{GitLoomApp, ToolTab};
use crate::ui::{
    icons::{self, Icon},
    widgets::{self, pal, Col, FLEX},
};

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.tags {
        return;
    }
    let p = pal();
    let mut close = false;
    egui::Window::new(tr("Tags"))
        .id(egui::Id::new("tags_window"))
        .collapsible(false)
        .fixed_size([780.0, 420.0])
        .constrain(false)
        .frame(egui::Frame::new().fill(p.panel)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(10.0)
            .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(110) })
            .inner_margin(egui::Margin::symmetric(12, 10)))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let sel = app.tag_sel.clone();
            ui.horizontal(|ui| {
                if widgets::text_button(ui, &tr("New Tag...")) {
                    app.tag_dialog(None);
                }
                if widgets::text_button(ui, &tr("Delete")) {
                    if let Some(name) = sel.clone() {
                        app.delete_tag(&name);
                    }
                }
                if widgets::text_button(ui, &tr("Push")) {
                    if let Some(name) = sel.clone() {
                        app.push_tag(&name);
                    }
                }
                if widgets::text_button(ui, &tr("Fetch")) {
                    app.fetch();
                }
            });
            ui.separator();

            let tags = app.tags.clone();
            let cols = [
                Col { title: "Name", width: FLEX },
                Col { title: "Date", width: 150.0 },
                Col { title: "User", width: 150.0 },
                Col { title: "Commit", width: 100.0 },
            ];
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(400.0)
                .show(ui, |ui| {
                    widgets::table_header(ui, &cols);
                    if tags.is_empty() {
                        widgets::dim_label(ui, &tr("There are no tags"));
                    }
                    for t in &tags {
                        let (r, resp) = widgets::select_row(ui, widgets::ROW, sel.as_deref() == Some(t.name.as_str()));
                        let cells = widgets::col_rects(&cols, r);
                        icons::draw(ui.painter(), Icon::Tag, Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), egui::vec2(15.0, 15.0)), p.warning);
                        widgets::row_text(ui.painter(), cells[0], r.left() + 26.0, &t.name, widgets::font(), p.text);
                        widgets::row_text(ui.painter(), cells[1], cells[1].left() + 8.0, &format_date_time(t.time), widgets::font(), p.text_dim);
                        widgets::row_text(ui.painter(), cells[2], cells[2].left() + 8.0, &t.tagger, widgets::font(), p.text_dim);
                        widgets::row_text(ui.painter(), cells[3], cells[3].left() + 8.0, t.short_commit(), widgets::mono_small(), p.text_dim);
                        let resp = resp.on_hover_text(if t.annotated { tr("Annotated tag") } else { tr("Lightweight tag") });
                        if resp.clicked() {
                            app.tag_sel = Some(t.name.clone());
                        }
                        if resp.double_clicked() {
                            app.select_tool(ui.ctx(), ToolTab::Log);
                            app.go_to_hash(&t.commit);
                        }
                        let t = t.clone();
                        resp.context_menu(|ui| {
                            widgets::menu_start(ui);
                            if widgets::menu_item(ui, &tr("New Tag..."), "", true) {
                                app.tag_dialog(None);
                            }
                            if widgets::menu_item(ui, &tr("New Branch..."), "", true) {
                                app.new_branch_dialog(Some(t.commit.clone()));
                            }
                            widgets::menu_sep(ui);
                            if widgets::menu_item(ui, &tr("Checkout Tag"), "", true) {
                                app.checkout_tag(&t.name);
                            }
                            if widgets::menu_item(ui, &tr("Push"), "", true) {
                                app.push_tag(&t.name);
                            }
                            if widgets::menu_item(ui, &tr("Delete"), "", true) {
                                app.delete_tag(&t.name);
                            }
                            widgets::menu_sep(ui);
                            if widgets::menu_item(ui, &tr("Copy Name"), "", true) {
                                app.copy_text(ui.ctx(), &t.name);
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
        app.windows.tags = false;
    }
}

#[allow(dead_code)]
fn _unused(_: &Tag) {}
