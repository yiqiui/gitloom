//! The Settings dialog: two-pane, IDEA-style, with a category rail.

use egui::{Align, Layout, Ui};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::settings::UpdatePolicy;

use crate::app::GitLoomApp;
use crate::ui::appearance::row;
use crate::ui::icons::Icon;
use crate::ui::widgets::{self, pal};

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
    crate::ui::appearance::appearance(app, ctx, ui);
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
    let mut cancel_clicked = false;
    let p = pal();
    let tabs = [
        ("appearance", tr("Appearance"), Icon::Settings),
        ("git", tr("Git"), Icon::Branch),
        ("commit", tr("Commit"), Icon::Commit),
        ("hooks", tr("Hooks & Actions"), Icon::Console),
        ("network", tr("Network"), Icon::Repo),
        ("keymap", tr("Keymap"), Icon::Edit),
        ("clone", tr("Clone"), Icon::History),
    ];
    let tab = app.settings.settings_tab.clone();
    // Explicit frame: without it egui's default window frame can drift from the
    // active palette (producing the white dialog over a dark main window bug).
    egui::Window::new(tr("Settings"))
        .id(egui::Id::new("settings_window_v2"))
        .open(&mut still_open)
        .collapsible(false)
        .resizable(false)
        .fixed_size([820.0, 620.0])
        .constrain(false)
        .fixed_pos(egui::pos2(
            ((ctx.screen_rect().width() - 820.0) / 2.0).max(8.0),
            ((ctx.screen_rect().height() - 620.0) / 2.0).max(8.0),
        ))
        .frame(
            egui::Frame::new()
                .fill(p.panel)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(10.0)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 12],
                    blur: 28,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(120),
                })
                .inner_margin(0.0),
        )
        .show(ctx, |ui| {
            let full = ui.max_rect();
            // Left navigation rail (motty / IDEA Settings style).
            let nav_w = 184.0;
            let nav = egui::Rect::from_min_size(full.min, egui::vec2(nav_w, full.height()));
            ui.painter().rect_filled(nav, 0.0, p.bg);
            ui.painter().line_segment([nav.right_top(), nav.right_bottom()], egui::Stroke::new(1.0, p.separator));
            let mut nav_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(nav.shrink2(egui::vec2(10.0, 12.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            nav_ui.add_space(8.0);
            for (id, label, icon) in tabs.iter() {
                let active = tab == *id;
                let (rect, resp) = nav_ui.allocate_exact_size(
                    egui::vec2(nav_ui.available_width(), 34.0),
                    egui::Sense::click(),
                );
                if active {
                    nav_ui.painter().rect_filled(rect, 6.0, p.accent.gamma_multiply(0.18));
                    nav_ui.painter().rect_filled(
                        egui::Rect::from_min_size(rect.left_top(), egui::vec2(3.0, rect.height())),
                        0.0, p.accent);
                } else if resp.hovered() {
                    nav_ui.painter().rect_filled(rect, 6.0, p.hover);
                }
                crate::ui::icons::draw(
                    nav_ui.painter(), *icon,
                    egui::Rect::from_center_size(
                        egui::pos2(rect.left() + 18.0, rect.center().y), egui::vec2(15.0, 15.0)),
                    if active { p.accent } else { p.text_dim },
                );
                widgets::text(
                    nav_ui.painter(),
                    egui::pos2(rect.left() + 34.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    widgets::font(),
                    if active { p.text } else { p.text_dim },
                );
                if resp.clicked() {
                    app.settings.settings_tab = (*id).to_string();
                    app.save_settings();
                }
            }
            // Right content area.
            let body = egui::Rect::from_min_size(
                egui::pos2(nav.right(), full.top()),
                egui::vec2(full.width() - nav_w, full.height() - 48.0),
            );
            let mut body_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(body)
                    .layout(Layout::top_down(Align::Min)),
            );
            body_ui.set_clip_rect(body);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(body.height() - 12.0)
                .show(&mut body_ui, |ui| {
                    ui.set_width(body.width() - 36.0);
                    ui.add_space(6.0);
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
            // Footer bar with Cancel + OK.
            let footer = egui::Rect::from_min_max(
                egui::pos2(nav.right(), full.bottom() - 48.0),
                full.right_bottom(),
            );
            ui.painter().line_segment([footer.left_top(), footer.right_top()], egui::Stroke::new(1.0, p.separator));
            let mut foot = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(footer)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            foot.add_space(14.0);
            if widgets::primary_button(&mut foot, &tr("OK")) { ok_clicked = true; }
            if widgets::button(&mut foot, &tr("Cancel")) { cancel_clicked = true; }
        });
    *open = still_open && !ok_clicked && !cancel_clicked;
}
