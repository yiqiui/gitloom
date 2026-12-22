//! The "Annotate" window: who last changed every line, shown next to the file like IDEA's blame.

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui, UiBuilder};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{format_date_time, replace_separator};

use crate::app::GitLoomApp;
use crate::ui::{icons::Icon, widgets::{self, pal, blend}};

/// Two text lines per source line: author and date, then hash and message.
const ROW_H: f32 = 34.0;
const GUTTER: f32 = 300.0;

pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.blame {
        return;
    }
    let p = pal();
    let path = app.blame.path.clone();
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let mut open = true;
    egui::Window::new(trf("Annotate: {name}", &[("name", &name)]))
        .id(egui::Id::new("blame_window"))
        .open(&mut open)
        .fixed_size([1100.0, 720.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .vscroll(false)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(640.0, 360.0));
            let full = ui.max_rect();
            let bar = Rect::from_min_size(full.min, vec2(full.width(), 30.0));
            widgets::line(ui.painter(), bar.left_bottom(), bar.right_bottom(), p.separator);
            {
                let mut c = ui.new_child(
                    UiBuilder::new()
                        .max_rect(bar.shrink2(vec2(6.0, 0.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                let mut label = replace_separator(&path);
                if let Some(rev) = &app.blame.rev { label.push_str(&format!("  @ {rev}")); }
                widgets::row_text(c.painter(), bar, bar.left() + 8.0, &label, widgets::font(), p.text_dim);
                c.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::Commit, false, &tr("Annotate Revision")) {
                        app.dialogs.push(crate::app::Dialog::BlameRevision {
                            path: path.clone(),
                            value: app.blame.rev.clone().unwrap_or_default(),
                        });
                    }
                    if widgets::icon_button(ui, Icon::History, false, &tr("Show History")) {
                        app.open_file_history(&path);
                    }
                    if widgets::icon_button(ui, Icon::Diff, false, &tr("Show Diff")) {
                        blame_diff(app);
                    }
                    if widgets::icon_button(ui, Icon::File, false, &tr("Open at Revision")) {
                        blame_open_at_revision(app);
                    }
                    if widgets::icon_button(ui, Icon::Edit, false, &tr("Edit at Revision")) {
                        let rev = app.blame.selected.clone().or_else(|| app.blame.rev.clone()).unwrap_or_else(|| app.status.head());
                        app.open_blame_edit(&rev, &path);
                    }
                });
            }
            let body_rect = Rect::from_min_size(pos2(full.left(), bar.bottom()), vec2(full.width(), full.bottom() - bar.bottom()));
            match (&app.blame.error, app.blame.lines.is_empty()) {
                (Some(e), _) => {
                    ui.painter().rect_filled(body_rect, 0.0, p.bg);
                    widgets::wrap_label(ui, e, p.error);
                }
                (None, true) => {
                    ui.painter().rect_filled(body_rect, 0.0, p.bg);
                    if !app.blame.loading {
                        widgets::empty_hint(ui, body_rect, &tr("There is nothing to annotate"));
                    }
                }
                _ => body(app, ui, body_rect),
            }
        });
    if !open {
        app.windows.blame = false;
    }
}

fn blame_diff(app: &mut GitLoomApp) {
    let Some(line) = app.blame.selected.as_ref().and_then(|h| app.blame.lines.iter().find(|l| &l.hash == h)).cloned() else {
        return;
    };
    let req = gitloom_core::model::DiffRequest::new(gitloom_core::model::DiffSpec::Revisions {
        a: format!("{}^", line.hash),
        b: line.hash.clone(),
        path: app.blame.path.clone(),
        old_path: None,
        status: 'M',
    });
    let target = crate::app::DiffTarget { name: app.blame.path.clone(), status: 'M', req };
    let short = line.hash.get(..9).unwrap_or(&line.hash).to_string();
    app.open_diff_window(line.summary.clone(), tr("Previous revision"), short, vec![target], 0);
}

fn body(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect) {
    let p = pal();
    ui.painter().rect_filled(rect, 0.0, p.bg);
    let lines = app.blame.lines.clone();
    let selected = app.blame.selected.clone();
    let char_w = widgets::text_w(ui.painter(), "M", widgets::mono());
    let no_w = char_w * 5.0 + 12.0;
    // Clamp content to the window width and elide long lines, so painted rows never
    // extend past the frame (a horizontal scrollbar beyond the frame is not useful).
    let total_w = rect.width();
    let count = lines.len();
    // A child ui keeps the scroll area inside `rect`; in the caller it would cover the toolbar.
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(rect);
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .id_salt("blame_scroll")
        .show_viewport(&mut c, |ui, viewport| {
            let row_painter = ui.painter().with_clip_rect(rect);
            let origin = ui.cursor().min;
            let _ = ui.allocate_exact_size(vec2(total_w, (count as f32 * ROW_H).max(viewport.height())), Sense::hover());
            let clip = ui.clip_rect();
            let first = ((clip.top() - origin.y) / ROW_H).floor().max(0.0) as usize;
            let last = ((clip.bottom() - origin.y) / ROW_H).ceil() as usize + 1;
            for i in first..last.min(count) {
                let l = &lines[i];
                let row = Rect::from_min_size(pos2(origin.x, origin.y + i as f32 * ROW_H), vec2(total_w, ROW_H)).intersect(rect);
                let is_sel = selected.as_deref() == Some(l.hash.as_str());
                let lane = p.lanes[(l.hash.bytes().map(|b| b as usize).sum::<usize>()) % p.lanes.len()];
                let mut bg = blend(p.bg, lane, 0.10);
                if i % 2 == 1 {
                    bg = blend(bg, p.text, 0.02);
                }
                if is_sel {
                    bg = blend(bg, p.accent, 0.22);
                }
                row_painter.rect_filled(row, 0.0, bg);
                let g = Rect::from_min_size(row.min, vec2(GUTTER, ROW_H));
                let (c1, c2) = (pos2(g.left() + 10.0, g.top() + 9.0), pos2(g.left() + 10.0, g.top() + 25.0));
                widgets::text(&row_painter, c1, egui::Align2::LEFT_CENTER, &widgets::elide(&row_painter, &l.author, widgets::font(), 170.0), widgets::font(), p.text);
                widgets::text(&row_painter, pos2(g.left() + 190.0, c1.y), egui::Align2::LEFT_CENTER, &format_date_time(l.time), widgets::small(), p.text_dim);
                widgets::text(&row_painter, pos2(g.left() + 10.0, c2.y), egui::Align2::LEFT_CENTER, l.short_hash(), widgets::mono_small(), p.accent);
                widgets::text(&row_painter, pos2(g.left() + 76.0, c2.y), egui::Align2::LEFT_CENTER, &widgets::elide(&row_painter, &l.summary, widgets::font(), 214.0), widgets::font(), p.text_dim);
                widgets::line(&row_painter, g.left_top(), g.right_top(), blend(p.separator, bg, 0.3));
                let resp = ui.interact(row, egui::Id::new(("blame_line", i)), Sense::click());
                if resp.hovered() {
                    widgets::line(&ui.painter().with_clip_rect(row), row.left_top(), row.right_top(), p.accent);
                }
                let no = (i + 1).to_string();
                let nw = widgets::text_w(&row_painter, &no, widgets::mono_small());
                widgets::row_text(&row_painter, Rect::from_min_size(pos2(g.right(), row.top()), vec2(no_w, row.height())), g.right() + no_w - 6.0 - nw, &no, widgets::mono_small(), p.text_dim);
                let tx = g.right() + no_w;
                let text_rect = Rect::from_min_size(pos2(tx, row.top()), vec2((row.right() - tx).max(0.0), row.height())).intersect(rect);
                let shown = widgets::elide(&row_painter, &l.content, widgets::mono(), text_rect.width());
                widgets::row_text(&row_painter, text_rect, tx, &shown, widgets::mono(), p.text);
                let resp = resp.on_hover_text(format!("{} <{}>\n{}\n{}", l.author, l.author_mail, l.summary, l.hash));
                if resp.clicked() {
                    app.blame.selected = Some(l.hash.clone());
                }
                resp.context_menu(|ui| {
                    widgets::menu_start(ui);
                    if widgets::menu_item(ui, &tr("Show Diff"), "", true) {
                        app.blame.selected = Some(l.hash.clone());
                        blame_diff(app);
                    }
                    if widgets::menu_item(ui, &tr("Show History"), "", true) {
                        app.open_file_history(&app.blame.path.clone());
                    }
                    widgets::menu_sep(ui);
                    if widgets::menu_item(ui, &tr("Copy Revision Number"), "", true) {
                        app.copy_text(ui.ctx(), &l.hash);
                    }
                });
            }
        });
}

/// Opens the whole file as it looks at the selected blamed revision (or the blame start revision).
fn blame_open_at_revision(app: &mut GitLoomApp) {
    let path = app.blame.path.clone();
    let rev = app.blame.selected.clone().or_else(|| app.blame.rev.clone());
    let Some(rev) = rev else { return; };
    let req = gitloom_core::model::DiffRequest::new(gitloom_core::model::DiffSpec::Revisions {
        a: format!("{rev}^"),
        b: rev.clone(),
        path: path.clone(),
        old_path: None,
        status: 'M',
    });
    let target = crate::app::DiffTarget { name: path, status: 'M', req };
    let short: String = rev.chars().take(9).collect();
    app.open_diff_window(short.clone(), tr("At Revision"), short, vec![target], 0);
}
