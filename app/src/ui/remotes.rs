//! IDEA's "Remotes" dialog: add, remove, edit and fetch remotes.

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
        .collapsible(false)
        .fixed_size([760.0, 400.0])
        .constrain(false)
        .frame(egui::Frame::new().fill(p.panel)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(10.0)
            .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(110) })
            .inner_margin(egui::Margin::symmetric(12, 10)))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let remotes = app.remotes.clone();
            let sel = app.remote_sel.clone();

            // Action bar: remote list actions on the left, Add on the right.
            ui.horizontal(|ui| {
                let selected = sel.as_ref().and_then(|s| remotes.iter().find(|r| &r.name == s));
                if widgets::button(ui, &tr("Add")) {
                    app.dialogs.push(Dialog::Remote {
                        original: None,
                        name: String::new(),
                        url: String::new(),
                        push_url: String::new(),
                        separate_push: false,
                        error: None,
                    });
                }
                if selected.is_some() && widgets::button(ui, &tr("Edit")) {
                    edit(app);
                }
                if selected.is_some() && widgets::button(ui, &tr("Fetch")) {
                    app.remote_fetch(selected.map(|r| r.name.as_str()).unwrap_or(""));
                }
                if selected.is_some() && widgets::button(ui, &tr("Refspecs")) {
                    app.open_remote_refspecs(selected.as_ref().unwrap().name.as_str());
                }
                if selected.is_some() && widgets::button(ui, &tr("Remove")) {
                    app.remote_remove(selected.map(|r| r.name.as_str()).unwrap_or(""));
                }
            });
            ui.separator();

            // Remote table inside a scroll area so it never overflows the window.
            let cols = [Col { title: "Name", width: 160.0 }, Col { title: "URL", width: FLEX }];
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(400.0)
                .show(ui, |ui| {
                    widgets::table_header(ui, &cols);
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

            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, &tr("Close")) {
                    close = true;
                }
            });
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
