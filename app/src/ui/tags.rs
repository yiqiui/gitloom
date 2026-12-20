//! The Tags dialog: every tag with IDEA's create, delete and push actions.

use egui::{pos2, vec2, Align, Layout, Rect, Ui, UiBuilder};
use gitloom_core::i18n::tr;
use gitloom_core::model::{format_date_time, Tag};

use crate::app::{GitLoomApp, ToolTab};
use crate::ui::{icons::{self, Icon}, widgets::{self, pal, Col, FLEX}};

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.tags {
        return;
    }
    let p = pal();
    let mut close = false;
    egui::Window::new(tr("Tags"))
        .id(egui::Id::new("tags_window"))
        .default_size([840.0, 460.0])
        .vscroll(false)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(640.0, 320.0));
            let full = ui.max_rect();
            let bar = Rect::from_min_size(full.min, vec2(full.width(), 30.0));
            widgets::line(ui.painter(), bar.left_bottom(), bar.right_bottom(), p.separator);
            {
                let mut c = ui.new_child(
                    UiBuilder::new()
                        .max_rect(bar.shrink2(vec2(4.0, 0.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                if widgets::text_button(&mut c, &tr("New Tag...")) {
                    app.tag_dialog(None);
                }
                let sel = app.tag_sel.clone();
                if widgets::text_button(&mut c, &tr("Delete")) {
                    if let Some(name) = sel.clone() {
                        app.delete_tag(&name);
                    }
                }
                if widgets::text_button(&mut c, &tr("Push")) {
                    if let Some(name) = sel.clone() {
                        app.push_tag(&name);
                    }
                }
                if widgets::text_button(&mut c, &tr("Fetch")) {
                    app.fetch();
                }
            }
            let tags = app.tags.clone();
            let sel = app.tag_sel.clone();
            let cols = [
                Col { title: "Name", width: FLEX },
                Col { title: "Date", width: 150.0 },
                Col { title: "User", width: 150.0 },
                Col { title: "Commit", width: 100.0 },
            ];
            let list = Rect::from_min_size(pos2(full.left(), bar.bottom()), vec2(full.width(), full.height() - bar.height() - 42.0));
            let mut c = ui.new_child(UiBuilder::new().max_rect(list).layout(Layout::top_down(Align::Min)));
            c.set_clip_rect(list);
            widgets::table_header(&mut c, &cols);
            let body = Rect::from_min_size(pos2(list.left(), list.top() + 24.0), vec2(list.width(), list.height() - 24.0));
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut c, |ui| {
                    ui.set_clip_rect(body);
                    ui.set_width(body.width());
                    if tags.is_empty() {
                        widgets::dim_label(ui, &tr("There are no tags"));
                    }
                    for t in &tags {
                        let (r, resp) = widgets::select_row(ui, widgets::ROW, sel.as_deref() == Some(t.name.as_str()));
                        let cells = widgets::col_rects(&cols, r);
                        icons::draw(ui.painter(), Icon::Tag, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(15.0, 15.0)), p.warning);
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
            let bottom = Rect::from_min_size(pos2(full.left(), list.bottom() + 8.0), vec2(full.width(), 30.0));
            let mut b = ui.new_child(UiBuilder::new().max_rect(bottom).layout(Layout::right_to_left(Align::Center)));
            if widgets::button(&mut b, &tr("Close")) {
                close = true;
            }
        });
    if close {
        app.windows.tags = false;
    }
}

#[allow(dead_code)]
fn _unused(_: &Tag) {}
