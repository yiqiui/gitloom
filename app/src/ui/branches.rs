//! The Branches popup: local branches, remote branches and tags, with IDEA's branch actions.

use egui::{pos2, vec2, Align, Align2, Layout, Rect, Sense, Stroke, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::Branch;

use crate::app::{BranchSel, GitLoomApp};
use crate::ui::{icons::{self, Icon}, widgets::{self, pal}};

const SECTIONS: [&str; 3] = ["Local", "Remote", "Tags"];
const ACTIONS_W: f32 = 230.0;

pub fn popup(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.branches_popup {
        return;
    }
    let p = pal();
    let screen = ctx.screen_rect();
    // A fixed size keeps the layout the same on the first frame, when an Area has none yet.
    let size = vec2(720.0, 460.0).min(screen.size() - vec2(16.0, 16.0));
    let mut pos = app.branches_anchor;
    pos.x = pos.x.clamp(screen.left() + 4.0, (screen.right() - size.x - 4.0).max(screen.left() + 4.0));
    pos.y = pos.y.clamp(screen.top() + 4.0, (screen.bottom() - size.y - 4.0).max(screen.top() + 4.0));
    let resp = egui::Area::new(egui::Id::new("branches_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .sense(Sense::click())
        .show(ctx, |ui| {
            ui.set_min_size(size);
            ui.set_max_size(size);
            egui::Frame::popup(ui.style())
                .fill(p.panel)
                .stroke(Stroke::new(1.0f32, p.border))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    let rect = ui.max_rect();
                    // The rows are placed by hand, so tell the frame how far the content reaches.
                    ui.set_min_size(rect.size().max(vec2(0.0, 0.0)));
                    ui.set_clip_rect(rect);
                    body(app, ui, rect);
                });
        });
    let pressed = ctx.input(|i| i.pointer.any_pressed());
    if pressed && !resp.response.contains_pointer() {
        app.branches_popup = false;
    }
}

fn body(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
    {
        let mut c = ui.new_child(
            UiBuilder::new()
                .max_rect(top.shrink2(vec2(2.0, 2.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        c.spacing_mut().item_spacing.x = 10.0;
        // The field takes the space here so the button lands after it.
        let field_w = (c.available_width() - 100.0).max(120.0);
        let field = c.allocate_exact_size(vec2(field_w, 26.0), Sense::hover()).0;
        let mut f = c.new_child(UiBuilder::new().max_rect(field).layout(Layout::left_to_right(Align::Center)));
        let enter = {
            let r = widgets::search_field(&mut f, &mut app.branch_filter, &tr("branch name filter"));
            r.lost_focus() && r.ctx.input(|i| i.key_pressed(egui::Key::Enter))
        };
        if enter {
            if let Some((sel, _)) = visible_items(app).into_iter().find(|(s, _)| !s.tag) {
                app.branches_popup = false;
                app.checkout(&sel.name);
            }
        }
        if widgets::text_button(&mut c, &tr("New branch")) {
            app.new_branch_dialog(None);
        }
    }
    widgets::line(ui.painter(), top.left_bottom(), top.right_bottom(), p.separator);
    let actions = app.branch_sel.clone();
    let list_w = if actions.is_some() { rect.width() - ACTIONS_W } else { rect.width() };
    let list_rect = Rect::from_min_size(pos2(rect.left(), top.bottom()), vec2(list_w, rect.bottom() - top.bottom()));
    list(app, ui, list_rect);
    if let Some(sel) = actions {
        let panel = Rect::from_min_size(pos2(list_rect.right(), top.bottom()), vec2(ACTIONS_W, rect.bottom() - top.bottom()));
        widgets::line(ui.painter(), panel.left_top(), panel.left_bottom(), p.separator);
        actions_panel(app, ui, panel, &sel);
    }
}

/// `(selection, label)` of every local or remote branch passing the filter, current first.
fn visible_items(app: &GitLoomApp) -> Vec<(BranchSel, String)> {
    let f = app.branch_filter.trim().to_lowercase();
    let mut items: Vec<(BranchSel, String)> = app
        .branches
        .iter()
        .filter(|b| b.name.to_lowercase().contains(&f))
        .map(|b| (BranchSel { name: b.name.clone(), remote: b.is_remote, tag: false }, b.name.clone()))
        .collect();
    if f.is_empty() || "tags".contains(&f) {
        items.extend(app.tags.iter().filter(|t| t.name.to_lowercase().contains(&f)).map(|t| (BranchSel { name: t.name.clone(), remote: false, tag: true }, t.name.clone())));
    }
    let current = app.branches.iter().find(|b| b.current).map(|b| b.name.clone());
    let favs = &app.settings.favorite_branches;
    items.sort_by_key(|(s, _)| (
        s.tag,
        if s.remote { 1 } else { 0 },
        !favs.contains(&s.name),
        current.as_deref() != Some(s.name.as_str()),
        s.name.clone(),
    ));
    items
}

fn list(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(rect);
    let filter = app.branch_filter.clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .id_salt("branch_list")
        .show(&mut c, |ui| {
            ui.set_clip_rect(rect);
            ui.set_width(rect.width());
            let branches = app.branches.clone();
            let tags = app.tags.clone();
            let sel = app.branch_sel.clone();
            for section in SECTIONS {
                let (items, count_all): (Vec<(BranchSel, Branch)>, usize) = match section {
                    "Local" => (
                        branches
                            .iter()
                            .filter(|b| !b.is_remote)
                            .map(|b| (BranchSel { name: b.name.clone(), remote: false, tag: false }, b.clone()))
                            .collect::<Vec<_>>(),
                        branches.iter().filter(|b| !b.is_remote).count(),
                    ),
                    "Remote" => (
                        branches
                            .iter()
                            .filter(|b| b.is_remote)
                            .map(|b| (BranchSel { name: b.name.clone(), remote: true, tag: false }, b.clone()))
                            .collect::<Vec<_>>(),
                        branches.iter().filter(|b| b.is_remote).count(),
                    ),
                    _ => (
                        tags.iter()
                            .map(|t| (BranchSel { name: t.name.clone(), remote: false, tag: true }, Branch::default()))
                            .collect::<Vec<_>>(),
                        tags.len(),
                    ),
                };
                if count_all == 0 {
                    continue;
                }
                let mut open = !app.branch_collapsed.contains(section);
                widgets::section_header(ui, section, Some(count_all), &mut open);
                if open {
                    app.branch_collapsed.remove(section);
                } else {
                    app.branch_collapsed.insert(section);
                }
                if !open {
                    continue;
                }
                for (key, branch) in items {
                    if !key.name.to_lowercase().contains(&filter) {
                        continue;
                    }
                    let current = branch.current;
                    let worktree = branch.worktree;
                    let (ahead, behind, gone) = (branch.ahead, branch.behind, branch.gone);
                    let annotated = key.tag && tags.iter().any(|t| t.name == key.name && t.annotated);
                    let selected = sel.as_ref() == Some(&key);
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), widgets::ROW), Sense::click());
                    if selected {
                        ui.painter().rect_filled(r, 0.0, p.selection);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, 0.0, p.hover);
                    }
                    let icon = if key.tag { Icon::Tag } else if worktree { Icon::Worktree } else { Icon::Branch };
                    icons::draw(ui.painter(), icon, Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(15.0, 15.0)), if current { p.accent } else { p.text_dim });
                    widgets::row_text(ui.painter(), r, r.left() + 32.0, &key.name, if current || worktree { widgets::bold() } else { widgets::font() }, if current { p.accent } else { p.text });
                    let detail = if key.tag {
                        if annotated { tr("annotated tag") } else { String::new() }
                    } else if gone {
                        tr("gone")
                    } else if ahead > 0 || behind > 0 {
                        format!("↑{} ↓{}", ahead, behind)
                    } else {
                        String::new()
                    };
                    if !detail.is_empty() {
                        let w = widgets::text_w(ui.painter(), &detail, widgets::small());
                        widgets::row_text(ui.painter(), r, r.right() - 10.0 - w, &detail, widgets::small(), if key.tag { p.text_dim } else { p.success });
                    }
                    let resp = resp.on_hover_text(if key.tag { trf("Tag {name}", &[("name", &key.name)]) } else { branch.subject.clone() });
                    if resp.clicked() {
                        app.branch_sel = Some(key.clone());
                    }
                    if resp.double_clicked() && !key.tag {
                        app.branches_popup = false;
                        if branch.current {
                            app.branch_sel = Some(key.clone());
                        } else {
                            app.checkout(&key.name);
                        }
                    }
                }
            }
            if branches.is_empty() && tags.is_empty() {
                widgets::dim_label(ui, &tr("No branches"));
            }
        });
}

fn action(ui: &mut Ui, w: f32, label: &str, enabled: bool) -> bool {
    if enabled {
        ui.add_sized([w, 26.0], egui::Button::new(label).wrap_mode(egui::TextWrapMode::Extend)).clicked()
    } else {
        let r = ui.add_sized([w, 26.0], egui::Button::new(label).wrap_mode(egui::TextWrapMode::Extend).sense(Sense::hover()));
        let _r = r.on_hover_text(tr("Not available for this selection"));
        false
    }
}

fn actions_panel(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, sel: &BranchSel) {
    let p = pal();
    let mut c = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 8.0)))
            .layout(Layout::top_down(Align::Min)),
    );
    c.spacing_mut().item_spacing.y = 4.0;
    let w = rect.width() - 16.0;
    let branch = app.branches.iter().find(|b| b.name == sel.name && b.is_remote == sel.remote).cloned();
    widgets::text(c.painter(), pos2(rect.left() + 10.0, rect.top() + 14.0), Align2::LEFT_CENTER, &sel.name, widgets::bold(), p.text);
    c.add_space(16.0);
    let name = sel.name.clone();
    let current = branch.as_ref().is_some_and(|b| b.current);
    let busy = app.status.in_progress.is_some();
    if !sel.tag {
        if action(&mut c, w, &tr("Checkout"), !current && !busy && !branch.as_ref().is_some_and(|b| b.worktree)) {
            app.branches_popup = false;
            app.checkout(&name);
        }
    } else if action(&mut c, w, &tr("Checkout"), !busy) {
        app.branches_popup = false;
        let rev = name.clone();
        let action: crate::app::BoxAction = Box::new(move |app: &mut GitLoomApp| app.checkout_revision(&rev));
        app.confirm(tr("Checkout"), tr("You are about to switch to a detached revision. Proceed?"), tr("Checkout"), false, action);
    }
    if action(&mut c, w, &tr("New Branch from Selected"), true) {
        app.new_branch_dialog(Some(name.clone()));
    }
    if action(&mut c, w, &tr("Compare with Current"), !current) {
        app.branches_popup = false;
        app.compare_with_current(&name);
    }
    if action(&mut c, w, &tr("Rebase Current onto Selected"), !current && !busy) {
        app.branches_popup = false;
        app.rebase_onto(&name);
    }
    if action(&mut c, w, &tr("Checkout with Rebase"), !current && !busy) {
        app.branches_popup = false;
        app.checkout_with_rebase(&name);
    }
    if sel.remote && !current {
        if let Some(local) = branch.as_ref().map(|b| b.local_name()).filter(|n| !n.is_empty()) {
            if action(&mut c, w, &tr("Set Upstream"), !busy) {
                app.branches_popup = false;
                app.set_upstream(&local, &name);
            }
        }
    }
    if action(&mut c, w, &tr("Merge into Current"), !current && !busy) {
        app.branches_popup = false;
        app.merge(&name);
    }
    if action(&mut c, w, &tr("Merge into Current (Options...)"), !current && !busy) {
        app.branches_popup = false;
        app.merge_options_dialog(&name);
    }
    if sel.remote {
        if let Some(remote) = branch.as_ref().and_then(|b| b.remote.clone()) {
            if action(&mut c, w, &tr("Fetch"), true) {
                app.branches_popup = false;
                app.remote_fetch(&remote);
            }
        }
        if action(&mut c, w, &tr("Delete"), true) {
            app.branches_popup = false;
            if let Some(b) = branch {
                app.delete_branch(b);
            }
        }
    } else if sel.tag {
        if action(&mut c, w, &tr("Push"), true) {
            app.branches_popup = false;
            app.push_tag(&name);
        }
        if action(&mut c, w, &tr("Delete"), true) {
            app.branches_popup = false;
            app.delete_tag(&name);
        }
    } else {
        let has_upstream = branch.as_ref().is_some_and(|b| b.upstream.is_some());
        if action(&mut c, w, &tr("Update"), current && has_upstream && !busy) {
            app.branches_popup = false;
            app.update_project();
        }
        if action(&mut c, w, &tr("Push"), true) {
            app.branches_popup = false;
            let include = !current || branch.as_ref().is_some_and(|b| b.ahead > 0 || b.upstream.is_none());
            if let Some(b) = &branch {
                let remote = b
                    .upstream
                    .as_deref()
                    .and_then(|u| u.split('/').next())
                    .unwrap_or(&app.default_remote())
                    .to_string();
                let pb = crate::app::PushBranch { name: b.name.clone(), remote, upstream: b.upstream.clone(), ahead: b.ahead, behind: b.behind, include, gone: b.gone };
                let others: Vec<crate::app::PushBranch> = app
                    .branches
                    .iter()
                    .filter(|x| !x.is_remote && x.name != b.name && (x.ahead > 0 || x.upstream.is_none()))
                    .map(|x| {
                        let remote = x.upstream.as_deref().and_then(|u| u.split('/').next())
                            .map(str::to_string)
                            .unwrap_or_else(|| app.default_remote());
                        crate::app::PushBranch { name: x.name.clone(), remote, upstream: x.upstream.clone(), ahead: x.ahead, behind: x.behind, include: false, gone: x.gone }
                    })
                    .collect();
                let mut all = vec![pb];
                all.extend(others);
                app.dialogs.push(crate::app::Dialog::Push { branches: all, force: false });
            }
        }
        if action(&mut c, w, &tr("Rename"), !current) {
            app.dialogs.push(crate::app::Dialog::RenameBranch { old: name.clone(), name: name.clone() });
        }
        if action(&mut c, w, &tr("Delete"), !current) {
            app.branches_popup = false;
            if let Some(b) = branch {
                app.delete_branch(b);
            }
        }
    }
}
