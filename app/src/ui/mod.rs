//! The application frame: main menu, tool window stripe, status bar and the active tool window.

pub mod appearance;
pub mod backdrop;
pub mod blame;
pub mod branches;
pub mod commit;
pub mod conflict;
pub mod console;
pub mod dialogs;
pub mod diff_view;
pub mod fonts;
pub mod history;
pub mod icons;
pub mod log;
pub mod merge;
pub mod notify;
pub mod remotes;
pub mod settings_ui;
pub mod stash;
pub mod syntax;
pub mod tags;
pub mod theme;
pub mod welcome;
pub mod widgets;
pub mod worktree;

use egui::{pos2, vec2, Layout, Rect, Sense, Stroke, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};

use crate::app::{Dialog, GitLoomApp, ToolTab};
use icons::Icon;
use widgets::pal;

pub fn draw(app: &mut GitLoomApp, ctx: &egui::Context) {
    backdrop::paint(
        ctx,
        app.settings.custom_theme.background_image.as_deref(),
        app.settings.custom_theme.background_opacity,
    );
    menu_bar(app, ctx);
    if app.repo.is_none() {
        welcome::show(app, ctx);
    } else {
        status_bar(app, ctx);
        if app.settings.tool_float {
            tool_bar(app, ctx);
            floating_tool_window(app, ctx);
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal().bg))
                .show(ctx, |_ui| {});
        } else if app.tool_dock_left() {
            tool_bar(app, ctx);
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal().bg))
                .show(ctx, |ui| tool_window(app, ui));
        } else {
            tool_bar(app, ctx);
            egui::TopBottomPanel::bottom("tool_window_bottom")
                .resizable(true)
                .default_height(460.0)
                .min_height(360.0)
                .max_height(800.0)
                .frame(egui::Frame::new().fill(pal().bg))
                .show(ctx, |ui| tool_window(app, ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal().bg))
                .show(ctx, |_ui| {});
        }
    }
    branches::popup(app, ctx);
    ops_popup(app, ctx);
    stash::window(app, ctx);
    tags::window(app, ctx);
    remotes::window(app, ctx);
    history::window(app, ctx);
    blame::window(app, ctx);
    diff_view::window(app, ctx);
    merge::window(app, ctx);
    dialogs::show(app, ctx);
    notify::show(app, ctx);
}

// ---- main menu -----------------------------------------------------------

fn menu_with_icon(ui: &mut Ui, icon: Icon, label: &str, contents: impl FnOnce(&mut Ui)) {
    let p = pal();
    let w = 16.0 + widgets::text_w(ui.painter(), label, widgets::font()) + 14.0;
    let resp = ui.add_sized([w, 24.0], egui::Button::new("")).on_hover_cursor(egui::CursorIcon::Default);
    let popup = ui.id().with(("menu", label));
    if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(popup)); }
    egui::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClick, contents);
    // Draw icon + label inside the menu button's rect using painter text.
    icons::draw(
        ui.painter(), icon,
        egui::Rect::from_center_size(
            egui::pos2(resp.rect.left() + 10.0, resp.rect.center().y),
            egui::vec2(13.0, 13.0)),
        if resp.hovered() { p.text } else { p.text_dim },
    );
    widgets::text(
        ui.painter(),
        egui::pos2(resp.rect.left() + 21.0, resp.rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        widgets::font(),
        if resp.hovered() { p.text } else { p.text_dim },
    );
}

fn menu_bar(app: &mut GitLoomApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("menu_bar")
        .exact_height(30.0)
        .frame(egui::Frame::new().fill(pal().panel))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(8.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                icons::draw(ui.painter(), Icon::Logo, rect, pal().accent);
                if resp.on_hover_text(tr("About GitLoom")).clicked() {
                    app.dialogs.push(Dialog::About);
                }
                ui.add_space(4.0);
                if app.repo.is_some() {
                    repo_widget(app, ui);
                    ui.add_space(10.0);
                }
                menu_with_icon(ui, Icon::Branch, &tr("Git"), |ui| git_menu(app, ui));
                menu_with_icon(ui, Icon::Split, &tr("View"), |ui| view_menu(app, ui));
                menu_with_icon(ui, Icon::Info, &tr("Help"), |ui| help_menu(app, ui));
            });
        });
}

/// The repository in use, like the project widget of IDEA's header; several can be open at once.
fn repo_widget(app: &mut GitLoomApp, ui: &mut Ui) {
    let p = pal();
    let name = app.repo.as_ref().map(|r| r.name()).unwrap_or_default();
    let several = app.sessions.iter().filter(|s| s.repo.is_some()).count() > 1;
    // Cap the repo widget width so a long directory name cannot push the menus away.
    let w = widgets::text_w(ui.painter(), &name, widgets::font())
        .min(180.0)
        + 32.0
        + if several { 14.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    icons::draw(
        ui.painter(),
        Icon::Repo,
        Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), vec2(14.0, 14.0)),
        p.accent,
    );
    let shown = widgets::elide(ui.painter(), &name, widgets::font(), (w - 36.0).max(40.0));
    let tw = widgets::text(
        ui.painter(),
        pos2(rect.left() + 24.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &shown,
        widgets::font(),
        p.text,
    );
    if several {
        icons::draw(
            ui.painter(),
            Icon::ChevronDown,
            Rect::from_center_size(
                pos2(rect.left() + 24.0 + tw + 8.0, rect.center().y),
                vec2(12.0, 12.0),
            ),
            p.text_dim,
        );
    }
    let popup = ui.id().with("repo_menu");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    if app.repo_menu {
        app.repo_menu = false;
        ui.memory_mut(|m| m.open_popup(popup));
    }
    resp.clone().on_hover_text(tr("Repositories"));
    egui::popup_below_widget(
        ui,
        popup,
        &resp,
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            egui::Frame::popup(ui.style())
                .fill(p.panel)
                .stroke(Stroke::new(1.0f32, p.border))
                .show(ui, |ui| {
                    widgets::menu_start(ui);
                    let repos: Vec<(usize, String, String)> = app
                        .sessions
                        .iter()
                        .enumerate()
                        .filter_map(|(i, s)| {
                            s.repo
                                .as_ref()
                                .map(|r| (i, r.name(), r.display()))
                        })
                        .collect();
                    for (i, n, path) in repos {
                        if widgets::menu_check_detail(ui, &n, &path, i == app.active) {
                            app.activate(i);
                        }
                    }
                    widgets::menu_sep(ui);
                    if widgets::menu_item(ui, &tr("Open Repository..."), "", true) {
                        if let Some(dir) = app.pick_folder() {
                            app.open_repo(dir);
                        }
                    }
                    if widgets::menu_item(ui, &tr("Close Repository"), "", true) {
                        app.close_repo();
                    }
                });
        },
    );
}

fn git_menu(app: &mut GitLoomApp, ui: &mut Ui) {
    widgets::menu_start(ui);
    let open = app.repo.is_some();
    let busy = app.status.in_progress.is_some();
    if widgets::menu_item(ui, &tr("Clone..."), "", true) {
        app.dialogs.push(Dialog::Clone {
            url: String::new(),
            dir: String::new(),
            running: false,
            error: None,
        });
    }
    if widgets::menu_item(ui, &tr("Open Repository..."), "", true) {
        if let Some(dir) = app.pick_folder() {
            app.open_repo(dir);
        }
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Commit..."), "Ctrl+K", open && !busy) {
        commit::focus_commit(app, ui.ctx());
    }
    if widgets::menu_item(ui, &tr("Update Project"), "Ctrl+T", open && !busy) {
        app.update_project();
    }
    if widgets::menu_item(ui, &tr("Push..."), "Ctrl+Shift+K", open) {
        app.open_push_dialog();
    }
    if widgets::menu_item(
        ui,
        &tr("Pull..."),
        "",
        open && !busy && app.status.upstream.is_some(),
    ) {
        app.pull();
    }
    if widgets::menu_item(ui, &tr("Fetch"), "", open) {
        app.fetch();
    }
    let several = app.sessions.iter().filter(|s| s.repo.is_some()).count() > 1;
    if widgets::menu_item(ui, &tr("Push All"), "", several) {
        app.push_all();
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("New Branch..."), "", open) {
        app.new_branch_dialog(None);
    }
    if widgets::menu_item(ui, &tr("Branches..."), "", open) {
        app.branches_anchor = egui::pos2(60.0, 36.0);
        app.branches_popup = true;
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Stashes..."), "", open) {
        app.windows.stashes = true;
    }
    if widgets::menu_item(ui, &tr("Tags..."), "", open) {
        app.windows.tags = true;
    }
    if widgets::menu_item(ui, &tr("Manage Remotes..."), "", open) {
        app.windows.remotes = true;
    }
    if widgets::menu_item(ui, &tr("Worktrees..."), "", open) {
        app.select_tool(ui.ctx(), ToolTab::Worktree);
    }
    if widgets::menu_item(ui, &tr("Submodules..."), "", open) {
        app.open_submodules();
    }
    if widgets::menu_item(ui, &tr("Pull Requests..."), "", open) {
        app.open_pull_requests();
    }
    if widgets::menu_item(ui, &tr("Create Pull Request..."), "", open) {
        app.pull_request_dialog();
    }
    widgets::menu_sep(ui);
    let conflicts = !app.status.conflicts().is_empty();
    if widgets::menu_item(
        ui,
        &tr("Resolve Conflicts..."),
        "",
        open && (conflicts || busy),
    ) {
        app.open_conflicts();
    }
    if widgets::menu_item(
        ui,
        &tr("Rollback..."),
        "Ctrl+Alt+Z",
        open && !app.commit.selected.is_empty(),
    ) {
        let entries = app.commit.selected.clone();
        app.rollback(entries);
    }
    if widgets::menu_item(
        ui,
        &tr("Undo Last Commit"),
        "",
        open && app.status.oid.is_some(),
    ) {
        app.undo_commit();
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Close Repository"), "", open) {
        app.close_repo();
    }
}

fn view_menu(app: &mut GitLoomApp, ui: &mut Ui) {
    widgets::menu_start(ui);
    let open = app.repo.is_some();
    if widgets::menu_item(ui, &tr("Tool Window: Commit"), "Alt+0", open) {
        app.select_tool(ui.ctx(), ToolTab::Commit);
    }
    if widgets::menu_item(ui, &tr("Tool Window: Git Log"), "Alt+9", open) {
        app.select_tool(ui.ctx(), ToolTab::Log);
    }
    if widgets::menu_item(ui, &tr("Tool Window: Console"), "", open) {
        app.select_tool(ui.ctx(), ToolTab::Console);
    }
    if widgets::menu_item(ui, &tr("Tool Window: Worktree"), "", open) {
        app.select_tool(ui.ctx(), ToolTab::Worktree);
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Refresh"), "Ctrl+Alt+Y", open) {
        app.refresh(true);
    }
    widgets::menu_sep(ui);
    if widgets::menu_item(ui, &tr("Settings..."), "", true) {
        app.dialogs.push(Dialog::Settings);
    }
}

fn help_menu(app: &mut GitLoomApp, ui: &mut Ui) {
    widgets::menu_start(ui);
    if widgets::menu_item(ui, &tr("Keyboard Shortcuts"), "", true) {
        app.dialogs.push(Dialog::Shortcuts);
    }
    if widgets::menu_item(ui, &tr("About GitLoom"), "", true) {
        app.dialogs.push(Dialog::About);
    }
}

fn shortcuts_text() -> String {
    [
        ("Ctrl+K, Ctrl+Enter", "Commit"),
        ("Ctrl+Shift+K", "Push"),
        ("Ctrl+T", "Update Project"),
        ("Ctrl+Alt+Z", "Rollback"),
        ("Ctrl+D", "Show Diff"),
        ("Alt+0", "Tool Window: Commit"),
        ("Alt+9", "Tool Window: Git Log"),
        ("Alt+`", "Git Operations Popup"),
        ("Ctrl+Alt+Y, F5", "Refresh"),
        ("Esc", "Close popup"),
    ]
    .iter()
    .map(|(k, v)| format!("{:<24} {}", k, tr(v)))
    .collect::<Vec<_>>()
    .join("\n")
}

/// IDEA's "VCS Operations Popup" (Alt+`): the everyday actions in one list.
fn ops_popup(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.ops_popup {
        return;
    }
    let p = pal();
    let pos = app.ops_anchor;
    let resp = egui::Area::new(egui::Id::new("ops_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .sense(Sense::click())
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(p.panel)
                .stroke(Stroke::new(1.0f32, p.border))
                .show(ui, |ui| {
                    widgets::menu_start(ui);
                    ui.set_min_width(240.0);
                    let open = app.repo.is_some();
                    let busy = app.status.in_progress.is_some();
                    if widgets::menu_item(ui, &tr("Commit..."), "Ctrl+K", open && !busy) {
                        commit::focus_commit(app, ui.ctx());
                    }
                    widgets::menu_sep(ui);
                    if widgets::menu_item(ui, &tr("Update Project"), "Ctrl+T", open && !busy) {
                        app.update_project();
                    }
                    if widgets::menu_item(ui, &tr("Push..."), "Ctrl+Shift+K", open) {
                        app.open_push_dialog();
                    }
                    if widgets::menu_item(ui, &tr("Pull..."), "", open && !busy) {
                        app.pull();
                    }
                    if widgets::menu_item(ui, &tr("Fetch"), "", open) {
                        app.fetch();
                    }
                    let several = app.sessions.iter().filter(|s| s.repo.is_some()).count() > 1;
                    if widgets::menu_item(ui, &tr("Push All"), "", several) {
                        app.push_all();
                    }
                    widgets::menu_sep(ui);
                    if widgets::menu_item(ui, &tr("Branches..."), "", open) {
                        app.ops_popup = false;
                app.branches_anchor = pos + vec2(0.0, 460.0);
                        app.branches_popup = true;
                    }
                    if widgets::menu_item(ui, &tr("New Branch..."), "", open) {
                        app.new_branch_dialog(None);
                    }
                    if widgets::menu_item(ui, &tr("Stashes..."), "", open) {
                        app.windows.stashes = true;
                    }
                    widgets::menu_sep(ui);
                    if widgets::menu_item(
                        ui,
                        &tr("Resolve Conflicts..."),
                        "",
                        open && (busy || !app.status.conflicts().is_empty()),
                    ) {
                        app.open_conflicts();
                    }
                    if widgets::menu_item(ui, &tr("Close"), "Esc", true) { app.ops_popup = false; }
                });
        });
    let pressed = ctx.input(|i| i.pointer.any_pressed());
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if pressed && !resp.response.contains_pointer() {
        app.ops_popup = false;
    }
    if esc {
        app.ops_popup = false;
    }
}

// ---- tool window stripe ----------------------------------------------------

fn tool_bar(app: &mut GitLoomApp, ctx: &egui::Context) {
    egui::SidePanel::left("tool_bar")
        .exact_width(66.0)
        .resizable(false)
        .frame(egui::Frame::new().fill(pal().panel))
        .show(ctx, |ui| {
            ui.add_space(6.0);
            let r = ui.max_rect();
            tool_button(app, ui, Icon::Commit, &tr("Commit"), Some(ToolTab::Commit), r);
            tool_button(app, ui, Icon::Log, "Git", Some(ToolTab::Log), r);
            tool_button(app, ui, Icon::Branch, &tr("Branches"), None, r);
            tool_button(
                app,
                ui,
                Icon::Worktree,
                &tr("Worktree"),
                Some(ToolTab::Worktree),
                r,
            );
            tool_button(app, ui, Icon::Console, &tr("Console"), Some(ToolTab::Console), r);
            // The bottom slot holds settings.
            let y = r.bottom() - 52.0;
            let rect = Rect::from_min_size(pos2(r.left(), y), vec2(66.0, 46.0));
            let resp = ui.interact(rect, egui::Id::new("tool_settings"), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, 0.0, pal().hover);
            }
            icons::draw(
                ui.painter(),
                Icon::Settings,
                Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), vec2(18.0, 18.0)),
                if resp.hovered() {
                    pal().text
                } else {
                    pal().text_dim
                },
            );
            widgets::text(
                ui.painter(),
                pos2(rect.center().x, rect.top() + 36.0),
                egui::Align2::CENTER_CENTER,
                &tr("Settings"),
                widgets::small(),
                pal().text_dim,
            );
            if resp.on_hover_text(tr("Settings")).clicked() {
                app.dialogs.push(Dialog::Settings);
            }
            let r = ui.max_rect();
            widgets::line(
                ui.painter(),
                r.right_top(),
                r.right_bottom(),
                pal().separator,
            );
        });
}

fn tool_button(
    app: &mut GitLoomApp,
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tab: Option<ToolTab>,
    panel: Rect,
) {
    let p = pal();
    let active = tab == Some(app.tab);
    let (rect, resp) = ui.allocate_exact_size(vec2(66.0, 48.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, 0.0, p.bg);
        ui.painter().rect_filled(
            Rect::from_min_size(rect.left_top(), vec2(3.0, rect.height())),
            0.0,
            p.accent,
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, p.hover);
    }
    let color = if active {
        p.accent
    } else if resp.hovered() {
        p.text
    } else {
        p.text_dim
    };
    icons::draw(
        ui.painter(),
        icon,
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 18.0), vec2(18.0, 18.0)),
        color,
    );
    widgets::text(
        ui.painter(),
        pos2(rect.center().x, rect.top() + 38.0),
        egui::Align2::CENTER_CENTER,
        &tr(label),
        widgets::small(),
        color,
    );
    if resp.on_hover_text(tr(label)).clicked() {
        match tab {
            Some(t) => app.select_tool(ui.ctx(), t),
            None => {
                app.branches_anchor = pos2(panel.right() + 6.0, rect.top());
                app.branches_popup = true;
            }
        }
    }
}

// ---- status bar -------------------------------------------------------------

fn status_bar(app: &mut GitLoomApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("status_bar")
        .exact_height(26.0)
        .frame(egui::Frame::new().fill(pal().panel))
        .show(ctx, |ui| {
            let r = ui.max_rect();
            widgets::line(ui.painter(), r.left_top(), r.right_top(), pal().separator);
            ui.horizontal_centered(|ui| {
                ui.add_space(8.0);
                branch_widget(app, ui);
                ui.add_space(16.0);
                // IDEA-style status bar: pending background work, in-progress operation
                // and the indexed working-tree change count at a glance.
                let busy = app.executor.running() > 0
                    || app.status_loading
                    || app.branches_loading
                    || app.log.loading;
                if busy {
                    ui.add(egui::Spinner::new().size(12.0));
                    ui.label(egui::RichText::new(tr("Refreshing...")).small().color(pal().text_dim));
                    ui.add_space(12.0);
                }
                if let Some(kind) = app.status.in_progress {
                    let label = match kind {
                        gitloom_core::model::InProgress::Merge => tr("Merge in progress"),
                        gitloom_core::model::InProgress::Rebase => tr("Rebase in progress"),
                        gitloom_core::model::InProgress::CherryPick => tr("Cherry-pick in progress"),
                        gitloom_core::model::InProgress::Revert => tr("Revert in progress"),
                    };
                    ui.label(egui::RichText::new(label).small().color(pal().warning));
                    ui.add_space(12.0);
                }
                if !app.status_loading {
                    let n = app.commit.entries.len();
                    let conflicts = app.status.conflicts().len();
                    let label = if conflicts > 0 {
                        trf("{n} conflicts", &[("n", &conflicts.to_string())])
                    } else {
                        trf("{n} changes", &[("n", &n.to_string())])
                    };
                    ui.label(
                        egui::RichText::new(label)
                            .small()
                            .color(if conflicts > 0 { pal().error } else { pal().text_dim }),
                    );
                }
            });
        });
}

/// IDEA's branch widget: "main ▲1 ▼2", click opens the Branches popup.
fn branch_widget(app: &mut GitLoomApp, ui: &mut Ui) {
    let p = pal();
    let name = app.current_branch();
    let show_sync = app.status.upstream.is_some() && !app.status.detached;
    let (a, b) = (app.status.ahead, app.status.behind);
    let sync = format!("↑{} ↓{}", a, b);
    let w = 30.0
        + widgets::text_w(ui.painter(), &name, widgets::font())
        + if show_sync && (a > 0 || b > 0) {
            widgets::text_w(ui.painter(), &sync, widgets::small()) + 8.0
        } else {
            0.0
        };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    icons::draw(
        ui.painter(),
        if app.status.detached {
            Icon::Commit
        } else {
            Icon::Branch
        },
        Rect::from_center_size(pos2(rect.left() + 11.0, rect.center().y), vec2(15.0, 15.0)),
        p.accent,
    );
    let nw = widgets::row_text(
        ui.painter(),
        rect,
        rect.left() + 22.0,
        &name,
        widgets::font(),
        p.accent,
    );
    if show_sync && (a > 0 || b > 0) {
        let x = rect.left() + 22.0 + nw + 8.0;
        let aw = widgets::row_text(
            ui.painter(),
            rect,
            x,
            &format!("↑{}", a),
            widgets::small(),
            p.success,
        );
        widgets::row_text(
            ui.painter(),
            rect,
            x + aw + 4.0,
            &format!("↓{}", b),
            widgets::small(),
            p.warning,
        );
    }
    if resp.on_hover_text(tr("Branches")).clicked() {
        app.branches_anchor = pos2(rect.left(), rect.top() - 460.0);
        app.branches_popup = true;
    }
}

// ---- tool window ------------------------------------------------------------

fn dock_controls(app: &mut GitLoomApp, ui: &mut Ui) {
    let left = app.tool_dock_left();
    let floating = app.settings.tool_float;
    if widgets::icon_button(ui, Icon::Worktree, floating, &tr("Float window")) {
        app.set_tool_float(!floating);
    }
    let (icon, tip) = if left {
        (Icon::Down, tr("Dock to bottom"))
    } else {
        (Icon::Up, tr("Dock to left"))
    };
    if widgets::icon_button(ui, icon, false, &tip) {
        app.set_tool_float(false);
        app.set_tool_dock(!left);
    }
    ui.separator();
}

fn floating_tool_window(app: &mut GitLoomApp, ctx: &egui::Context) {
    let p = pal();
    let mut open = app.settings.tool_float;
    let title = app.tab.title();
    egui::Window::new(format!("{} - {}", tr("Tool Window"), title))
        .id(egui::Id::new("floating_tool_window"))
        .open(&mut open)
        .default_size([980.0, 420.0])
        .min_size([420.0, 220.0])
        .resizable(true)
        .collapsible(false)
        .frame(egui::Frame::window(&ctx.style()).fill(p.bg))
        .show(ctx, |ui| {
            let full = ui.max_rect();
            ui.set_min_size(full.size().max(vec2(420.0, 220.0)));
            let mut content = ui.new_child(
                UiBuilder::new().max_rect(full).layout(Layout::top_down(egui::Align::Min)),
            );
            content.set_clip_rect(full);
            tool_window(app, &mut content);
        });
    if !open { app.set_tool_float(false); }
}

fn tool_window(app: &mut GitLoomApp, ui: &mut Ui) {
    let p = pal();
    let full = ui.max_rect();
    let header = Rect::from_min_size(full.min, vec2(full.width(), 28.0));
    ui.painter().rect_filled(header, 0.0, p.panel);
    widgets::line(
        ui.painter(),
        header.left_bottom(),
        header.right_bottom(),
        p.separator,
    );
    let title = app.tab.title();
    widgets::text(
        ui.painter(),
        pos2(header.left() + 12.0, header.center().y),
        egui::Align2::LEFT_CENTER,
        &title,
        widgets::font(),
        p.text,
    );
    let mut bar = ui.new_child(
        UiBuilder::new()
            .id_salt(ui.next_auto_id())
            .max_rect(header.shrink2(vec2(6.0, 0.0)))
            .layout(Layout::right_to_left(egui::Align::Center)),
    );
    dock_controls(app, &mut bar);
    match app.tab {
        ToolTab::Commit => commit::toolbar(app, &mut bar),
        ToolTab::Log => log::toolbar(app, &mut bar),
        ToolTab::Console => console::toolbar(app, &mut bar),
        ToolTab::Worktree => worktree::toolbar(app, &mut bar),
    }
    let body = Rect::from_min_size(
        pos2(full.left(), header.bottom()),
        vec2(full.width(), full.height() - 28.0),
    );
    let mut content = ui.new_child(
        UiBuilder::new()
            .id_salt(ui.next_auto_id())
            .max_rect(body)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    content.set_clip_rect(body);
    match app.tab {
        ToolTab::Commit => commit::show(app, &mut content),
        ToolTab::Log => log::show(app, &mut content),
        ToolTab::Console => console::show(app, &mut content),
        ToolTab::Worktree => worktree::show(app, &mut content),
    }
}
