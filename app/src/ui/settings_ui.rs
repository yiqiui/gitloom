//! The Settings dialog.

use egui::{Align, Layout, Sense, Ui};
use gitloom_core::i18n::tr;
use gitloom_core::settings::{Lang, Theme, UpdatePolicy};

use crate::app::GitLoomApp;
use crate::ui::widgets::{self, pal};

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(8.0);
    ui.add(egui::Label::new(egui::RichText::new(tr(title)).font(widgets::bold()).color(pal().text)));
    ui.add_space(2.0);
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([150.0, 24.0], egui::Label::new(egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        ui.with_layout(Layout::left_to_right(Align::Center), add);
    });
}

pub fn dialog(app: &mut GitLoomApp, ctx: &egui::Context, open: &mut bool) {
    let mut still_open = *open;
    egui::Window::new(tr("Settings"))
        .id(egui::Id::new("settings_window"))
        .open(&mut still_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_width(520.0);
            ui.add_space(4.0);
            section(ui, "Appearance");
            let mut theme = app.settings.theme;
            row(ui, &tr("Theme:"), |ui| {
                ui.radio_value(&mut theme, Theme::System, tr("System"));
                ui.radio_value(&mut theme, Theme::Dark, tr("Dark"));
                ui.radio_value(&mut theme, Theme::Light, tr("Light"));
            });
            if theme != app.settings.theme {
                app.settings.theme = theme;
                app.apply_theme(ctx);
                app.save_settings();
            }
            let mut lang = app.settings.lang;
            row(ui, &tr("Language:"), |ui| {
                ui.radio_value(&mut lang, Lang::En, "English");
                ui.radio_value(&mut lang, Lang::Zh, "\u{7b80}\u{4f53}\u{4e2d}\u{6587}");
            });
            if lang != app.settings.lang {
                app.settings.lang = lang;
                gitloom_core::i18n::set_lang(lang);
                app.save_settings();
            }
            let mut side = app.diff.prefs.side_by_side;
            row(ui, &tr("Diff viewer:"), |ui| {
                ui.radio_value(&mut side, true, tr("Side-by-side"));
                ui.radio_value(&mut side, false, tr("Unified"));
            });
            if side != app.diff.prefs.side_by_side {
                app.diff.prefs.side_by_side = side;
                app.save_settings();
            }
            section(ui, "Git");
            let mut git_path = app.settings.git_path.clone().unwrap_or_default();
            let mut checked = None;
            row(ui, &tr("Git executable:"), |ui| {
                let resp = ui.add(egui::TextEdit::singleline(&mut git_path).desired_width(ui.available_width() - 86.0).hint_text("git").margin(egui::Margin::symmetric(8, 4)));
                if ui.add_sized([80.0, 26.0], egui::Button::new(tr("Check"))).clicked() {
                    checked = Some(git_path.clone());
                }
                let _ = resp;
            });
            if git_path.trim().is_empty() {
                app.settings.git_path = None;
            } else if app.settings.git_path.as_deref() != Some(git_path.trim()) {
                app.settings.git_path = Some(git_path.trim().to_string());
                app.service = gitloom_core::service::GitCliService::new(app.settings.git());
                checked = Some(git_path.clone());
                app.save_settings();
            }
            if let Some(path) = checked {
                let git = if path.trim().is_empty() { "git".to_string() } else { path.trim().to_string() };
                let result = gitloom_core::service::GitCliService::new(git).version().map_err(|e| e.to_string());
                let (label, color) = match &result {
                    Ok(v) => (v.clone(), pal().success),
                    Err(e) => (trf_error(e), pal().error),
                };
                app.git_version = Some(result);
                ui.horizontal(|ui| {
                    ui.add_space(150.0);
                    widgets::wrap_label(ui, &label, color);
                });
            }
            let mut policy = app.settings.update_policy;
            row(ui, &tr("Update project:"), |ui| {
                ui.radio_value(&mut policy, UpdatePolicy::Merge, tr("Merge"));
                ui.radio_value(&mut policy, UpdatePolicy::Rebase, tr("Rebase"));
            });
            if policy != app.settings.update_policy {
                app.settings.update_policy = policy;
                app.save_settings();
            }
            let mut prompt = app.settings.credential_prompt;
            row(ui, &tr("Credentials:"), |ui| {
                ui.checkbox(&mut prompt, tr("Allow Git credential prompt"));
            });
            if prompt != app.settings.credential_prompt {
                app.settings.credential_prompt = prompt;
                app.service = gitloom_core::service::GitCliService::new(app.settings.git()).with_credential_prompt(prompt);
                app.save_settings();
            }
            let mut signoff = app.commit.signoff;
            row(ui, &tr("Commits:"), |ui| {
                ui.checkbox(&mut signoff, tr("Sign off by default"));
            });
            if signoff != app.commit.signoff {
                app.commit.signoff = signoff;
                app.save_settings();
            }
            let mut sign = app.settings.sign_commits;
            row(ui, &tr("Commits:"), |ui| {
                ui.checkbox(&mut sign, tr("Sign commit"));
            });
            if sign != app.settings.sign_commits {
                app.settings.sign_commits = sign;
                app.save_settings();
            }
            let mut key = app.settings.signing_key.clone().unwrap_or_default();
            row(ui, &tr("Signing key:"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut key).hint_text(tr("GPG key id (user.signingkey)")).desired_width(ui.available_width() - 86.0).margin(egui::Margin::symmetric(8, 4)));
                if ui.add_sized([80.0, 26.0], egui::Button::new(tr("Apply"))).clicked() {
                    let k = key.trim().to_string();
                    app.settings.signing_key = (!k.is_empty()).then_some(k.clone());
                    if let Some(repo) = app.repo.clone() {
                        let svc = app.service.clone();
                        let _ = svc.config_set(Some(&repo), "user.signingkey", &k, false);
                    }
                    app.save_settings();
                }
            });
            let mut checks = app.settings.commit_checks.join("
");
            row(ui, &tr("Commit checks:"), |ui| {
                ui.add(egui::TextEdit::multiline(&mut checks).desired_rows(3).desired_width(ui.available_width() - 160.0).hint_text(tr("One check per line")));
            });
            if ui.button(tr("Save Checks")).clicked() {
                app.settings.commit_checks = checks.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                app.save_settings();
            }
            let mut keymap = app.settings.keymap.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("
");
            row(ui, &tr("Keymap:"), |ui| {
                ui.add(egui::TextEdit::multiline(&mut keymap).desired_rows(3).desired_width(ui.available_width() - 160.0).hint_text(tr("action=Ctrl+Key, one per line")));
            });
            if ui.button(tr("Save Keymap")).clicked() {
                app.settings.keymap = keymap.lines().filter_map(|l| l.split_once('=')).map(|(a, k)| (a.trim().to_string(), k.trim().to_string())).collect();
                app.save_settings();
            }
            let mut clone_dir = app.settings.default_clone_dir.clone().unwrap_or_default();
            row(ui, &tr("Clone into:"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut clone_dir).desired_width(ui.available_width() - 86.0).margin(egui::Margin::symmetric(8, 4)));
                if ui.add_sized([80.0, 26.0], egui::Button::new(tr("Browse..."))).clicked() {
                    if let Some(dir) = app.pick_folder() {
                        clone_dir = dir.display().to_string();
                        app.settings.default_clone_dir = Some(clone_dir.clone());
                        app.save_settings();
                    }
                }
            });
            if !clone_dir.trim().is_empty() && app.settings.default_clone_dir.as_deref() != Some(clone_dir.trim()) {
                app.settings.default_clone_dir = Some(clone_dir.trim().to_string());
                app.save_settings();
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let _ = (Sense::hover(),);
                if widgets::primary_button(ui, &tr("OK")) {
                    *open = false;
                }
            });
        });
    *open = still_open;
}

fn trf_error(e: &str) -> String {
    format!("{}: {}", tr("Git not found"), e)
}
