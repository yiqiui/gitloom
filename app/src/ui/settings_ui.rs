//! The Settings dialog: grouped, discoverable, IDEA-style.

use egui::{Align, Layout, Ui};
use gitloom_core::i18n::tr;
use gitloom_core::settings::{Lang, Theme, UpdatePolicy};

use crate::app::GitLoomApp;
use crate::ui::widgets::{self, pal};

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(10.0);
    let y = ui.cursor().min.y;
    ui.painter().line_segment(
        [egui::pos2(ui.min_rect().left(), y), egui::pos2(ui.max_rect().right(), y)],
        egui::Stroke::new(1.0, pal().separator),
    );
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(tr(title)).font(widgets::bold()).color(pal().text)));
    ui.add_space(3.0);
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([130.0, 22.0], egui::Label::new(
            egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        ui.with_layout(Layout::left_to_right(Align::Center), add);
    });
}

fn field_row(ui: &mut Ui, label: &str, value: &mut String, hint: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([130.0, 22.0], egui::Label::new(
            egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        let r = ui.add(egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(450.0)
            .margin(egui::Margin::symmetric(8, 4)));
        changed = r.changed();
    });
    changed
}

fn action_name(id: &str) -> String {
    match id {
        "commit" => tr("Commit"),
        "commit_push" => tr("Commit and Push"),
        "push" => tr("Push"),
        "pull" => tr("Pull"),
        "fetch" => tr("Fetch"),
        "update" => tr("Update Project"),
        "refresh" => tr("Refresh"),
        "rollback" => tr("Rollback"),
        "diff" => tr("Show Diff"),
        "find" => tr("Find Action..."),
        "ops" => tr("Git Operations Popup"),
        "hook_pre" => tr("Run Pre-commit Hook"),
        "hook_post" => tr("Run Post-commit Hook"),
        other => other.to_string(),
    }
}

fn rebuild_service(app: &mut GitLoomApp) {
    app.service = gitloom_core::service::GitCliService::new(app.settings.git())
        .with_credential_prompt(app.settings.credential_prompt)
        .with_proxy(app.settings.proxy.clone())
        .with_ssh_key(app.settings.ssh_key.clone());
}

pub fn dialog(app: &mut GitLoomApp, ctx: &egui::Context, open: &mut bool) {
    let mut still_open = *open;
    egui::Window::new(tr("Settings"))
        .id(egui::Id::new("settings_window"))
        .open(&mut still_open)
        .collapsible(false)
        .resizable(false)
        .default_size([660.0, 720.0])
        .min_size([520.0, 480.0])
        .max_size([720.0, 820.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(620.0);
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
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(lang_label(lang))
                        .show_ui(ui, |ui| {
                            for l in [Lang::En, Lang::Zh, Lang::ZhTw, Lang::Ja, Lang::Ko,
                                      Lang::Fr, Lang::De, Lang::Ru, Lang::Es, Lang::Pt] {
                                ui.selectable_value(&mut lang, l, lang_label(l));
                            }
                        });
                });
                if lang != app.settings.lang {
                    app.settings.lang = lang;
                    gitloom_core::i18n::set_lang(lang);
                    app.save_settings();
                }
                let mut size = app.settings.font_size;
                row(ui, &tr("Font size:"), |ui| {
                    ui.add(egui::Slider::new(&mut size, 10.0..=18.0).suffix(" pt"));
                });
                if (size - app.settings.font_size).abs() > 0.01 {
                    app.settings.font_size = size;
                    app.apply_theme(ctx);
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
                let mut blame = app.diff.prefs.inline_blame;
                row(ui, &tr("Inline blame:"), |ui| {
                    ui.checkbox(&mut blame, tr("Show author and time beside code lines"));
                });
                if blame != app.diff.prefs.inline_blame {
                    app.diff.prefs.inline_blame = blame;
                    app.save_settings();
                }

                section(ui, "Git");
                let mut git_path = app.settings.git_path.clone().unwrap_or_default();
                let mut checked = None;
                row(ui, &tr("Git executable:"), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut git_path).desired_width(450.0).hint_text("git").margin(egui::Margin::symmetric(8, 4)));
                    if ui.button(tr("Check")).clicked() { checked = Some(git_path.clone()); }
                });
                if git_path.trim().is_empty() {
                    app.settings.git_path = None;
                } else if app.settings.git_path.as_deref() != Some(git_path.trim()) {
                    app.settings.git_path = Some(git_path.trim().to_string());
                    rebuild_service(app);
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
                    row(ui, &tr("Version:"), |ui| { widgets::wrap_label(ui, &label, color); });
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
                    rebuild_service(app);
                    app.save_settings();
                }

                section(ui, "Commit");
                let mut signoff = app.settings.sign_off;
                row(ui, &tr("Sign-off:"), |ui| {
                    ui.checkbox(&mut signoff, tr("Add Sign-off trailer by default"));
                });
                if signoff != app.settings.sign_off {
                    app.settings.sign_off = signoff;
                    app.commit.signoff = signoff;
                    app.save_settings();
                }
                let mut sign = app.settings.sign_commits;
                row(ui, &tr("GPG signing:"), |ui| {
                    ui.checkbox(&mut sign, tr("Sign commits with GPG"));
                });
                if sign != app.settings.sign_commits {
                    app.settings.sign_commits = sign;
                    app.save_settings();
                }
                let mut key = app.settings.signing_key.clone().unwrap_or_default();
                if field_row(ui, &tr("Signing key:"), &mut key, &tr("GPG key id (user.signingkey)")) {
                    app.settings.signing_key = (!key.trim().is_empty()).then(|| key.trim().to_string());
                    if let Some(repo) = app.repo.clone() {
                        let svc = app.service.clone();
                        let k = key.trim().to_string();
                        let _ = svc.config_set(Some(&repo), "user.signingkey", &k, false);
                    }
                    app.save_settings();
                }
                let mut notes = app.settings.commit_checks.join("\n");
                ui.horizontal(|ui| {
                    ui.add_sized([130.0, 22.0], egui::Label::new(
                        egui::RichText::new(tr("Commit notes:")).font(widgets::font()).color(pal().text_dim)));
                    ui.vertical(|ui| {
                        ui.add(egui::TextEdit::multiline(&mut notes).desired_rows(3).desired_width(450.0).hint_text(tr("One note per line, shown in Reanalyze")));
                        if ui.button(tr("Save notes")).clicked() {
                            app.settings.commit_checks = notes.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                            app.save_settings();
                        }
                    });
                });

                section(ui, "Hooks & Actions");
                let mut pre = app.settings.pre_commit_hook.clone().unwrap_or_default();
                let mut post = app.settings.post_commit_hook.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.add_sized([130.0, 22.0], egui::Label::new(
                        egui::RichText::new(tr("Hooks:")).font(widgets::font()).color(pal().text_dim)));
                    ui.vertical(|ui| {
                        field_row(ui, &tr("Pre-commit:"), &mut pre, &tr("Command run before commit"));
                        field_row(ui, &tr("Post-commit:"), &mut post, &tr("Command run after commit"));
                        if ui.button(tr("Save hooks")).clicked() {
                            app.settings.pre_commit_hook = (!pre.trim().is_empty()).then(|| pre.trim().to_string());
                            app.settings.post_commit_hook = (!post.trim().is_empty()).then(|| post.trim().to_string());
                            app.save_settings();
                        }
                    });
                });
                let mut actions = app.settings.custom_actions.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
                ui.horizontal(|ui| {
                    ui.add_sized([130.0, 22.0], egui::Label::new(
                        egui::RichText::new(tr("Custom actions:")).font(widgets::font()).color(pal().text_dim)));
                    ui.vertical(|ui| {
                        ui.add(egui::TextEdit::multiline(&mut actions).desired_rows(3).desired_width(450.0).hint_text(tr("name=command, one per line")));
                        if ui.button(tr("Save actions")).clicked() {
                            app.settings.custom_actions = actions.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
                            app.save_settings();
                        }
                    });
                });

                section(ui, "Network");
                let mut proxy = app.settings.proxy.clone().unwrap_or_default();
                if field_row(ui, &tr("Proxy:"), &mut proxy, "http://host:port") {
                    app.settings.proxy = (!proxy.trim().is_empty()).then(|| proxy.trim().to_string());
                    rebuild_service(app);
                    app.save_settings();
                }
                let mut ssh_key = app.settings.ssh_key.clone().unwrap_or_default();
                if field_row(ui, &tr("SSH key:"), &mut ssh_key, "~/.ssh/id_ed25519") {
                    app.settings.ssh_key = (!ssh_key.trim().is_empty()).then(|| ssh_key.trim().to_string());
                    rebuild_service(app);
                    app.save_settings();
                }

                section(ui, "Keymap");
                ui.horizontal(|ui| {
                    ui.add_sized([130.0, 22.0], egui::Label::new(
                        egui::RichText::new(tr("Shortcuts:")).font(widgets::font()).color(pal().text_dim)));
                    ui.vertical(|ui| {
                        let mut ids: Vec<String> = app.settings.keymap.keys().cloned().collect();
                        ids.sort();
                        for id in ids {
                            let binding = app.settings.keymap.get(&id).cloned().unwrap_or_default();
                            ui.horizontal(|ui| {
                                ui.label(action_name(&id));
                                ui.label(egui::RichText::new(binding).monospace().color(pal().text_dim));
                                if ui.button(tr("Change")).clicked() {
                                    app.dialogs.push(crate::app::Dialog::KeyRecorder { action: id.clone(), error: None });
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            for id in ["commit", "push", "fetch", "update", "find"] {
                                if !app.settings.keymap.contains_key(id) && ui.button(format!("{} {}", tr("Add"), action_name(id))).clicked() {
                                    app.dialogs.push(crate::app::Dialog::KeyRecorder { action: id.to_string(), error: None });
                                }
                            }
                        });
                    });
                });

                section(ui, "Clone");
                let mut clone_dir = app.settings.default_clone_dir.clone().unwrap_or_default();
                row(ui, &tr("Clone into:"), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut clone_dir).desired_width(450.0).margin(egui::Margin::symmetric(8, 4)));
                    if ui.button(tr("Browse...")).clicked() {
                        if let Some(dir) = app.pick_folder() { clone_dir = dir.display().to_string(); }
                    }
                });
                if clone_dir.trim().is_empty() {
                    app.settings.default_clone_dir = None;
                } else if app.settings.default_clone_dir.as_deref() != Some(clone_dir.trim()) {
                    app.settings.default_clone_dir = Some(clone_dir.trim().to_string());
                    app.save_settings();
                }
            });

            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::primary_button(ui, &tr("OK")) { *open = false; }
            });
        });
    *open = still_open;
}

fn trf_error(e: &str) -> String {
    format!("{}: {}", tr("Git not found"), e)
}

fn lang_label(lang: Lang) -> String {
    match lang {
        Lang::En => "English", Lang::Zh => "简体中文", Lang::ZhTw => "繁體中文",
        Lang::Ja => "日本語", Lang::Ko => "한국어", Lang::Fr => "Français",
        Lang::De => "Deutsch", Lang::Ru => "Русский", Lang::Es => "Español",
        Lang::Pt => "Português",
    }.to_string()
}
