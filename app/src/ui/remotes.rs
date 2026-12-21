//! IDEA's "Remotes" dialog: add, remove, edit and fetch remotes.

use egui::{pos2, vec2, Align, Layout, Rect, Ui, UiBuilder};
use gitloom_core::i18n::tr;
use gitloom_core::model::Remote;

use crate::app::{Dialog, GitLoomApp};
use crate::ui::widgets::{self, pal, Col, FLEX};

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.remotes {
        return;
    }
    let p = pal();
    let mut close = false;
    egui::Window::new(tr("Remotes"))
        .id(egui::Id::new("remotes_window"))
        .default_size([760.0, 380.0])
        .vscroll(false)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(600.0, 260.0));
            let full = ui.max_rect();
            let remotes = app.remotes.clone();
            let sel = app.remote_sel.clone();
            let cols = [Col { title: "Name", width: 160.0 }, Col { title: "URL", width: FLEX }];
            let panel_w = 150.0;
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
                    if remotes.is_empty() {
                        widgets::dim_label(ui, &tr("There are no remotes"));
                    }
                    for r in &remotes {
                        let (rect, resp) = widgets::select_row(ui, widgets::ROW, sel.as_deref() == Some(r.name.as_str()));
                        let cells = widgets::col_rects(&cols, rect);
                        widgets::row_text(ui.painter(), cells[0], rect.left() + 8.0, &r.name, widgets::font(), p.text);
                        widgets::row_text(ui.painter(), cells[1], cells[1].left() + 8.0, &r.fetch_url, widgets::font(), p.text_dim);
                        let resp = resp.on_hover_text(format!("{}\n{}", r.fetch_url, r.push_url));
                        if resp.clicked() {
                            app.remote_sel = Some(r.name.clone());
                        }
                        if resp.double_clicked() {
                            app.remote_sel = Some(r.name.clone());
                            edit(app);
                        }
                        let remote = r.clone();
                        resp.context_menu(|ui| {
                            widgets::menu_start(ui);
                            if widgets::menu_item(ui, &tr("Edit"), "", true) {
                                app.remote_sel = Some(remote.name.clone());
                                edit(app);
                            }
                            if widgets::menu_item(ui, &tr("Fetch"), "", true) {
                                app.remote_fetch(&remote.name);
                            }
                            widgets::menu_sep(ui);
                            if widgets::menu_item(ui, &tr("Remove"), "", true) {
                                app.remote_remove(&remote.name);
                            }
                        });
                    }
                });
            let panel = Rect::from_min_size(pos2(list.right() + 14.0, full.top()), vec2(panel_w - 14.0, list.height()));
            let mut a = ui.new_child(
                UiBuilder::new()
                    .max_rect(panel.shrink2(vec2(2.0, 0.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            a.spacing_mut().item_spacing.y = 6.0;
            let w = panel.width() - 4.0;
            let selected = sel.as_ref().and_then(|s| remotes.iter().find(|r| &r.name == s));
            if a.add_sized([w, 28.0], egui::Button::new(tr("Add"))).clicked() {
                app.dialogs.push(Dialog::Remote {
                    original: None,
                    name: String::new(),
                    url: String::new(),
                    push_url: String::new(),
                    separate_push: false,
                    error: None,
                });
            }
            if selected.is_some() && a.add_sized([w, 28.0], egui::Button::new(tr("Edit"))).clicked() {
                edit(app);
            }
            if selected.is_some() && a.add_sized([w, 28.0], egui::Button::new(tr("Fetch"))).clicked() {
                app.remote_fetch(selected.map(|r| r.name.as_str()).unwrap_or(""));
            }
            if selected.is_some() && a.add_sized([w, 28.0], egui::Button::new(tr("Refspecs"))).clicked() {
                app.open_remote_refspecs(selected.as_ref().unwrap().name.as_str());
            }
            a.add_space(10.0);
            if selected.is_some() && a.add_sized([w, 28.0], egui::Button::new(tr("Remove"))).clicked() {
                app.remote_remove(selected.map(|r| r.name.as_str()).unwrap_or(""));
            }
            let bottom = Rect::from_min_size(pos2(full.left(), list.bottom() + 8.0), vec2(full.width(), 30.0));
            let mut b = ui.new_child(UiBuilder::new().max_rect(bottom).layout(Layout::right_to_left(Align::Center)));
            if b.add_sized([90.0, 28.0], egui::Button::new(tr("Close"))).clicked() {
                close = true;
            }
        });
    if close {
        app.windows.remotes = false;
    }
}

fn edit(app: &mut GitLoomApp) {
    let sel = app.remote_sel.clone();
    let remote: Option<Remote> = sel.as_ref().and_then(|s| app.remotes.iter().find(|r| &r.name == s)).cloned();
    let (name, url, push_url) = match &remote {
        Some(r) => (r.name.clone(), r.fetch_url.clone(), if r.push_url != r.fetch_url { r.push_url.clone() } else { String::new() }),
        None => (String::new(), String::new(), String::new()),
    };
    app.dialogs.push(Dialog::Remote {
        original: remote.map(|r| r.name),
        name,
        url,
        separate_push: !push_url.is_empty(),
        push_url,
        error: None,
    });
}
