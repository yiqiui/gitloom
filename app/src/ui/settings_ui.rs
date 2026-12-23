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
        .id(egui::Id::new("settings_window_v8"))
        .open(&mut still_open)
        .collapsible(false)
        .resizable(false)
        .fixed_size([w, h])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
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
            // Native horizontal split with selectable nav buttons: egui owns
            // both painting AND hit-testing, so clicks always land on the label.
            let mut nav_active = None;
            let body_h = h - 84.0;
            ui.horizontal(|ui| {
                let (nav_rect, _) = ui.allocate_exact_size(egui::vec2(170.0, body_h), egui::Sense::hover());
                let mut nav = ui.new_child(UiBuilder::new().max_rect(nav_rect).layout(Layout::top_down(Align::Min)));
                nav.set_clip_rect(nav_rect);
                for (id, label, icon) in tabs.iter() {
                        let active = tab == *id;
                        let text = format!("{}  {}", icon_glyph(*icon), label);
                        let (r, resp) = nav.allocate_exact_size(
                            egui::vec2(156.0, 34.0), egui::Sense::click());
                        if active {
                            nav.painter().rect_filled(r, 6.0, p.accent.gamma_multiply(0.18));
                        } else if resp.hovered() {
                            nav.painter().rect_filled(r, 6.0, p.hover);
                        }
                        widgets::text(
                            nav.painter(),
                            egui::pos2(r.left() + 12.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            &text,
                            widgets::font(),
                            if active { p.text } else { p.text_dim },
                        );
                        if resp.clicked() { nav_active = Some((*id).to_string()); }
                    }
                ui.separator();
                // Body fills the remaining height of the settings window; the
                // ScrollArea scrolls inside it so all sections are reachable
                // and the footer stays directly below with no empty void.
                let (body_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), body_h), egui::Sense::hover());
                let mut body = ui.new_child(
                    UiBuilder::new().max_rect(body_rect).layout(Layout::top_down(Align::Min)));
                body.set_clip_rect(body_rect);
                egui::Frame::new()
                    .fill(p.bg)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(&mut body, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height(body_h - 20.0)
                            .show(ui, |ui| match tab.as_str() {
                                "git" => git_section(app, ui),
                                "commit" => commit_section(app, ui),
                                "hooks" => hooks_section(app, ui),
                                "network" => network_section(app, ui),
                                "keymap" => keymap_section(app, ui),
                                "clone" => clone_section(app, ui),
                                _ => appearance(app, ctx, ui),
                            });
                    });
            });
            if let Some(id) = nav_active {
                app.settings.settings_tab = id;
                app.save_settings();
            }
            ui.separator();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::primary_button(ui, &tr("OK")) { ok_clicked = true; }
                if widgets::button(ui, &tr("Cancel")) { cancel_clicked = true; }
            });
        });
    *open = still_open && !ok_clicked && !cancel_clicked;
}

fn icon_glyph(icon: Icon) -> &'static str {
    match icon {
        Icon::Settings => "⚙", Icon::Branch => "⑂", Icon::Commit => "◈",
        Icon::Console => ">_", Icon::Repo => "▣", Icon::Edit => "✎",
        Icon::History => "◷", _ => "•",
    }
}

#[cfg(test)]
mod click_tests {
    use super::*;
    use crate::app::GitLoomApp;
    use egui::{Event, Modifiers, PointerButton, RawInput, Pos2};
    use gitloom_core::settings::Settings;

    fn make_app(ctx: &egui::Context) -> GitLoomApp {
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        GitLoomApp::new(&cc, Settings::default(), Vec::new())
    }

    /// Real hit-test: render the settings dialog, scan a grid of points to find
    /// the "Git" nav row's actual clickable rect, then click it and assert the
    /// active category changes. This catches paint/hit rect drift directly.
    fn click_at(ctx: &egui::Context, app: &mut GitLoomApp, t: &mut f64, click: Pos2, open: &mut bool) {
        for frame in 0..2 {
            let mut input = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                time: Some({ *t += 0.016; *t }),
                predicted_dt: 0.016,
                ..Default::default()
            };
            if frame == 1 {
                input.events.push(Event::PointerMoved(click));
                input.events.push(Event::PointerButton {
                    pos: click, button: PointerButton::Primary,
                    pressed: true, modifiers: Modifiers::NONE,
                });
                input.events.push(Event::PointerButton {
                    pos: click, button: PointerButton::Primary,
                    pressed: false, modifiers: Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| {
                dialog(app, ctx, open);
            });
        }
    }

    #[test]
    fn settings_ok_and_cancel_close() {
        let ctx = egui::Context::default();
        let mut app = make_app(&ctx);
        let mut t = 0.0;
        // Window is centered at (170,170) size 860x460 → footer y≈590, OK at x≈980.
        // Sweep footer to find the OK button and assert dialog closes.
        let mut closed = false;
        'outer: for y in (450..760).step_by(6) {
            for x in (700..1180).step_by(8) {
                let mut open = true;
                let _ = ctx.run(RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                    time: Some({ t += 0.016; t }), predicted_dt: 0.016, ..Default::default()
                }, |ctx| dialog(&mut app, ctx, &mut open));
                click_at(&ctx, &mut app, &mut t, Pos2::new(x as f32, y as f32), &mut open);
                let _ = ctx.run(RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                    time: Some({ t += 0.016; t }), predicted_dt: 0.016, ..Default::default()
                }, |ctx| dialog(&mut app, ctx, &mut open));
                if !open { closed = true; break 'outer; }
            }
        }
        assert!(closed, "OK button did not close the settings dialog");
    }

    #[test]
    fn settings_nav_click_changes_tab() {
        let ctx = egui::Context::default();
        let mut app = make_app(&ctx);
        app.settings.settings_tab = "appearance".into();
        let size = egui::vec2(1200.0, 800.0);
        let mut found = None;
        let mut t = 0.0;

        // Sweep candidate points across the nav column to find one that switches tab.
        'outer: for y in (170..420).step_by(8) {
            for x in (180..360).step_by(10) {
                app.settings.settings_tab = "appearance".into();
                let click = Pos2::new(x as f32, y as f32);
                for frame in 0..2 {
                    let mut input = RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
                        time: Some({ t += 0.016; t }),
                        predicted_dt: 0.016,
                        ..Default::default()
                    };
                    if frame == 1 {
                        input.events.push(Event::PointerMoved(click));
                        input.events.push(Event::PointerButton {
                            pos: click, button: PointerButton::Primary,
                            pressed: true, modifiers: Modifiers::NONE,
                        });
                        input.events.push(Event::PointerButton {
                            pos: click, button: PointerButton::Primary,
                            pressed: false, modifiers: Modifiers::NONE,
                        });
                    }
                    ctx.run(input, |ctx| {
                        let mut open = true;
                        dialog(&mut app, ctx, &mut open);
                    });
                }
                if app.settings.settings_tab == "git" {
                    found = Some((x, y));
                    break 'outer;
                }
            }
        }
        assert!(found.is_some(), "no clickable point in the nav switched to Git tab");
        eprintln!("Git nav clickable at {:?}", found.unwrap());
    }
}

#[cfg(test)]
mod preset_click_tests {
    use super::*;
    use crate::app::GitLoomApp;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
    use gitloom_core::settings::Settings;

    #[test]
    fn theme_preset_card_click_applies_preset() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = GitLoomApp::new(&cc, Settings::default(), Vec::new());
        app.settings.settings_tab = "appearance".into();
        let mut t = 0.0;
        let mut hit = None;
        // Sweep the theme preset area to find a card that switches from idea-dark.
        'outer: for y in (120..520).step_by(8) {
            for x in (280..1200).step_by(12) {
                app.settings.custom_theme.preset = "idea-dark".into();
                app.settings.settings_tab = "appearance".into();
                let click = Pos2::new(x as f32, y as f32);
                for frame in 0..2 {
                    let mut input = RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1320.0, 860.0))),
                        time: Some({ t += 0.016; t }), predicted_dt: 0.016, ..Default::default()
                    };
                    if frame == 1 {
                        input.events.push(Event::PointerMoved(click));
                        input.events.push(Event::PointerButton { pos: click, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                        input.events.push(Event::PointerButton { pos: click, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                    }
                    let mut open = true;
                    let _ = ctx.run(input, |ctx| dialog(&mut app, ctx, &mut open));
                }
                if app.settings.custom_theme.preset != "idea-dark" {
                    hit = Some((x, y, app.settings.custom_theme.preset.clone()));
                    break 'outer;
                }
            }
        }
        assert!(hit.is_some(), "no theme preset card was clickable");
        eprintln!("theme card clicked at {:?}", hit.unwrap());
    }
}
