//! The Settings dialog: two-pane, IDEA-style, with a category rail.

use egui::{Align, Align2, Layout, Ui, UiBuilder};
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
            // Commit the typed path before checking so the version reflects the new git.
            app.settings.git_path = if git_path.trim().is_empty() { None } else { Some(git_path.trim().to_string()) };
            rebuild_service(app);
            app.check_git_version();
            app.save_settings();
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
    ui.horizontal_wrapped(|ui| {
        for name in app.settings.custom_actions.keys().cloned().collect::<Vec<_>>() {
            if ui.button(format!("{} {}", tr("Run"), name)).clicked() {
                app.run_custom_action(&name);
            }
        }
    });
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
    let mut x_clicked = false;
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
    let (w, h) = (860.0_f32, 560.0_f32);
    egui::Window::new(tr("Settings"))
        .id(egui::Id::new("settings_window_v13"))
        .collapsible(false)
        .title_bar(false)
        .resizable(false)
        .fixed_size([w, h])
        .constrain(false)
        .fixed_pos(egui::pos2(
            ((ctx.screen_rect().width() - w) / 2.0 - 10.0).max(8.0),
            ((ctx.screen_rect().height() - h) / 2.0 - 10.0).max(8.0),
        ))
        .frame(
            egui::Frame::new()
                .fill(p.panel)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(10.0)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 12], blur: 28, spread: 0,
                    color: egui::Color32::from_black_alpha(120),
                })
                .inner_margin(egui::Margin::symmetric(10, 10)),
        )
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let header_h = 40.0_f32;
            let header_rect = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), full.top() + header_h));
            ui.painter().rect_filled(header_rect, 0.0, p.panel);
            ui.painter().line_segment([header_rect.left_bottom(), header_rect.right_bottom()], egui::Stroke::new(1.0_f32, p.separator));
            widgets::text(ui.painter(), egui::pos2(header_rect.left() + 18.0, header_rect.center().y),
                egui::Align2::LEFT_CENTER, &tr("Settings"), widgets::bold(), p.text);
            let x_rect = egui::Rect::from_center_size(
                egui::pos2(header_rect.right() - 20.0, header_rect.center().y), egui::vec2(24.0, 24.0));
            let x_resp = ui.interact(x_rect, egui::Id::new("settings_close_x"), egui::Sense::click());
            if x_resp.hovered() { ui.painter().rect_filled(x_rect, 5.0, p.hover); }
            crate::ui::icons::draw(ui.painter(), Icon::Close, x_rect.shrink2(egui::vec2(6.0, 6.0)),
                if x_resp.hovered() { p.text } else { p.text_dim });
            if x_resp.clicked() { x_clicked = true; }
            let nav_w = 176.0_f32;
            let footer_h = 48.0_f32;
            let nav_rect = egui::Rect::from_min_max(egui::pos2(full.left(), header_rect.bottom()), egui::pos2(full.left() + nav_w, full.bottom() - footer_h));
            let body_rect = egui::Rect::from_min_max(
                egui::pos2(full.left() + nav_w, header_rect.bottom()),
                egui::pos2(full.right(), full.bottom() - footer_h),
            );
            let footer_rect = egui::Rect::from_min_max(
                egui::pos2(full.left(), full.bottom() - footer_h), full.right_bottom());

            // Left nav rail background + divider.
            ui.painter().rect_filled(nav_rect, 0.0, p.bg);
            ui.painter().line_segment([nav_rect.right_top(), nav_rect.right_bottom()],
                egui::Stroke::new(1.0_f32, p.separator));
            ui.painter().line_segment([footer_rect.left_top(), footer_rect.right_top()],
                egui::Stroke::new(1.0_f32, p.separator));

            // Nav items: vector painter icons + text, click rect == paint rect.
            let mut nav_active = None;
            let row_h = 36.0_f32;
            for (i, (id, label, icon)) in tabs.iter().enumerate() {
                let r = egui::Rect::from_min_size(
                    egui::pos2(nav_rect.left() + 10.0, nav_rect.top() + 12.0 + i as f32 * row_h),
                    egui::vec2(nav_rect.width() - 20.0, row_h - 4.0),
                );
                let resp = ui.interact(r, egui::Id::new(("settings_nav", id)), egui::Sense::click());
                let active = tab == *id;
                if active {
                    ui.painter().rect_filled(r, 6.0, p.accent.gamma_multiply(0.18));
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(r.left_top(), egui::vec2(3.0, r.height())),
                        0.0, p.accent);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 6.0, p.hover);
                }
                let icon_color = if active { p.accent } else { p.text_dim };
                crate::ui::icons::draw(
                    ui.painter(), *icon,
                    egui::Rect::from_center_size(
                        egui::pos2(r.left() + 16.0, r.center().y), egui::vec2(16.0, 16.0)),
                    icon_color,
                );
                widgets::text(
                    ui.painter(),
                    egui::pos2(r.left() + 34.0, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    widgets::font(),
                    if active { p.text } else { p.text_dim },
                );
                if resp.clicked() { nav_active = Some((*id).to_string()); }
            }

            // Content card: fills the entire body height, scrolls internally.
            let inner = body_rect.shrink2(egui::vec2(12.0, 10.0));
            ui.painter().rect_filled(inner, 8.0, p.bg);
            let mut body = ui.new_child(
                UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
            body.set_clip_rect(inner);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(inner.height() - 8.0)
                .show(&mut body, |ui| match tab.as_str() {
                    "git" => git_section(app, ui),
                    "commit" => commit_section(app, ui),
                    "hooks" => hooks_section(app, ui),
                    "network" => network_section(app, ui),
                    "keymap" => keymap_section(app, ui),
                    "clone" => clone_section(app, ui),
                    _ => appearance(app, ctx, ui),
                });
            if let Some(id) = nav_active {
                app.settings.settings_tab = id;
                app.save_settings();
            }

            // Footer: Cancel + OK aligned right, flush with the bottom.
            let mut foot = ui.new_child(
                UiBuilder::new().max_rect(footer_rect).layout(Layout::right_to_left(Align::Center)));
            foot.add_space(14.0);
            if widgets::primary_button(&mut foot, &tr("OK")) { ok_clicked = true; }
            if widgets::button(&mut foot, &tr("Cancel")) { cancel_clicked = true; }
        });
    *open = still_open && !ok_clicked && !cancel_clicked && !x_clicked;
}



#[cfg(test)]
mod click_tests {
    use super::*;
    use crate::app::GitLoomApp;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
    use gitloom_core::settings::Settings;

    fn make_app(ctx: &egui::Context) -> GitLoomApp {
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        GitLoomApp::new(&cc, Settings::default(), Vec::new())
    }

    fn frame(ctx: &egui::Context, app: &mut GitLoomApp, t: &mut f64, open: &mut bool, click: Option<Pos2>) {
        let mut input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1320.0, 860.0))),
            time: Some({ *t += 0.016; *t }),
            predicted_dt: 0.016,
            ..Default::default()
        };
        if let Some(pos) = click {
            input.events.push(Event::PointerMoved(pos));
            input.events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            input.events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        }
        let _ = ctx.run(input, |ctx| dialog(app, ctx, open));
    }

    /// Window is 860x560, centered at ((1320-860)/2-10, (860-560)/2-10) = (220,140),
    /// frame inner margin 10 => full = (230,150)-(1090,710); custom header 40px.
    fn full_rect() -> egui::Rect {
        egui::Rect::from_min_size(Pos2::new(230.0, 150.0), egui::vec2(860.0, 560.0))
    }

    #[test]
    fn settings_nav_click_changes_tab() {
        let ctx = egui::Context::default();
        let mut app = make_app(&ctx);
        app.settings.settings_tab = "appearance".into();
        let mut t = 0.0;
        let mut open = true;
        let mut input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1320.0, 860.0))),
            time: Some({ t += 0.016; t }), predicted_dt: 0.016, ..Default::default()
        };
        let out = ctx.run(input, |ctx| dialog(&mut app, ctx, &mut open));
        let full = out.shapes.iter().find_map(|sh| match &sh.shape {
            egui::Shape::Rect(r) if (r.rect.width() - 860.0).abs() < 2.0 => Some(r.rect),
            _ => None,
        }).unwrap_or_else(|| full_rect());
        frame(&ctx, &mut app, &mut t, &mut open, None);
        // "Git" is the second nav row: top + 40 header + 12 + 36 + 16 center.
        let git_center = Pos2::new(full.left() + 80.0, full.top() + 40.0 + 12.0 + 36.0 + 16.0);
        frame(&ctx, &mut app, &mut t, &mut open, Some(git_center));
        assert_eq!(app.settings.settings_tab, "git", "nav click did not switch tab");
    }

    #[test]
    fn settings_ok_and_cancel_close() {
        let ctx = egui::Context::default();
        let mut app = make_app(&ctx);
        let mut t = 0.0;
        let mut open = true;
        frame(&ctx, &mut app, &mut t, &mut open, None);
        frame(&ctx, &mut app, &mut t, &mut open, None);
        let full = full_rect();
        // OK button is at bottom-right of footer.
        let ok_center = Pos2::new(full.right() - 40.0, full.bottom() - 24.0);
        frame(&ctx, &mut app, &mut t, &mut open, Some(ok_center));
        assert!(!open, "OK button did not close the settings dialog");
    }

    #[test]
    fn theme_preset_card_click_applies_preset() {
        let ctx = egui::Context::default();
        let mut app = make_app(&ctx);
        app.settings.settings_tab = "appearance".into();
        let mut t = 0.0;
        let mut open = true;
        frame(&ctx, &mut app, &mut t, &mut open, None);
        frame(&ctx, &mut app, &mut t, &mut open, None);
        let full = full_rect();
        // First preset card ("IDEA Dark") center in the 3x3 grid.
        let card = Pos2::new(full.left() + 176.0 + 14.0 + 100.0, full.top() + 40.0 + 10.0 + 28.0 + 28.0);
        frame(&ctx, &mut app, &mut t, &mut open, Some(card));
        assert_eq!(app.settings.custom_theme.preset, "idea-dark");
        // Second preset card ("Midnight Ocean") center.
        let card2 = Pos2::new(card.x + 260.0, card.y);
        frame(&ctx, &mut app, &mut t, &mut open, Some(card2));
        assert_eq!(app.settings.custom_theme.preset, "midnight", "theme preset card click failed");
    }
}
