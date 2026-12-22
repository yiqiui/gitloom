//! The Settings dialog: two-pane, IDEA-style, with a category rail.

use egui::{Align, Layout, Ui};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::settings::{Lang, Theme, UpdatePolicy};

use crate::app::GitLoomApp;
use crate::ui::widgets::{self, pal};

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([120.0, 22.0], egui::Label::new(
            egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        ui.with_layout(Layout::left_to_right(Align::Center), add);
    });
}

fn field_row(ui: &mut Ui, label: &str, value: &mut String, hint: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([120.0, 22.0], egui::Label::new(
            egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        let r = ui.add(egui::TextEdit::singleline(value)
            .hint_text(hint).desired_width(ui.available_width()).margin(egui::Margin::symmetric(8, 4)));
        changed = r.changed();
    });
    changed
}

fn rebuild_service(app: &mut GitLoomApp) {
    app.service = gitloom_core::service::GitCliService::new(app.settings.git())
        .with_credential_prompt(app.settings.credential_prompt)
        .with_proxy(app.settings.proxy.clone())
        .with_ssh_key(app.settings.ssh_key.clone());
}

fn lang_label(lang: Lang) -> String {
    match lang {
        Lang::En => "English", Lang::Zh => "简体中文", Lang::ZhTw => "繁體中文",
        Lang::Ja => "日本語", Lang::Ko => "한국어", Lang::Fr => "Français",
        Lang::De => "Deutsch", Lang::Ru => "Русский", Lang::Es => "Español",
        Lang::Pt => "Português",
    }.to_string()
}

fn action_name(id: &str) -> String {
    match id {
        "commit" => tr("Commit"), "commit_push" => tr("Commit and Push"),
        "push" => tr("Push"), "pull" => tr("Pull"), "fetch" => tr("Fetch"),
        "update" => tr("Update Project"), "refresh" => tr("Refresh"),
        "rollback" => tr("Rollback"), "diff" => tr("Show Diff"),
        "find" => tr("Find Action..."), "ops" => tr("Git Operations Popup"),
        "hook_pre" => tr("Run Pre-commit Hook"), "hook_post" => tr("Run Post-commit Hook"),
        other => other.to_string(),
    }
}

fn appearance(app: &mut GitLoomApp, ctx: &egui::Context, ui: &mut Ui) {
    ui.add(egui::Label::new(egui::RichText::new(tr("Appearance")).font(widgets::bold()).color(pal().text)));
    ui.separator();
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
    ui.horizontal(|ui| {
        ui.add_sized([120.0, 22.0], egui::Label::new(
            egui::RichText::new(tr("Language:")).font(widgets::font()).color(pal().text_dim)));
        let mut chosen: Option<Lang> = None;
        ui.menu_button(lang_label(lang), |ui| {
            ui.set_min_width(160.0);
            for l in [Lang::En, Lang::Zh, Lang::ZhTw, Lang::Ja, Lang::Ko,
                      Lang::Fr, Lang::De, Lang::Ru, Lang::Es, Lang::Pt] {
                if ui.selectable_label(lang == l, lang_label(l)).clicked() { chosen = Some(l); }
            }
        });
        if let Some(l) = chosen { lang = l; }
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
}

fn git_section(app: &mut GitLoomApp, ui: &mut Ui) {
    ui.add(egui::Label::new(egui::RichText::new(tr("Git")).font(widgets::bold()).color(pal().text)));
    ui.separator();
    let mut git_path = app.settings.git_path.clone().unwrap_or_default();
    row(ui, &tr("Git executable:"), |ui| {
        ui.add(egui::TextEdit::singleline(&mut git_path).desired_width(ui.available_width() - 80.0).hint_text("git").margin(egui::Margin::symmetric(8, 4)));
        if ui.button(tr("Check")).clicked() {
            app.check_git_version();
        }
    });
    if git_path.trim().is_empty() {
        app.settings.git_path = None;
    } else if app.settings.git_path.as_deref() != Some(git_path.trim()) {
        app.settings.git_path = Some(git_path.trim().to_string());
        rebuild_service(app);
        app.check_git_version();
        app.save_settings();
    }
    if let Some(result) = &app.git_version {
        let (label, color) = match result {
            Ok(v) => (v.clone(), pal().success),
            Err(e) => (format!("{}: {}", tr("Git not found"), e), pal().error),
        };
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
}

fn commit_section(app: &mut GitLoomApp, ui: &mut Ui) {
    ui.add(egui::Label::new(egui::RichText::new(tr("Commit")).font(widgets::bold()).color(pal().text)));
    ui.separator();
    let mut signoff = app.settings.sign_off;
    row(ui, &tr("Sign-off:"), |ui| { ui.checkbox(&mut signoff, tr("Add Sign-off trailer by default")); });
    if signoff != app.settings.sign_off {
        app.settings.sign_off = signoff;
        app.commit.signoff = signoff;
        app.save_settings();
    }
    let mut sign = app.settings.sign_commits;
    row(ui, &tr("GPG signing:"), |ui| { ui.checkbox(&mut sign, tr("Sign commits with GPG")); });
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
        ui.add_sized([120.0, 22.0], egui::Label::new(
            egui::RichText::new(tr("Commit notes:")).font(widgets::font()).color(pal().text_dim)));
        ui.vertical(|ui| {
            ui.add(egui::TextEdit::multiline(&mut notes).desired_rows(4).desired_width(ui.available_width()).hint_text(tr("One note per line, shown in Reanalyze")));
            if ui.button(tr("Save notes")).clicked() {
                app.settings.commit_checks = notes.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                app.save_settings();
            }
        });
    });
}

fn hooks_section(app: &mut GitLoomApp, ui: &mut Ui) {
    ui.add(egui::Label::new(egui::RichText::new(tr("Hooks & Actions")).font(widgets::bold()).color(pal().text)));
    ui.separator();
    let mut pre = app.settings.pre_commit_hook.clone().unwrap_or_default();
    let mut post = app.settings.post_commit_hook.clone().unwrap_or_default();
    field_row(ui, &tr("Pre-commit:"), &mut pre, &tr("Command run before commit"));
    field_row(ui, &tr("Post-commit:"), &mut post, &tr("Command run after commit"));
    if ui.button(tr("Save hooks")).clicked() {
        app.settings.pre_commit_hook = (!pre.trim().is_empty()).then(|| pre.trim().to_string());
        app.settings.post_commit_hook = (!post.trim().is_empty()).then(|| post.trim().to_string());
        app.save_settings();
    }
    let mut actions = app.settings.custom_actions.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
    ui.add(egui::Label::new(egui::RichText::new(tr("Custom actions:")).font(widgets::font()).color(pal().text_dim)));
    ui.add(egui::TextEdit::multiline(&mut actions).desired_rows(5).desired_width(ui.available_width()).hint_text(tr("name=command, one per line")));
    if ui.button(tr("Save actions")).clicked() {
        app.settings.custom_actions = actions.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
        app.save_settings();
    }
}

fn network_section(app: &mut GitLoomApp, ui: &mut Ui) {
    ui.add(egui::Label::new(egui::RichText::new(tr("Network")).font(widgets::bold()).color(pal().text)));
    ui.separator();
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
}

fn keymap_section(app: &mut GitLoomApp, ui: &mut Ui) {
    ui.add(egui::Label::new(egui::RichText::new(tr("Keymap")).font(widgets::bold()).color(pal().text)));
    ui.separator();
    let mut ids: Vec<String> = app.settings.keymap.keys().cloned().collect();
    ids.sort();
    for id in ids {
        let binding = app.settings.keymap.get(&id).cloned().unwrap_or_default();
        let conflict = gitloom_core::settings::conflicting_action(&app.settings.keymap, &id, &binding);
        ui.horizontal(|ui| {
            ui.set_min_width(360.0);
            // ✅ when this shortcut is unique, ❌ (with the conflicting action) when not.
            let (mark, color) = match &conflict {
                Some(other) => (
                    format!("❌ {}", trf("conflicts with {a}", &[("a", &action_name(other))])),
                    pal().error,
                ),
                None => ("✅".to_string(), pal().success),
            };
            ui.label(egui::RichText::new(mark).color(color));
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
}

fn clone_section(app: &mut GitLoomApp, ui: &mut Ui) {
    ui.add(egui::Label::new(egui::RichText::new(tr("Clone")).font(widgets::bold()).color(pal().text)));
    ui.separator();
    let mut clone_dir = app.settings.default_clone_dir.clone().unwrap_or_default();
    row(ui, &tr("Clone into:"), |ui| {
        ui.add(egui::TextEdit::singleline(&mut clone_dir).desired_width(ui.available_width() - 80.0).margin(egui::Margin::symmetric(8, 4)));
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
}

pub fn dialog(app: &mut GitLoomApp, ctx: &egui::Context, open: &mut bool) {
    let mut still_open = *open;
    let mut ok_clicked = false;
    egui::Window::new(tr("Settings"))
        .id(egui::Id::new("settings_window"))
        .open(&mut still_open)
        .collapsible(false)
        // Fixed size: a resizable window whose ScrollArea height derives from
        // available_height() feeds back into itself and grows every frame.
        .fixed_size([720.0, 560.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let tabs = [
                ("appearance", tr("Appearance")), ("git", tr("Git")), ("commit", tr("Commit")),
                ("hooks", tr("Hooks & Actions")), ("network", tr("Network")),
                ("keymap", tr("Keymap")), ("clone", tr("Clone")),
            ];
            let mut tab = app.settings.settings_tab.clone();
            ui.horizontal_wrapped(|ui| {
                for (id, label) in tabs.iter() {
                    if ui.selectable_value(&mut tab, id.to_string(), label).clicked() {
                        app.settings.settings_tab = id.to_string();
                        app.save_settings();
                    }
                }
            });
            ui.separator();
            // Scroll only the body. Height is a fixed fraction of the window, not derived
            // from available_height(), so it cannot drive window growth.
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(430.0)
                .show(ui, |ui| {
                    ui.set_max_width(640.0);
                    match tab.as_str() {
                        "git" => git_section(app, ui),
                        "commit" => commit_section(app, ui),
                        "hooks" => hooks_section(app, ui),
                        "network" => network_section(app, ui),
                        "keymap" => keymap_section(app, ui),
                        "clone" => clone_section(app, ui),
                        _ => appearance(app, ctx, ui),
                    }
                });
            ui.separator();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::primary_button(ui, &tr("OK")) {
                    ok_clicked = true;
                }
            });
        });
    // OK must close for good; otherwise the dialog loop re-pushes Settings next frame.
    *open = still_open && !ok_clicked;
}
