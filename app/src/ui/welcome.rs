//! The screen shown when no repository is open: clone, open, and recent repositories.

use egui::{pos2, vec2, Align2, Layout, Rect, Sense, Stroke};

use crate::app::{Dialog, GitLoomApp, Notice};
use crate::ui::{icons::{self, Icon}, widgets::{self, pal}};

pub fn show(app: &mut GitLoomApp, ctx: &egui::Context) {
    let p = pal();
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(p.bg))
        .show(ctx, |ui| {
            let area = ui.max_rect();
            let card = Rect::from_center_size(area.center() + vec2(0.0, -10.0), vec2(620.0, 470.0));
            ui.painter().rect_filled(card.expand2(vec2(2.0, 4.0)), 12.0, p.separator.gamma_multiply(0.6));
            ui.painter().rect_filled(card, 12.0, p.panel);
            widgets::outline(ui.painter(), card, p.border);
            let logo = Rect::from_center_size(pos2(card.center().x, card.top() + 62.0), vec2(84.0, 84.0));
            icons::draw(ui.painter(), Icon::Logo, logo, p.accent);
            widgets::text(ui.painter(), pos2(card.center().x, card.top() + 150.0), Align2::CENTER_CENTER, "GitLoom", widgets::heading(), p.text);
            widgets::text(
                ui.painter(),
                pos2(card.center().x, card.top() + 178.0),
                Align2::CENTER_CENTER,
                &gitloom_core::i18n::tr("A Git client with the feel of IntelliJ IDEA"),
                widgets::font(),
                p.text_dim,
            );
            let buttons = Rect::from_center_size(pos2(card.center().x, card.top() + 222.0), vec2(380.0, 30.0));
            widgets::child(ui, buttons, Layout::left_to_right(egui::Align::Center), |ui| {
                if widgets::primary_button(ui, &gitloom_core::i18n::tr("Open Repository")) {
                    if let Some(dir) = app.pick_folder() {
                        app.open_repo(dir);
                    }
                }
                if widgets::button(ui, &gitloom_core::i18n::tr("Clone Repository")) {
                    app.dialogs.push(Dialog::Clone {
                        url: String::new(),
                        dir: app.settings.default_clone_dir.clone().unwrap_or_default(),
                        running: false,
                        error: None,
                    });
                }
            });
            widgets::text(
                ui.painter(),
                pos2(card.left() + 40.0, card.top() + 278.0),
                Align2::LEFT_CENTER,
                &gitloom_core::i18n::tr("Recent repositories"),
                widgets::font(),
                p.text_dim,
            );
            let list = Rect::from_min_size(pos2(card.left() + 40.0, card.top() + 294.0), vec2(card.width() - 80.0, 116.0));
            let mut scroll = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(list)
                    .layout(Layout::top_down(egui::Align::Min)),
            );
            scroll.set_clip_rect(list);
            egui::ScrollArea::vertical()
                .max_height(list.height())
                .auto_shrink([false, false])
                .show(&mut scroll, |ui| {
                    ui.set_width(list.width());
                    let recents: Vec<String> = app.settings.recent_repos.clone();
                    if recents.is_empty() {
                        widgets::dim_label(ui, &gitloom_core::i18n::tr("No recent repositories"));
                    }
                    for path in recents.iter().take(10) {
                        let name = std::path::Path::new(path)
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.clone());
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, 4.0, p.hover);
                        }
                        icons::draw(ui.painter(), Icon::Folder, Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(15.0, 15.0)), p.text_dim);
                        let nw = widgets::row_text(ui.painter(), rect, rect.left() + 30.0, &name, widgets::font(), p.text);
                        widgets::row_text(ui.painter(), rect, rect.left() + 30.0 + nw + 10.0, path, widgets::font(), p.text_faint);
                        let resp = resp.on_hover_text(path.to_string());
                        if resp.clicked() {
                            app.open_repo(std::path::PathBuf::from(path));
                        }
                        resp.context_menu(|ui| {
                            if widgets::menu_item(ui, &gitloom_core::i18n::tr("Remove from Recent Repositories"), "", true) {
                                app.settings.recent_repos.retain(|r| r != path);
                                app.save_settings();
                            }
                        });
                    }
                });
            let version = match &app.git_version {
                Some(Ok(v)) => v.clone(),
                Some(Err(e)) => format!("{}: {}", gitloom_core::i18n::tr("Git not found"), e),
                None => String::new(),
            };
            if !version.is_empty() {
                let color = if app.git_version.as_ref().is_some_and(|r| r.is_err()) { p.error } else { p.text_faint };
                widgets::text(ui.painter(), pos2(card.center().x, card.bottom() - 22.0), Align2::CENTER_CENTER, &version, widgets::small(), color);
            }
            if app.git_version.as_ref().is_some_and(|r| r.is_err()) {
                // A one-time hint with a way to fix it.
                if !app.hinted_git {
                    app.hinted_git = true;
                    let action: crate::app::BoxAction = Box::new(|a: &mut GitLoomApp| a.dialogs.push(Dialog::Settings));
                    app.notify(Notice::Error, gitloom_core::i18n::tr("Git was not found. Set the path to git in Settings."), Some((gitloom_core::i18n::tr("Settings"), action)));
                }
            }
        });
}
