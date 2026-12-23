//! The "Annotate" window: who last changed every line, shown next to the file like IDEA's blame.

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui};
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
        .id(egui::Id::new("blame_window_v2"))
        .open(&mut open)
        .fixed_size([1040.0, 620.0])
        .constrain(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .vscroll(false)
        .frame(egui::Frame::new().fill(p.panel)
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::symmetric(12, 8)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let mut label = replace_separator(&path);
                if let Some(rev) = &app.blame.rev { label.push_str(&format!("  @ {rev}")); }
                ui.label(egui::RichText::new(label).small().color(p.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::Commit, false, &tr("Annotate Revision")) {
                        app.dialogs.push(crate::app::Dialog::BlameRevision {
                            path: path.clone(), value: app.blame.rev.clone().unwrap_or_default(),
                        });
                    }
                    if widgets::icon_button(ui, Icon::History, false, &tr("Show History")) { app.open_file_history(&path); }
                    if widgets::icon_button(ui, Icon::Diff, false, &tr("Show Diff")) { blame_diff(app); }
                    if widgets::icon_button(ui, Icon::File, false, &tr("Open at Revision")) { blame_open_at_revision(app); }
                    if widgets::icon_button(ui, Icon::Edit, false, &tr("Edit at Revision")) {
                        let rev = app.blame.selected.clone().or_else(|| app.blame.rev.clone()).unwrap_or_else(|| app.status.head());
                        app.open_blame_edit(&rev, &path);
                    }
                    if widgets::button(ui, &tr("Close")) { app.windows.blame = false; }
                });
            });
            ui.separator();
            match (&app.blame.error, app.blame.lines.is_empty()) {
                (Some(e), _) => { widgets::wrap_label(ui, e, p.error); }
                (None, true) => {
                    if !app.blame.loading { widgets::dim_label(ui, &tr("There is nothing to annotate")); }
                }
                _ => body(app, ui, ui.available_rect_before_wrap()),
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
    let lines = app.blame.lines.clone();
    let selected = app.blame.selected.clone();
    let char_w = widgets::text_w(ui.painter(), "M", widgets::mono());
    let no_w = char_w * 5.0 + 12.0;
    let body_width = rect.width();
    // Native ScrollArea (no screen-space new_child) keeps all painting inside the window.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .id_salt("blame_scroll")
        .show(ui, |ui| {
            let row_painter = ui.painter().with_clip_rect(rect);
            for (i, l) in lines.iter().enumerate() {
                let (row, row_resp) = ui.allocate_exact_size(
                    egui::vec2(body_width, ROW_H), egui::Sense::click());
                let is_sel = selected.as_deref() == Some(l.hash.as_str());
                let lane = p.lanes[(l.hash.bytes().map(|b| b as usize).sum::<usize>()) % p.lanes.len()];
                let mut bg = blend(p.bg, lane, 0.10);
                if i % 2 == 1 { bg = blend(bg, p.text, 0.02); }
                if is_sel { bg = blend(bg, p.accent, 0.22); }
                row_painter.rect_filled(row, 0.0, bg);
                let g = Rect::from_min_size(row.min, vec2(GUTTER, ROW_H));
                let (c1, c2) = (pos2(g.left() + 10.0, g.top() + 9.0), pos2(g.left() + 10.0, g.top() + 25.0));
                widgets::text(&row_painter, c1, egui::Align2::LEFT_CENTER,
                    &widgets::elide(&row_painter, &l.author, widgets::font(), 170.0), widgets::font(), p.text);
                widgets::text(&row_painter, pos2(g.left() + 190.0, c1.y), egui::Align2::LEFT_CENTER,
                    &format_date_time(l.time), widgets::small(), p.text_dim);
                widgets::text(&row_painter, pos2(g.left() + 10.0, c2.y), egui::Align2::LEFT_CENTER,
                    l.short_hash(), widgets::mono_small(), p.accent);
                widgets::text(&row_painter, pos2(g.left() + 76.0, c2.y), egui::Align2::LEFT_CENTER,
                    &widgets::elide(&row_painter, &l.summary, widgets::font(), 214.0), widgets::font(), p.text_dim);
                widgets::line(&row_painter, g.left_top(), g.right_top(), blend(p.separator, bg, 0.3));
                let no = (i + 1).to_string();
                let nw = widgets::text_w(&row_painter, &no, widgets::mono_small());
                widgets::row_text(&row_painter, Rect::from_min_size(pos2(g.right(), row.top()), vec2(no_w, row.height())),
                    g.right() + no_w - 6.0 - nw, &no, widgets::mono_small(), p.text_dim);
                let tx = g.right() + no_w;
                let text_rect = Rect::from_min_size(pos2(tx, row.top()), vec2((row.right() - tx).max(0.0), row.height()));
                let shown = widgets::elide(&row_painter, &l.content, widgets::mono(), text_rect.width());
                widgets::row_text(&row_painter, text_rect, tx, &shown, widgets::mono(), p.text);
                let resp = row_resp.on_hover_text(format!("{} <{}>
{}
{}", l.author, l.author_mail, l.summary, l.hash));
                if resp.clicked() { app.blame.selected = Some(l.hash.clone()); }
                resp.context_menu(|ui| {
                    widgets::menu_start(ui);
                    if widgets::menu_item(ui, &tr("Show Diff"), "", true) {
                        app.blame.selected = Some(l.hash.clone());
                        blame_diff(app);
                    }
                    if widgets::menu_item(ui, &tr("Copy Revision Number"), "", true) {
                        app.copy_text(ui.ctx(), &l.hash);
                    }
                });
            }
        });
}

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
