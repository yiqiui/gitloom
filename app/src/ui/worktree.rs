//! The Worktree tool window: the repository's work trees, like IDEA's "Worktree" tab.

use egui::{pos2, vec2, Align, Layout, Rect, Ui, UiBuilder};
use gitloom_core::i18n::tr;

use crate::app::{Dialog, GitLoomApp};
use crate::ui::{
    icons::{self, Icon},
    widgets::{self, pal, Col, FLEX},
};

pub fn toolbar(app: &mut GitLoomApp, ui: &mut Ui) {
    if widgets::icon_button(ui, Icon::Plus, false, &tr("Add Worktree")) {
        let default_dir = app
            .repo()
            .map(|repo| {
                repo.root
                    .parent()
                    .map(|p| p.join(format!("{}-wt", repo.name())))
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        app.dialogs.push(Dialog::Worktree {
            dir: default_dir,
            branch: String::new(),
            new_branch: true,
            base: String::new(),
            error: None,
        });
    }
    let selected = app
        .worktree_sel
        .is_some_and(|i| app.worktrees.get(i).is_some_and(|w| !w.main));
    if widgets::icon_button_enabled(
        ui,
        Icon::Minus,
        false,
        selected,
        &tr("Remove Selected Worktree"),
    ) {
        remove_selected(app);
    }
    if selected {
        if let Some(w) = app.worktree_sel.and_then(|i| app.worktrees.get(i).cloned()).filter(|w| !w.main) {
            if widgets::icon_button(ui, Icon::Lock, false, &tr("Lock Worktree")) {
                app.worktree_lock(&w.path, None);
            }
            if widgets::icon_button(ui, Icon::Lock, false, &tr("Unlock Worktree")) {
                app.worktree_unlock(&w.path);
            }
            if widgets::icon_button(ui, Icon::Edit, false, &tr("Move Worktree")) {
                app.dialogs.push(Dialog::WorktreeMove { old: w.path.clone(), new_path: String::new(), error: None });
            }
        }
    }
    if widgets::icon_button(ui, Icon::Refresh, false, &tr("Prune Worktrees")) {
        app.worktree_prune();
    }
    if widgets::icon_button(ui, Icon::Refresh, false, &tr("Refresh")) {
        app.refresh(true);
    }
}

fn remove_selected(app: &mut GitLoomApp) {
    if let Some(w) = app
        .worktree_sel
        .and_then(|i| app.worktrees.get(i).cloned())
        .filter(|w| !w.main)
    {
        app.worktree_remove(&w.path);
    }
}

pub fn show(app: &mut GitLoomApp, ui: &mut Ui) {
    let p = pal();
    let cols = [
        Col {
            title: "Branch",
            width: 200.0,
        },
        Col {
            title: "Path",
            width: FLEX,
        },
        Col {
            title: "Status",
            width: 150.0,
        },
    ];
    let mut c = ui.new_child(
        UiBuilder::new()
            .id_salt(ui.next_auto_id())
            .max_rect(ui.max_rect())
            .layout(Layout::top_down(Align::Min)),
    );
    let cells = widgets::table_header(&mut c, &cols);
    let _ = cells;
    let rect = c.max_rect();
    c.set_clip_rect(rect);
    let worktrees = app.worktrees.clone();
    let sel = app.worktree_sel;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut c, |ui| {
            ui.set_clip_rect(rect);
            ui.set_width(rect.width());
            if worktrees.is_empty() {
                widgets::dim_label(ui, &tr("No worktrees"));
            }
            for (i, w) in worktrees.iter().enumerate() {
                let (r, resp) = widgets::select_row(ui, widgets::ROW, sel == Some(i));
                let cells = widgets::col_rects(&cols, r);
                let name = w
                    .branch
                    .clone()
                    .or_else(|| {
                        (!w.head.is_empty()).then(|| w.head.get(..9).unwrap_or(&w.head).to_string())
                    })
                    .unwrap_or_else(|| tr("detached").to_string());
                icons::draw(
                    ui.painter(),
                    Icon::Worktree,
                    Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(15.0, 15.0)),
                    if w.main { p.accent } else { p.text_dim },
                );
                let mut x = r.left() + 26.0;
                x += widgets::row_text(
                    ui.painter(),
                    cells[0],
                    x,
                    &name,
                    widgets::font(),
                    if w.main { p.accent } else { p.text },
                );
                if w.main {
                    widgets::row_text(
                        ui.painter(),
                        cells[0],
                        x + 8.0,
                        &tr("main"),
                        widgets::font(),
                        p.text_dim,
                    );
                }
                widgets::row_text(
                    ui.painter(),
                    cells[1],
                    cells[1].left() + 8.0,
                    &gitloom_core::model::replace_separator(&w.path),
                    widgets::font(),
                    p.text_dim,
                );
                let status = if w.locked {
                    tr("locked")
                } else if w.prunable {
                    tr("prunable")
                } else {
                    String::new()
                };
                widgets::row_text(
                    ui.painter(),
                    cells[2],
                    cells[2].left() + 8.0,
                    &status,
                    widgets::font(),
                    p.warning,
                );
                let resp = resp.on_hover_text(gitloom_core::model::replace_separator(&w.path));
                if resp.clicked() {
                    app.worktree_sel = Some(i);
                }
                if resp.double_clicked() {
                    app.open_repo(std::path::PathBuf::from(&w.path));
                }
                resp.context_menu(|ui| {
                    widgets::menu_start(ui);
                    if widgets::menu_item(ui, &tr("Open Worktree"), "", true) {
                        app.open_repo(std::path::PathBuf::from(&w.path));
                    }
                    widgets::menu_sep(ui);
                    if widgets::menu_item(ui, &tr("Remove Worktree"), "", !w.main) {
                        app.worktree_remove(&w.path);
                    }
                    if widgets::menu_item(ui, &tr("Copy Path"), "", true) {
                        app.copy_text(ui.ctx(), &w.path);
                    }
                });
            }
        });
}
