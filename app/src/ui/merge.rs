//! The three-way merge editor for one conflicted file: "Yours" on the left, "Theirs" on the right.

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{InProgress, MergeSegment, Side};

use crate::app::{merge_rows, GitLoomApp, MergeState};
use crate::ui::{icons::{self, Icon}, widgets::{self, pal, blend}};

const LINE_H: f32 = 18.0;
const MID: f32 = 52.0;

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.merge {
        app.merge = None;
        return;
    }
    let Some(mut m) = app.merge.take() else {
        app.windows.merge = false;
        return;
    };
    let p = pal();
    // During a rebase git's stage 2 is the branch being rebased onto, which IDEA calls "theirs".
    let rebase = app.status.in_progress == Some(InProgress::Rebase);
    let (left_title, right_title) = if rebase { (tr("Theirs"), tr("Yours")) } else { (tr("Yours"), tr("Theirs")) };
    let mut open = true;
    let mut close = false;
    egui::Window::new(trf("Merge: {name}", &[("name", &m.path)]))
        .id(egui::Id::new("merge_window"))
        .open(&mut open)
        .default_size([1200.0, 760.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .min_width(640.0)
        .min_height(360.0)
        .vscroll(false)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(620.0, 340.0));
            let full = ui.max_rect();
            let unresolved = m.unresolved();
            let bar = Rect::from_min_size(full.min, vec2(full.width(), 32.0));
            widgets::line(ui.painter(), bar.left_bottom(), bar.right_bottom(), p.separator);
            let mut apply = false;
            {
                let mut c = ui.new_child(
                    UiBuilder::new()
                        .max_rect(bar.shrink2(vec2(8.0, 0.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                let status = if m.loading {
                    tr("Loading...")
                } else {
                    trf("{n} of {total} conflicts resolved", &[("n", &(m.conflicts - unresolved).to_string()), ("total", &m.conflicts.to_string())])
                };
                widgets::row_text(c.painter(), bar, bar.left() + 8.0, &status, widgets::font(), if unresolved == 0 && !m.loading { p.success } else { p.text_dim });
                c.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !m.loading {
                        if widgets::button(ui, &tr("Line Edit")) {
                            m.line_edit = !m.line_edit;
                        }
                        if widgets::button(ui, &tr("External Tool")) {
                            app.open_mergetool(&m.path);
                        }
                        if widgets::primary_button(ui, &tr("Apply")) {
                            apply = true;
                        }
                        if widgets::icon_button(ui, Icon::Up, false, &tr("Previous Conflict")) {
                            // Conflicts are listed in order; stepping is done by the scroll helper.
                            app.merge_jump = Some(-1);
                        }
                        if widgets::icon_button(ui, Icon::Down, false, &tr("Next Conflict")) {
                            app.merge_jump = Some(1);
                        }
                    }
                });
            }
            let body = Rect::from_min_size(pos2(full.left(), bar.bottom()), vec2(full.width(), full.bottom() - bar.bottom()));
            if m.loading {
                ui.painter().rect_filled(body, 0.0, p.bg);
                widgets::empty_hint(ui, body, &tr("Loading..."));
            } else if let Some(e) = &m.error {
                ui.painter().rect_filled(body, 0.0, p.bg);
                widgets::wrap_label(ui, e, p.error);
            } else {
                let jump = app.merge_jump.take();
                content(app, ui, body, &mut m, &left_title, &right_title, jump);
            }
            if apply && !m.loading {
                let text = gitloom_core::model::merge_text(&m.segments);
                app.resolve_merged(&m.path, &text);
                close = true;
            }
        });
    if close {
        open = false;
    }
    if open {
        app.merge = Some(m);
    } else {
        app.merge = None;
        app.windows.merge = false;
    }
}

fn content(_app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, m: &mut MergeState, left_title: &str, right_title: &str, jump: Option<i32>) {
    let p = pal();
    ui.painter().rect_filled(rect, 0.0, p.bg);
    let title = Rect::from_min_size(rect.min, vec2(rect.width(), 24.0));
    ui.painter().rect_filled(title, 0.0, p.panel);
    let half = (rect.width() - MID) / 2.0;
    widgets::text(ui.painter(), pos2(rect.left() + 10.0, title.center().y), egui::Align2::LEFT_CENTER, left_title, widgets::bold(), p.text);
    widgets::text(ui.painter(), pos2(rect.left() + half + MID + 10.0, title.center().y), egui::Align2::LEFT_CENTER, right_title, widgets::bold(), p.text);
    widgets::line(ui.painter(), title.left_bottom(), title.right_bottom(), p.separator);
    let body = Rect::from_min_size(pos2(rect.left(), title.bottom()), vec2(rect.width(), rect.bottom() - title.bottom()));
    if m.line_edit {
        line_editor(ui, body, m);
        return;
    }
    let rows = merge_rows(&m.segments);
    let char_w = widgets::text_w(ui.painter(), "M", widgets::mono());
    let max_chars = rows.iter().map(|r| r.left.chars().count().max(r.right.chars().count())).max().unwrap_or(0);
    let side_w = ((max_chars.clamp(20, 200) as f32) * char_w + 70.0).max((body.width() - MID) / 2.0);
    let total_w = side_w * 2.0 + MID;
    let no_w = char_w * 5.0 + 12.0;
    let count = rows.len();
    let conflicts: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.conflict.is_some()).map(|(i, _)| i).collect();
    // A child ui keeps the scroll area inside `body`; in the caller it would cover the toolbar.
    let mut c = ui.new_child(UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(body);
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .id_salt("merge_scroll")
        .show_viewport(&mut c, |ui, viewport| {
            let origin = ui.cursor().min;
            let _ = ui.allocate_exact_size(vec2(total_w, (count as f32 * LINE_H).max(viewport.height())), Sense::hover());
            if let Some(dir) = jump {
                let y_of = |i: usize| i as f32 * LINE_H;
                let target = match dir {
                    1 => conflicts.iter().copied().find(|b| y_of(*b) > viewport.min.y + 2.0),
                    _ => conflicts.iter().rev().copied().find(|b| y_of(*b) < viewport.min.y - 2.0),
                };
                if let Some(b) = target {
                    let top = origin.y + y_of(b) - viewport.min.y;
                    ui.scroll_to_rect(Rect::from_min_size(pos2(origin.x, top), vec2(total_w, LINE_H)), Some(Align::Center));
                }
            }
            let clip = ui.clip_rect();
            let first = ((clip.top() - origin.y) / LINE_H).floor().max(0.0) as usize;
            let last = ((clip.bottom() - origin.y) / LINE_H).ceil() as usize + 1;
            let mut pick: Option<(usize, Side)> = None;
            for i in first..last.min(count) {
                let r = &rows[i];
                let row = Rect::from_min_size(pos2(origin.x, origin.y + i as f32 * LINE_H), vec2(total_w, LINE_H));
                let bg = match r.kind {
                    1 => blend(p.bg, p.error, 0.16),
                    2 => p.diff_add,
                    _ => p.bg,
                };
                ui.painter().rect_filled(row, 0.0, bg);
                let left = Rect::from_min_size(row.min, vec2(side_w, LINE_H));
                let right = Rect::from_min_size(pos2(row.left() + side_w + MID, row.top()), vec2(side_w, LINE_H));
                for (text, area) in [(&r.left, left), (&r.right, right)] {
                    let no = (i + 1).to_string();
                    let nw = widgets::text_w(ui.painter(), &no, widgets::mono_small());
                    widgets::row_text(ui.painter(), area, area.left() + no_w - 6.0 - nw, &no, widgets::mono_small(), p.text_faint);
                    widgets::line(ui.painter(), pos2(area.left() + no_w, row.top()), pos2(area.left() + no_w, row.bottom()), p.separator);
                    let text_rect = Rect::from_min_size(pos2(area.left() + no_w + 6.0, row.top()), vec2(area.width() - no_w - 10.0, LINE_H));
                    widgets::row_text(ui.painter(), text_rect, text_rect.left(), text, widgets::mono(), p.text);
                }
                if let Some(k) = r.conflict {
                    let mid = Rect::from_min_size(pos2(left.right(), row.top()), vec2(MID, LINE_H));
                    ui.painter().rect_filled(mid, 0.0, p.panel);
                    let (b1, b2) = (
                        Rect::from_center_size(pos2(mid.left() + 14.0, row.center().y), vec2(22.0, 18.0)),
                        Rect::from_center_size(pos2(mid.right() - 14.0, row.center().y), vec2(22.0, 18.0)),
                    );
                    for (b, icon, side, tip) in [(b1, Icon::Stage, Side::Ours, tr("Accept left side")), (b2, Icon::Unstage, Side::Theirs, tr("Accept right side"))] {
                        let resp = ui.interact(b, ui.id().with(("merge_pick", k)).with(side == Side::Theirs), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(b, 3.0, p.hover);
                        }
                        icons::draw(ui.painter(), icon, b.shrink2(vec2(3.0, 2.0)), p.accent);
                        let resp = resp.on_hover_text(tip);
                        if resp.clicked() {
                            pick = Some((k, side));
                        }
                    }
                }
            }
            if let Some((k, side)) = pick {
                if let Some(seg) = m.segments.get_mut(k) {
                    if let MergeSegment::Conflict { resolved, .. } = seg {
                        *resolved = Some(side);
                    }
                }
            }
        });
}

/// Line-level conflict editor: edit the resolved text of each conflict line by line.
fn line_editor(ui: &mut Ui, rect: Rect, m: &mut MergeState) {
    let p = pal();
    ui.painter().rect_filled(rect, 0.0, p.bg);
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(rect);
    egui::ScrollArea::vertical().show(&mut c, |ui| {
        for (i, seg) in m.segments.iter_mut().enumerate() {
            if let gitloom_core::model::MergeSegment::Conflict { ours, theirs, resolved, custom, .. } = seg {
                let base = custom.clone().unwrap_or_else(|| match resolved {
                    Some(Side::Ours) => ours.clone(),
                    Some(Side::Theirs) => theirs.clone(),
                    None => format!("<<<<<<< Yours
{ours}=======
{theirs}>>>>>>> Theirs
"),
                });
                let mut text = base;
                ui.label(trf("Conflict {n}", &[("n", &(i + 1).to_string())]));
                let incoming = ui.add_sized(
                    [ui.available_width() - 8.0, 90.0],
                    egui::TextEdit::multiline(&mut text).font(egui::TextStyle::Monospace),
                );
                if incoming.changed() {
                    *custom = Some(text);
                    *resolved = None;
                }
            }
        }
    });
}
