//! The diff viewer: side-by-side or unified, with change navigation and inline highlighting.

use egui::{pos2, vec2, Align, Align2, FontId, Layout, Rect, Sense, Ui, UiBuilder};
use gitloom_core::diff::{self, DiffLine, FileDiff, LineKind, SideLine, SideRow};
use gitloom_core::i18n::tr;
use gitloom_core::model::{replace_separator, BlameLine, DiffRequest, DiffSpec};

use crate::app::{DiffPrefs, DiffTarget, DiffWindowState, GitLoomApp};
use crate::ui::{icons::{self, Icon}, syntax, widgets::{self, pal}};

const LINE_H: f32 = 18.0;
/// Width of the gutter between the two sides.
const MID: f32 = 16.0;

enum DiffRows {
    Side(Vec<SideRow>),
    Unified(Vec<DiffLine>),
}

impl DiffRows {
    fn len(&self) -> usize {
        match self {
            DiffRows::Side(v) => v.len(),
            DiffRows::Unified(v) => v.len(),
        }
    }

    /// First row of every change block, used by "previous / next change".
    fn blocks(&self) -> Vec<usize> {
        match self {
            DiffRows::Side(v) => (0..v.len())
                .filter(|&i| v[i].changed() && (i == 0 || !v[i - 1].changed()))
                .collect(),
            DiffRows::Unified(v) => v
                .iter()
                .enumerate()
                .filter(|(i, l)| l.kind != LineKind::Context && (*i == 0 || v[i - 1].kind == LineKind::Context))
                .map(|(i, _)| i)
                .collect(),
        }
    }

    fn max_chars(&self) -> (usize, usize) {
        match self {
            DiffRows::Side(v) => {
                let max = |left: bool| {
                    v.iter()
                        .filter_map(|r| if left { r.left.as_ref() } else { r.right.as_ref() })
                        .map(|l| l.text.chars().count())
                        .max()
                        .unwrap_or(0)
                };
                (max(true), max(false))
            }
            DiffRows::Unified(v) => (v.iter().map(|l| l.text.chars().count()).max().unwrap_or(0), 0),
        }
    }
}

fn settings_menu(app: &mut GitLoomApp, ui: &mut Ui, prefs: DiffPrefs) {
    widgets::menu_start(ui);
    if widgets::menu_check(ui, &tr("Side-by-side diff viewer"), prefs.side_by_side, "") {
        app.diff.prefs.side_by_side = true;
        app.save_settings();
    }
    if widgets::menu_check(ui, &tr("Unified diff viewer"), !prefs.side_by_side, "") {
        app.diff.prefs.side_by_side = false;
        app.save_settings();
    }
    widgets::menu_sep(ui);
    if widgets::menu_check(ui, &tr("Highlight changed fragments"), prefs.inline, "") {
        app.diff.prefs.inline = !prefs.inline;
    }
    if widgets::menu_check(ui, &tr("Syntax highlighting"), prefs.syntax_highlight, "") {
        app.diff.prefs.syntax_highlight = !prefs.syntax_highlight;
        app.save_settings();
    }
    if widgets::menu_check(ui, &tr("Inline blame"), prefs.inline_blame, "") {
        app.diff.prefs.inline_blame = !prefs.inline_blame;
        app.save_settings();
    }
    widgets::menu_sep(ui);
    for (ws, label) in [(0u8, "Do not ignore whitespace"), (1, "Ignore whitespace at line ends"), (2, "Ignore all whitespace")] {
        if widgets::menu_check(ui, &tr(label), prefs.ws == ws, "") {
            app.diff.prefs.ws = ws;
            app.diff.cache.clear();
        }
    }
}

fn toolbar(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, req: &DiffRequest, can_rollback: bool, jump: &mut Option<i32>) {
    let p = pal();
    widgets::line(ui.painter(), rect.left_bottom(), rect.right_bottom(), p.separator);
    let prefs = app.diff.prefs;
    let mut c = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(6.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    if can_rollback && matches!(req.spec, DiffSpec::Work { .. } | DiffSpec::Untracked { .. }) {
        if let Some(e) = app.commit.selected.first().cloned() {
            if widgets::icon_button(&mut c, Icon::Rollback, false, &tr("Rollback (Ctrl+Alt+Z)")) {
                app.rollback(vec![e]);
            }
        }
    }
    if widgets::icon_button(&mut c, Icon::Up, false, &tr("Previous Change")) {
        *jump = Some(-1);
    }
    if widgets::icon_button(&mut c, Icon::Down, false, &tr("Next Change")) {
        *jump = Some(1);
    }
    if widgets::icon_button(&mut c, Icon::ExternalLink, false, &tr("External Diff")) {
        app.external_diff(req);
    }
    if widgets::icon_button(&mut c, Icon::Blame, app.diff.prefs.inline_blame, &tr("Inline blame")) {
        let path = match &req.spec {
            gitloom_core::model::DiffSpec::Work { path, .. } => path.clone(),
            gitloom_core::model::DiffSpec::Revisions { path, .. } => path.clone(),
            gitloom_core::model::DiffSpec::Untracked { path } => path.clone(),
            _ => String::new(),
        };
        if !path.is_empty() { app.open_blame(&path); }
    }
    let (icon, tip) = if prefs.side_by_side {
        (Icon::Unified, tr("Switch to Unified Diff Viewer"))
    } else {
        (Icon::Split, tr("Switch to Side-by-Side Diff Viewer"))
    };
    if widgets::icon_button(&mut c, icon, false, &tip) {
        app.diff.prefs.side_by_side = !prefs.side_by_side;
        app.save_settings();
    }
    c.with_layout(Layout::right_to_left(Align::Center), |ui| {
        widgets::icon_menu(ui, Icon::Settings, &tr("Diff Settings"), |ui| settings_menu(app, ui, prefs));
    });
}

/// Shows one file's diff inside `rect`, loading it on demand.
pub fn show(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, req: &DiffRequest, left: &str, right: &str, can_rollback: bool) {
    app.request_diff(req.clone());
    let mut jump = app.diff.jump.take();
    toolbar(app, ui, Rect::from_min_size(rect.min, vec2(rect.width(), 30.0)), req, can_rollback, &mut jump);
    let title = Rect::from_min_size(pos2(rect.left(), rect.top() + 30.0), vec2(rect.width(), 24.0));
    let body = Rect::from_min_size(pos2(rect.left(), title.bottom()), vec2(rect.width(), rect.bottom() - title.bottom()));
    let p = pal();
    match app.diff_of(req) {
        None => {
            ui.painter().rect_filled(Rect::from_min_size(title.min, vec2(title.width(), title.height() + body.height())), 0.0, p.bg);
            if app.diff.loading.contains(req) {
                widgets::empty_hint(ui, body, &tr("Loading..."));
            } else {
                widgets::empty_hint(ui, body, "");
            }
        }
        Some(fd) => {
            titles(ui, title, fd, left, right);
            let prefs = app.diff.prefs;
            let blame = app.diff.blame.get(&fd.path).cloned().unwrap_or_default();
            render(ui, body, fd, prefs, jump, &blame);
        }
    }
}

fn titles(ui: &mut Ui, rect: Rect, fd: &FileDiff, left: &str, right: &str) {
    let p = pal();
    ui.painter().rect_filled(rect, 0.0, p.panel);
    let (name, dir) = match fd.path.rfind('/') {
        Some(i) => (&fd.path[i + 1..], replace_separator(&fd.path[..i])),
        None => (fd.path.as_str(), String::new()),
    };
    let color = p.status_color(if fd.status == 'S' { 'M' } else { fd.status });
    icons::draw(ui.painter(), Icon::File, Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), vec2(15.0, 15.0)), color);
    // Reserve room for the right-hand revision label so a long path can never run under it.
    let rev = format!("({})", tr(right));
    let rev_w = widgets::text_w(ui.painter(), &rev, widgets::font());
    let right_x = rect.right() - 12.0 - rev_w;
    let left_region = Rect::from_min_max(rect.left_top(), pos2(right_x - 8.0, rect.bottom()));
    let left_painter = ui.painter().with_clip_rect(left_region);
    let mut x = rect.left() + 24.0;
    x += widgets::row_text(&left_painter, rect, x, name, widgets::font(), color) + 6.0;
    let left_label = format!("({})", tr(left));
    if !dir.is_empty() {
        x += widgets::row_text(&left_painter, rect, x, &dir, widgets::font(), p.text_dim) + 6.0;
    }
    widgets::row_text(&left_painter, rect, x, &left_label, widgets::font(), p.text_dim);
    widgets::row_text(ui.painter(), rect, right_x, &rev, widgets::font(), p.text_dim);
    widgets::line(ui.painter(), rect.left_bottom(), rect.right_bottom(), p.separator);
}

fn prefix_w(p: &egui::Painter, s: &str, upto: usize, mono: &FontId) -> f32 {
    match s.get(..upto) {
        Some(head) => widgets::text_w(p, head, mono.clone()),
        None => 0.0,
    }
}

fn draw_syntax_line(
    p: &egui::Painter,
    clip: Rect,
    x: f32,
    text: &str,
    font: &FontId,
    base: egui::Color32,
    lang: syntax::Lang,
) {
    let spans = syntax::highlight(lang, text);
    if spans.is_empty() {
        widgets::row_text(p, clip, x, text, font.clone(), base);
        return;
    }
    widgets::row_text(p, clip, x, text, font.clone(), base);
    for sp in spans.iter() {
        if sp.start >= sp.end || sp.end > text.len() { continue; }
        if !text.is_char_boundary(sp.start) || !text.is_char_boundary(sp.end) { continue; }
        let seg = &text[sp.start..sp.end];
        let sx = x + prefix_w(p, text, sp.start, font);
        let color = syntax::color(sp.kind);
        let p2 = p.with_clip_rect(clip);
        let galley = p2.layout_no_wrap(seg.to_owned(), font.clone(), color);
        let y = clip.center().y - galley.size().y / 2.0;
        p2.galley(pos2(sx, y), galley, color);
    }
}

/// Draws a GitLens-style inline blame annotation at the right edge of a code row.
fn draw_blame_annotation(p: &egui::Painter, rect: Rect, text: &str, font: &FontId, color: egui::Color32) {
    if text.is_empty() || rect.width() < 40.0 { return; }
    let p2 = p.with_clip_rect(rect);
    let shown = widgets::elide(p, text, font.clone(), rect.width());
    let w = widgets::text_w(p, &shown, font.clone());
    widgets::row_text(&p2, rect, rect.right() - w, &shown, font.clone(), color);
}

fn render(ui: &mut Ui, rect: Rect, fd: &FileDiff, prefs: DiffPrefs, jump: Option<i32>, blame: &[BlameLine]) {
    let p = pal();
    ui.painter().rect_filled(rect, 0.0, p.bg);
    if fd.binary {
        widgets::empty_hint(ui, rect, &tr("Binary file"));
        return;
    }
    if fd.too_large {
        widgets::empty_hint(ui, rect, &tr("The file is too large to display"));
        return;
    }
    if fd.is_empty() {
        widgets::empty_hint(ui, rect, &tr("No differences"));
        return;
    }
    let lang = if prefs.syntax_highlight { syntax::lang_for_path(&fd.path) } else { syntax::Lang::Plain };
    let rows = if prefs.side_by_side {
        DiffRows::Side(diff::side_by_side(&fd.hunks))
    } else {
        DiffRows::Unified(fd.hunks.iter().flat_map(|h| h.lines.iter().cloned()).collect())
    };
    let (mono, small_mono) = (widgets::mono(), widgets::mono_small());
    let char_w = widgets::text_w(ui.painter(), "M", mono.clone());
    let gut = char_w * 5.0 + 14.0;
    let width_of = |max_chars: usize| (max_chars.clamp(12, 260) as f32) * char_w + 28.0;
    let blame_w = if prefs.inline_blame && !blame.is_empty() { 260.0 } else { 0.0 };
    let (lw, rw) = rows.max_chars();
    let (lw, rw) = (width_of(lw) + blame_w, width_of(rw) + blame_w);
    let total_w = if prefs.side_by_side { gut * 2.0 + lw + rw + MID } else { gut * 2.0 + lw };
    let count = rows.len();
    let changes = rows.blocks();
    // A child ui keeps the scroll area inside `rect`; in the caller it would land at the caller's cursor.
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(rect);
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show_viewport(&mut c, |ui, viewport| {
            let origin = ui.cursor().min;
            let _ = ui.allocate_exact_size(vec2(total_w, (count as f32 * LINE_H).max(viewport.height())), Sense::hover());
            if let Some(dir) = jump {
                let y_of = |i: usize| i as f32 * LINE_H;
                let target = match dir {
                    1 => changes.iter().copied().find(|b| y_of(*b) > viewport.min.y + 2.0),
                    _ => changes.iter().rev().copied().find(|b| y_of(*b) < viewport.min.y - 2.0),
                };
                if let Some(b) = target {
                    let top = origin.y + y_of(b) - viewport.min.y;
                    ui.scroll_to_rect(Rect::from_min_size(pos2(origin.x, top), vec2(total_w, LINE_H * 2.0)), Some(Align::Center));
                }
            }
            let clip = ui.clip_rect();
            let first = ((clip.top() - origin.y) / LINE_H).floor().max(0.0) as usize;
            let last = ((clip.bottom() - origin.y) / LINE_H).ceil() as usize + 1;
            for r in first..last.min(count) {
                let row = Rect::from_min_size(pos2(origin.x, origin.y + r as f32 * LINE_H), vec2(total_w, LINE_H));
                match &rows {
                    DiffRows::Side(v) => side_row(ui, row, &v[r], gut, lw, rw, &mono, &small_mono, prefs.inline, lang, blame, prefs.inline_blame),
                    DiffRows::Unified(v) => unified_row(ui, row, &v[r], gut, &mono, &small_mono, lang, blame, prefs.inline_blame),
                }
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn side_row(ui: &mut Ui, row: Rect, r: &SideRow, gut: f32, lw: f32, rw: f32, mono: &FontId, small_mono: &FontId, inline: bool, lang: syntax::Lang, blame: &[BlameLine], show_blame: bool) {
    let p = pal();
    let painter = ui.painter();
    let bg_of = |s: &Option<SideLine>| match s {
        None => p.diff_empty,
        Some(s) => match s.kind {
            LineKind::Context => p.bg,
            LineKind::Add => p.diff_add,
            LineKind::Delete => p.diff_del,
        },
    };
    let left = Rect::from_min_size(row.min, vec2(gut + lw, row.height()));
    let right = Rect::from_min_size(pos2(left.right() + MID, row.top()), vec2(gut + rw, row.height()));
    painter.rect_filled(Rect::from_min_size(pos2(left.right(), row.top()), vec2(MID, row.height())), 0.0, p.diff_gutter);
    for (side, area) in [(&r.left, left), (&r.right, right)] {
        painter.rect_filled(area, 0.0, bg_of(side));
        let Some(s) = side else { continue };
        let g = Rect::from_min_size(area.min, vec2(gut, row.height()));
        if s.kind == LineKind::Context {
            painter.rect_filled(g, 0.0, p.diff_gutter);
        }
        if let Some(no) = s.no {
            let t = no.to_string();
            let w = widgets::text_w(&painter, &t, small_mono.clone());
            widgets::row_text(&painter, g, g.right() - 7.0 - w, &t, small_mono.clone(), p.text_dim);
        }
        let tx = area.left() + gut + 6.0;
        let text_rect = Rect::from_min_size(pos2(tx, row.top()), vec2(area.right() - tx - 4.0, row.height()));
        if inline {
            let color = match s.kind {
                LineKind::Add => p.diff_add_inline,
                LineKind::Delete => p.diff_del_inline,
                LineKind::Context => p.diff_chg_inline,
            };
            for (a, b) in &s.hl {
                let x0 = tx + prefix_w(&painter, &s.text, *a, mono);
                let x1 = (tx + prefix_w(&painter, &s.text, *b, mono)).max(x0 + 3.0);
                painter.rect_filled(Rect::from_min_max(pos2(x0, row.top() + 2.0), pos2(x1, row.bottom() - 2.0)), 2.0, color);
            }
        }
        if show_blame {
            let ann_rect = Rect::from_min_max(pos2(text_rect.right() - 258.0, row.top()), text_rect.right_bottom());
            if let Some(b) = s.no.and_then(|no| blame.iter().find(|b| b.line_no == no as usize)) {
                let label = format!("{} · {} · {}", b.author, gitloom_core::model::format_date_time(b.time), b.summary);
                draw_blame_annotation(&painter, ann_rect, &label, small_mono, p.text_faint);
            }
        }
        let code_right = if show_blame { text_rect.right() - 262.0 } else { text_rect.right() };
        let code_rect = Rect::from_min_max(pos2(tx, row.top()), pos2(code_right.max(tx + 20.0), row.bottom()));
        if lang == syntax::Lang::Plain {
            widgets::row_text(&painter, code_rect, tx, &s.text, mono.clone(), p.text);
        } else {
            draw_syntax_line(&painter, code_rect, tx, &s.text, mono, p.text, lang);
        }
    }
    let changed = |s: &Option<SideLine>| s.as_ref().is_some_and(|s| s.kind != LineKind::Context);
    if changed(&r.left) && changed(&r.right) {
        let y = row.center().y;
        widgets::line(&painter, pos2(left.right() + 2.0, y), pos2(right.left() - 2.0, y), p.accent);
    }
}

fn unified_row(ui: &mut Ui, row: Rect, l: &DiffLine, gut: f32, mono: &FontId, small_mono: &FontId, lang: syntax::Lang, blame: &[BlameLine], show_blame: bool) {
    let p = pal();
    let painter = ui.painter();
    let bg = match l.kind {
        LineKind::Context => p.bg,
        LineKind::Add => p.diff_add,
        LineKind::Delete => p.diff_del,
    };
    painter.rect_filled(row, 0.0, bg);
    let g1 = Rect::from_min_size(row.min, vec2(gut, row.height()));
    let g2 = Rect::from_min_size(pos2(row.left() + gut, row.top()), vec2(gut, row.height()));
    if l.kind == LineKind::Context {
        painter.rect_filled(g1, 0.0, p.diff_gutter);
        painter.rect_filled(g2, 0.0, p.diff_gutter);
    }
    for (no, g) in [(l.old_no, g1), (l.new_no, g2)] {
        if let Some(no) = no {
            let t = no.to_string();
            let w = widgets::text_w(&painter, &t, small_mono.clone());
            widgets::row_text(&painter, g, g.right() - 7.0 - w, &t, small_mono.clone(), p.text_dim);
        }
    }
    widgets::line(&painter, g2.left_top(), g2.left_bottom(), p.separator);
    let tx = g2.right() + 6.0;
    let text_rect = Rect::from_min_size(pos2(tx, row.top()), vec2(row.right() - tx - 4.0, row.height()));
    if show_blame {
        let ann_rect = Rect::from_min_max(pos2(text_rect.right() - 258.0, row.top()), text_rect.right_bottom());
        if let Some(no) = l.new_no.or(l.old_no) {
            if let Some(b) = blame.iter().find(|b| b.line_no == no as usize) {
                let label = format!("{} · {} · {}", b.author, gitloom_core::model::format_date_time(b.time), b.summary);
                draw_blame_annotation(&painter, ann_rect, &label, small_mono, p.text_faint);
            }
        }
    }
    let code_right = if show_blame { text_rect.right() - 262.0 } else { text_rect.right() };
    let code_rect = Rect::from_min_max(pos2(tx, row.top()), pos2(code_right.max(tx + 20.0), row.bottom()));
    if lang == syntax::Lang::Plain {
        widgets::row_text(&painter, code_rect, tx, &l.text, mono.clone(), p.text);
    } else {
        draw_syntax_line(&painter, code_rect, tx, &l.text, mono, p.text, lang);
    }
}

// ---- standalone "Changes" browser ------------------------------------------

fn file_list(app: &mut GitLoomApp, ui: &mut Ui, rect: Rect, files: &[DiffTarget], index: &mut usize) {
    let p = pal();
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(rect);
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), 24.0));
    c.painter().rect_filled(header, 0.0, p.panel);
    widgets::text(c.painter(), pos2(header.left() + 8.0, header.center().y), Align2::LEFT_CENTER, &tr("Name"), widgets::font(), p.text_dim);
    widgets::line(c.painter(), header.left_bottom(), header.right_bottom(), p.separator);
    let list = Rect::from_min_size(pos2(rect.left(), header.bottom()), vec2(rect.width(), rect.height() - 24.0));
    egui::ScrollArea::vertical().show(&mut c, |ui| {
        ui.set_clip_rect(list);
        ui.set_width(list.width());
        for (i, f) in files.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(list.width(), widgets::ROW), Sense::click());
            if i == *index {
                ui.painter().rect_filled(r, 0.0, p.selection);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 0.0, p.hover);
            }
            let color = p.status_color(f.status);
            icons::draw(ui.painter(), Icon::File, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(15.0, 15.0)), color);
            let name = f.name.rsplit('/').next().unwrap_or(&f.name);
            let nw = widgets::row_text(ui.painter(), r, r.left() + 26.0, name, widgets::font(), color);
            let dir = match f.name.rfind('/') {
                Some(k) => replace_separator(&f.name[..k]),
                None => String::new(),
            };
            if !dir.is_empty() {
                widgets::row_text(ui.painter(), r, r.left() + 26.0 + nw + 6.0, &dir, widgets::font(), p.text_dim);
            }
            let resp = resp.on_hover_text(replace_separator(&f.name));
            if resp.clicked() {
                *index = i;
                app.request_diff(f.req.clone());
            }
            resp.context_menu(|ui| {
                widgets::menu_start(ui);
                if widgets::menu_item(ui, &tr("Show History"), "", true) {
                    app.open_file_history(&f.name);
                }
                if widgets::menu_item(ui, &tr("Annotate"), "", f.status != 'D') {
                    app.open_blame(&f.name);
                }
                widgets::menu_sep(ui);
                if widgets::menu_item(ui, &tr("Copy Path"), "", true) {
                    app.copy_text(ui.ctx(), &replace_separator(&f.name));
                }
            });
        }
    });
}

/// The standalone diff window: file list on the left, the selected file's diff on the right.
pub fn window(app: &mut GitLoomApp, ctx: &egui::Context) {
    if !app.windows.diff {
        app.diff_window = None;
        return;
    }
    let Some(mut w) = app.diff_window.take() else {
        app.windows.diff = false;
        return;
    };
    if w.files.is_empty() {
        app.windows.diff = false;
        return;
    }
    w.index = w.index.min(w.files.len() - 1);
    let p = pal();
    let mut open = true;
    egui::Window::new(w.title.clone())
        .id(egui::Id::new("diff_window"))
        .open(&mut open)
        .default_size([1040.0, 720.0])
        .max_size([1400.0, 900.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .vscroll(false)
        .resizable(true)
        .frame(egui::Frame::window(&ctx.style()).fill(p.bg))
        .show(ctx, |ui| {
            ui.set_min_size(vec2(600.0, 320.0));
            let full = ui.max_rect();
            let files = w.files.clone();
            let bar = Rect::from_min_size(full.min, vec2(full.width(), 30.0));
            widgets::line(ui.painter(), bar.left_bottom(), bar.right_bottom(), p.separator);
            {
                let mut c = ui.new_child(
                    UiBuilder::new()
                        .max_rect(bar.shrink2(vec2(6.0, 0.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                if widgets::icon_button(&mut c, Icon::Up, false, &tr("Previous File")) {
                    w.index = w.index.saturating_sub(1);
                }
                if widgets::icon_button(&mut c, Icon::Down, false, &tr("Next File")) {
                    w.index = (w.index + 1).min(files.len() - 1);
                }
                let prefs = app.diff.prefs;
                c.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::icon_menu(ui, Icon::Settings, &tr("Diff Settings"), |ui| settings_menu(app, ui, prefs));
                });
            }
            let body = Rect::from_min_size(pos2(full.left(), bar.bottom()), vec2(full.width(), full.bottom() - bar.bottom()));
            let max_split = (body.width() - 360.0).max(180.0);
            let split = w.split.clamp(180.0, max_split);
            let list = Rect::from_min_size(body.min, vec2(split, body.height()));
            let handle = Rect::from_min_size(pos2(list.right(), body.top()), vec2(6.0, body.height()));
            w.split = (split + widgets::drag_handle(ui, egui::Id::new("diff_window_split"), handle, true)).clamp(180.0, max_split);
            widgets::line(ui.painter(), pos2(handle.center().x, body.top()), pos2(handle.center().x, body.bottom()), p.separator);
            file_list(app, ui, list, &files, &mut w.index);
            let view = Rect::from_min_size(pos2(handle.right(), body.top()), vec2(body.right() - handle.right(), body.height()));
            if let Some(t) = files.get(w.index) {
                show(app, ui, view, &t.req, &w.left_label, &w.right_label, false);
            }
        });
    if open {
        app.diff_window = Some(w);
    } else {
        app.windows.diff = false;
    }
}

/// Lets callers change the selected file without knowing the window's layout.
pub fn select_file(w: &mut DiffWindowState, delta: i32) {
    let n = w.files.len() as i32;
    w.index = (w.index as i32 + delta).clamp(0, n.max(1) - 1) as usize;
}
