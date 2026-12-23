//! Small building blocks shared by all tool windows, all drawn in IDEA's style.

use egui::{
    pos2, vec2, Align2, Color32, FontId, Id, Layout, Pos2, Rect, Response, Sense, Shape, Stroke,
    Ui, UiBuilder,
};
use gitloom_core::i18n::tr;

use crate::ui::{
    icons::{self, Icon},
    theme,
};

pub fn pal() -> theme::Palette {
    theme::current()
}

/// Height of a list row.
pub const ROW: f32 = 22.0;

pub fn font() -> FontId {
    FontId::proportional(13.0)
}

pub fn small() -> FontId {
    FontId::proportional(11.5)
}

pub fn bold() -> FontId {
    FontId::new(13.0, egui::FontFamily::Name("Bold".into()))
}

pub fn heading() -> FontId {
    FontId::new(20.0, egui::FontFamily::Name("Bold".into()))
}

pub fn mono() -> FontId {
    FontId::monospace(13.0)
}

pub fn mono_small() -> FontId {
    FontId::monospace(12.0)
}

pub fn text_w(p: &egui::Painter, s: &str, font: FontId) -> f32 {
    p.layout_no_wrap(s.to_owned(), font, Color32::PLACEHOLDER)
        .size()
        .x
}

/// Draws one line of text, vertically centered on `pos.y`.
pub fn text(
    p: &egui::Painter,
    pos: Pos2,
    align: Align2,
    s: &str,
    font: FontId,
    color: Color32,
) -> f32 {
    let galley = p.layout_no_wrap(s.to_owned(), font, color);
    let (w, h) = (galley.size().x, galley.size().y);
    let x = match align {
        Align2::LEFT_TOP | Align2::LEFT_CENTER | Align2::LEFT_BOTTOM => pos.x,
        Align2::RIGHT_TOP | Align2::RIGHT_CENTER | Align2::RIGHT_BOTTOM => pos.x - w,
        _ => pos.x - w / 2.0,
    };
    p.galley(pos2(x, pos.y - h / 2.0), galley, color);
    w
}

/// Draws text inside `clip` at `x`, cut off at the right edge of the clip rect.
pub fn row_text(
    p: &egui::Painter,
    clip: Rect,
    x: f32,
    s: &str,
    font: FontId,
    color: Color32,
) -> f32 {
    let p = p.with_clip_rect(clip);
    let galley = p.layout_no_wrap(s.to_owned(), font, color);
    let w = galley.size().x;
    p.galley(
        pos2(x, clip.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    w
}

/// Shortens `s` with an ellipsis so that it fits into `max` pixels.
pub fn elide(p: &egui::Painter, s: &str, font: FontId, max: f32) -> String {
    if max <= 0.0 {
        return String::new();
    }
    if text_w(p, s, font.clone()) <= max {
        return s.to_string();
    }
    let ell = text_w(p, "…", font.clone());
    let chars: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand: String = chars[..mid].iter().collect();
        if text_w(p, &cand, font.clone()) + ell <= max {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}

/// Like `f32::clamp`, but never panics when the bounds cross in a tiny window:
/// the middle of the bounds is used then.
pub fn clampf(v: f32, lo: f32, hi: f32) -> f32 {
    if lo > hi {
        (lo + hi) / 2.0
    } else {
        v.clamp(lo, hi)
    }
}

/// Mixes `b` into `a`: `t = 0.0` gives `a`, `t = 1.0` gives `b`.
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

pub fn line(p: &egui::Painter, from: Pos2, to: Pos2, color: Color32) {
    p.line_segment([from, to], Stroke::new(1.0f32, color));
}

/// Outline drawn just inside the rect.
pub fn outline(p: &egui::Painter, rect: Rect, color: Color32) {
    let (a, b) = (rect.left_top(), rect.right_bottom());
    p.add(Shape::closed_line(
        vec![
            pos2(a.x + 0.5, a.y + 0.5),
            pos2(b.x - 0.5, a.y + 0.5),
            pos2(b.x - 0.5, b.y - 0.5),
            pos2(a.x + 0.5, b.y - 0.5),
        ],
        Stroke::new(1.0f32, color),
    ));
}

pub fn child<R>(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut c = ui.new_child(
        UiBuilder::new()
            .id_salt(ui.next_auto_id())
            .max_rect(rect)
            .layout(layout),
    );
    add(&mut c)
}

pub fn icon_button(ui: &mut Ui, icon: Icon, selected: bool, tip: &str) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    let color = if selected {
        p.accent
    } else if resp.hovered() {
        p.text
    } else {
        p.text_dim
    };
    if resp.hovered() {
        ui.painter().rect_filled(rect, 5.0, p.hover);
    } else if selected {
        ui.painter().rect_filled(rect, 5.0, p.selection);
    }
    icons::draw(ui.painter(), icon, rect.shrink2(vec2(5.0, 4.0)), color);
    resp.on_hover_text(tip.to_string()).clicked()
}

pub fn icon_button_enabled(
    ui: &mut Ui,
    icon: Icon,
    selected: bool,
    enabled: bool,
    tip: &str,
) -> bool {
    if !enabled {
        let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::hover());
        icons::draw(
            ui.painter(),
            icon,
            rect.shrink2(vec2(5.0, 4.0)),
            pal().text_faint,
        );
        let _resp = resp.on_hover_text(tip.to_string());
        return false;
    }
    icon_button(ui, icon, selected, tip)
}

/// An icon button that opens a menu.
pub fn icon_menu(ui: &mut Ui, icon: Icon, tip: &str, add: impl FnOnce(&mut Ui)) {
    let r = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(5.0, 3.0);
            let v = ui.visuals_mut();
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            v.widgets.hovered.bg_stroke = Stroke::NONE;
            v.widgets.hovered.weak_bg_fill = pal().hover;
            ui.menu_button("", |ui| {
                ui.set_min_width(220.0);
                add(ui);
            })
        })
        .inner;
    let rect = r.response.rect;
    icons::draw(
        ui.painter(),
        icon,
        Rect::from_center_size(rect.center(), vec2(16.0, 16.0)),
        if r.response.hovered() {
            pal().text
        } else {
            pal().text_dim
        },
    );
    r.response.on_hover_text(tip.to_string());
}

/// A button with a chevron that opens a menu, like IDEA's "Commit ▾".
pub fn dropdown_button(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let text = format!("{label}      ");
    let r = ui.menu_button(text, |ui| {
        ui.set_min_width(200.0);
        add(ui);
    });
    let rect = r.response.rect;
    icons::draw(
        ui.painter(),
        Icon::ChevronDown,
        Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), vec2(14.0, 14.0)),
        pal().text,
    );
}

/// IDEA's blue default button.
pub fn primary_button(ui: &mut Ui, label: &str) -> bool {
    // Drawn by hand: the fill follows the pointer the way IDEA's default button does.
    let p = pal();
    let font = font();
    let height = ui.fonts(|f| f.row_height(&font)) + ui.spacing().button_padding.y * 2.0;
    let size = vec2(
        text_w(ui.painter(), label, font.clone()) + ui.spacing().button_padding.x * 2.0,
        height,
    );
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.is_pointer_button_down_on() {
        p.accent_pressed
    } else if resp.hovered() {
        p.accent_hover
    } else {
        p.accent
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    text(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        p.on_accent,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub fn danger_button(ui: &mut Ui, label: &str) -> bool {
    let p = pal();
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(p.on_accent);
        ui.add(
            egui::Button::new(label)
                .fill(p.error)
                .stroke(Stroke::NONE)
                .corner_radius(8.0),
        )
    })
    .inner
    .clicked()
}

/// A regular bordered button.
pub fn button(ui: &mut Ui, label: &str) -> bool {
    ui.add(egui::Button::new(label)).clicked()
}

pub fn text_button(ui: &mut Ui, label: &str) -> bool {
    ui.add(egui::Button::new(label).frame(false).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn menu_row(
    ui: &mut Ui,
    label: &str,
    shortcut: &str,
    enabled: bool,
    checked: Option<bool>,
) -> Response {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width().max(40.0), 22.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let active = enabled && (resp.hovered() || resp.has_focus());
    if active {
        ui.painter().rect_filled(rect, 4.0, p.accent);
    }
    let color = if active {
        p.on_accent
    } else if enabled {
        p.text
    } else {
        p.text_faint
    };
    let x = if let Some(c) = checked {
        if c {
            icons::draw(
                ui.painter(),
                Icon::Check,
                Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(14.0, 14.0)),
                color,
            );
        }
        rect.left() + 28.0
    } else {
        rect.left() + 10.0
    };
    row_text(ui.painter(), rect, x, label, font(), color);
    if !shortcut.is_empty() {
        let w = text_w(ui.painter(), shortcut, small());
        row_text(
            ui.painter(),
            rect,
            rect.right() - 10.0 - w,
            shortcut,
            small(),
            if active { p.on_accent } else { p.text_dim },
        );
    }
    resp
}

pub fn menu_item(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    let clicked = menu_row(ui, label, shortcut, enabled, None).clicked();
    if clicked {
        ui.close_menu();
    }
    clicked
}

pub fn menu_check(ui: &mut Ui, label: &str, checked: bool, shortcut: &str) -> bool {
    let clicked = menu_row(ui, label, shortcut, true, Some(checked)).clicked();
    if clicked {
        ui.close_menu();
    }
    clicked
}

/// A checkable menu row with a dim second part, e.g. the path of a repository.
pub fn menu_check_detail(ui: &mut Ui, label: &str, detail: &str, checked: bool) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(40.0), 22.0), Sense::click());
    let active = resp.hovered();
    if active {
        ui.painter().rect_filled(rect, 4.0, p.accent);
    }
    let color = if active { p.on_accent } else { p.text };
    if checked {
        icons::draw(
            ui.painter(),
            Icon::Check,
            Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(14.0, 14.0)),
            color,
        );
    }
    let w = row_text(ui.painter(), rect, rect.left() + 28.0, label, font(), color);
    let room = rect.right() - 8.0 - (rect.left() + 28.0 + w + 10.0);
    if room > 20.0 {
        let detail = elide(ui.painter(), detail, small(), room);
        row_text(
            ui.painter(),
            rect,
            rect.left() + 28.0 + w + 10.0,
            &detail,
            small(),
            if active { p.on_accent } else { p.text_dim },
        );
    }
    let clicked = resp.clicked();
    if clicked {
        ui.close_menu();
    }
    clicked
}

pub fn menu_sep(ui: &mut Ui) {
    ui.add_space(4.0);
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width().max(40.0), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, pal().separator);
    ui.add_space(4.0);
}

pub fn menu_start(ui: &mut Ui) {
    ui.set_min_width(230.0);
}

/// A hand drawn 16px check box, so it fits inside custom rows.
pub fn checkbox(ui: &mut Ui, id: Id, rect: Rect, checked: bool) -> bool {
    let p = pal();
    let resp = ui.interact(rect, id, Sense::click());
    let r = rect.shrink2(vec2(1.5, 1.5));
    if checked {
        ui.painter().rect_filled(r, 3.0, p.accent);
        icons::draw(
            ui.painter(),
            Icon::Check,
            r.shrink2(vec2(3.0, 2.5)),
            p.on_accent,
        );
    } else {
        ui.painter()
            .rect_filled(r, 3.0, if resp.hovered() { p.field_bg } else { p.bg });
        outline(
            ui.painter(),
            r,
            if resp.hovered() { p.accent } else { p.text_dim },
        );
    }
    resp.clicked()
}

/// Collapsible group title such as "Changes (3)".
pub fn section_header(ui: &mut Ui, title: &str, count: Option<usize>, open: &mut bool) -> Response {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, p.hover);
    }
    icons::draw(
        ui.painter(),
        if *open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        },
        Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(14.0, 14.0)),
        p.text_dim,
    );
    let label = match count {
        Some(n) => format!("{} ({})", tr(title), n),
        None => tr(title),
    };
    row_text(
        ui.painter(),
        rect,
        rect.left() + 26.0,
        &label,
        font(),
        p.text,
    );
    if resp.clicked() {
        *open = !*open;
    }
    resp
}

/// A table row that highlights itself when selected or hovered.
pub fn select_row(ui: &mut Ui, height: f32, selected: bool) -> (Rect, Response) {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 0.0, p.selection);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, p.hover);
    }
    (rect, resp)
}

/// A plain group title without a chevron, e.g. "Changes (3)".
pub fn section_header_label(ui: &mut Ui, title: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    row_text(
        ui.painter(),
        rect,
        rect.left() + 4.0,
        title,
        font(),
        pal().text,
    );
}

/// Search field with a magnifier and a clear button.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    let p = pal();
    let r = ui.add(
        egui::TextEdit::singleline(text)
            .desired_width(ui.available_width())
            .hint_text(hint.to_string())
            .margin(egui::Margin::symmetric(24, 3))
            .frame(true),
    );
    icons::draw(
        ui.painter(),
        Icon::Search,
        Rect::from_center_size(
            pos2(r.rect.left() + 12.0, r.rect.center().y),
            vec2(14.0, 14.0),
        ),
        p.text_dim,
    );
    if !text.is_empty() {
        let clear = Rect::from_center_size(
            pos2(r.rect.right() - 12.0, r.rect.center().y),
            vec2(16.0, 16.0),
        );
        if ui
            .interact(clear, r.id.with("clear"), Sense::click())
            .on_hover_text(tr("Clear"))
            .clicked()
        {
            text.clear();
            r.request_focus();
        }
        icons::draw(
            ui.painter(),
            Icon::Close,
            clear.shrink2(vec2(4.5, 4.5)),
            p.text_dim,
        );
    }
    r
}

/// Splitter handle. Returns the drag distance along its axis.
pub fn drag_handle(ui: &mut Ui, id: Id, rect: Rect, horizontal: bool) -> f32 {
    let resp = ui.interact(rect, id, Sense::drag());
    let delta = if resp.dragged() {
        let d = ui.input(|i| i.pointer.delta());
        if horizontal {
            d.x
        } else {
            d.y
        }
    } else {
        0.0
    };
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(if horizontal {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        });
        let bar = if horizontal {
            Rect::from_center_size(rect.center(), vec2(2.0, rect.height()))
        } else {
            Rect::from_center_size(rect.center(), vec2(rect.width(), 2.0))
        };
        ui.painter().rect_filled(bar, 0.0, pal().accent);
    }
    delta
}

pub fn empty_hint(ui: &mut Ui, rect: Rect, s: &str) {
    let p = pal();
    text(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        s,
        font(),
        p.text_faint,
    );
}

/// Small colored label, e.g. a branch or tag name.
pub fn chip(ui: &mut Ui, s: &str, color: Color32) -> Response {
    let _p = pal();
    let w = text_w(ui.painter(), s, font()) + 12.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click());
    ui.painter()
        .rect_filled(rect, 9.0, color.gamma_multiply(0.18));
    text(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        s,
        font(),
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn dim_label(ui: &mut Ui, s: &str) {
    ui.add(egui::Label::new(
        egui::RichText::new(s).color(pal().text_dim).font(font()),
    ));
}

/// Column of a table: a fixed width, or the remaining space when `width` is negative.
#[derive(Clone, Copy)]
pub struct Col {
    pub title: &'static str,
    pub width: f32,
}

pub const FLEX: f32 = -1.0;

pub fn col_rects(cols: &[Col], rect: Rect) -> Vec<Rect> {
    let fixed: f32 = cols.iter().map(|c| c.width.max(0.0)).sum();
    let flex = cols.iter().filter(|c| c.width < 0.0).count().max(1) as f32;
    // When the available width is smaller than the fixed columns (narrow window),
    // scale every column down proportionally so headers never spill past the frame.
    let min_flex = 40.0 * flex;
    let scale = if rect.width() < fixed + min_flex && fixed > 0.0 {
        (rect.width() / (fixed + min_flex)).min(1.0)
    } else {
        1.0
    };
    let mut x = rect.left();
    cols.iter()
        .map(|c| {
            let w = if c.width < 0.0 {
                ((rect.width() - fixed * scale) / flex).max(40.0 * scale)
            } else {
                c.width * scale
            };
            let r = Rect::from_min_max(pos2(x, rect.top()), pos2(x + w, rect.bottom()));
            x += w;
            r
        })
        .collect()
}

/// Table header row. Returns the rect of every column.
pub fn table_header(ui: &mut Ui, cols: &[Col]) -> Vec<Rect> {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    // Clip every header cell to the allocated row so it cannot spill past the parent
    // window frame when the child UI's available width exceeds its clip rect.
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 0.0, p.panel);
    let cells = col_rects(cols, rect);
    for (c, cell) in cols.iter().zip(cells.iter()) {
        row_text(
            &painter,
            *cell,
            cell.left() + 8.0,
            &tr(c.title),
            font(),
            p.text_dim,
        );
        line(&painter, cell.right_top(), cell.right_bottom(), p.separator);
    }
    line(
        &painter,
        rect.left_bottom(),
        rect.right_bottom(),
        p.separator,
    );
    cells
}

/// One of a few mutually exclusive flat buttons, e.g. "All | Current branch".
pub fn segmented(ui: &mut Ui, options: &[(&str, bool)], id_salt: &str) -> Option<usize> {
    let mut hit = None;
    let mut i = 0;
    for (label, active) in options {
        let id = ui.id().with(id_salt).with(i);
        let w = text_w(ui.painter(), label, font()) + 20.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
        let resp = ui.interact(rect, id, Sense::click());
        let p = pal();
        if *active {
            ui.painter().rect_filled(rect, 11.0, p.selection);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 11.0, p.hover);
        }
        text(
            ui.painter(),
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font(),
            if *active { p.text } else { p.text_dim },
        );
        if resp.clicked() {
            hit = Some(i);
        }
        i += 1;
    }
    hit
}

pub fn wrap_label(ui: &mut Ui, s: &str, color: Color32) {
    ui.add(
        egui::Label::new(egui::RichText::new(s).color(color).font(font()))
            .wrap_mode(egui::TextWrapMode::Wrap),
    );
}
