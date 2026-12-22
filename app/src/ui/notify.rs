//! IDEA style event log: stack of notifications in the bottom right corner with an optional action.

use crate::app::{GitLoomApp, Notice};
use crate::ui::{
    icons::{self, Icon},
    widgets::{self, pal},
};
use egui::{pos2, vec2, Align, Align2, Layout, Order, Sense};

const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 60.0;

pub fn show(app: &mut GitLoomApp, ctx: &egui::Context) {
    let notes: Vec<(Notice, String, Option<String>)> = app
        .notifications
        .iter()
        .map(|n| {
            (
                n.kind,
                n.text.clone(),
                n.action.as_ref().map(|(l, _)| l.clone()),
            )
        })
        .collect();
    if notes.is_empty() {
        return;
    }
    let p = pal();
    let anchor = ctx.screen_rect().right_bottom() - vec2(14.0, 34.0);
    let mut clicked: Option<usize> = None;
    let mut dismissed: Option<usize> = None;
    egui::Area::new(egui::Id::new("notifications"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for (i, (kind, text, action)) in notes.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(vec2(WIDTH, HEIGHT), Sense::click());
                    ui.painter().rect_filled(
                        rect.expand2(vec2(2.0, 3.0)),
                        8.0,
                        egui::Color32::from_black_alpha(if p.dark { 90 } else { 40 }),
                    );
                    ui.painter().rect_filled(rect, 8.0, p.panel);
                    widgets::outline(ui.painter(), rect, p.border);
                    let (color, icon) = match kind {
                        Notice::Info => (p.accent, Icon::Info),
                        Notice::Success => (p.success, Icon::Check),
                        Notice::Warning => (p.warning, Icon::Warning),
                        Notice::Error => (p.error, Icon::Error),
                    };
                    ui.painter().rect_filled(
                        egui::Rect::from_min_max(
                            rect.left_top() + vec2(0.0, 8.0),
                            pos2(rect.left() + 4.0, rect.bottom() - 8.0),
                        ),
                        2.0,
                        color,
                    );
                    icons::draw(
                        ui.painter(),
                        icon,
                        egui::Rect::from_center_size(
                            pos2(rect.left() + 24.0, rect.top() + 22.0),
                            vec2(18.0, 18.0),
                        ),
                        color,
                    );
                    let close = egui::Rect::from_center_size(
                        pos2(rect.right() - 13.0, rect.top() + 13.0),
                        vec2(16.0, 16.0),
                    );
                    let close_resp =
                        ui.interact(close, egui::Id::new(("note_close", i)), Sense::click());
                    icons::draw(
                        ui.painter(),
                        Icon::Close,
                        close.shrink2(vec2(5.0, 5.0)),
                        if close_resp.hovered() {
                            p.text
                        } else {
                            p.text_dim
                        },
                    );
                    let text_rect = egui::Rect::from_min_max(
                        pos2(rect.left() + 42.0, rect.top() + 4.0),
                        pos2(close.left() - 6.0, rect.top() + 40.0),
                    );
                    let lines: Vec<&str> = text.lines().collect();
                    // row_text centers on the clip rect, so give each line its own slice
                    // instead of reusing the same rect (which would overlap the lines).
                    let line_h = text_rect.height() / 2.0;
                    for (k, l) in lines.iter().take(2).enumerate() {
                        let clip = egui::Rect::from_min_max(
                            pos2(text_rect.left(), text_rect.top() + k as f32 * line_h),
                            pos2(text_rect.right(), text_rect.top() + (k + 1) as f32 * line_h),
                        );
                        let label = if k == 1 && lines.len() > 2 {
                            format!("… {}", l)
                        } else {
                            (*l).to_string()
                        };
                        widgets::row_text(
                            ui.painter(),
                            clip,
                            clip.left(),
                            &widgets::elide(ui.painter(), &label, widgets::font(), clip.width()),
                            widgets::font(),
                            p.text,
                        );
                    }
                    if let Some(label) = action {
                        let resp_link = ui.interact(
                            egui::Rect::from_min_size(
                                pos2(rect.left() + 42.0, rect.bottom() - 24.0),
                                vec2(120.0, 20.0),
                            ),
                            egui::Id::new(("note_action", i)),
                            Sense::click(),
                        );
                        widgets::text(
                            ui.painter(),
                            pos2(rect.left() + 42.0, rect.bottom() - 14.0),
                            Align2::LEFT_CENTER,
                            label,
                            widgets::font(),
                            p.accent,
                        );
                        if resp_link.clicked() {
                            clicked = Some(i);
                        }
                        resp_link.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                    let _resp = resp.on_hover_text(text.clone());
                    if close_resp.clicked() {
                        dismissed = Some(i);
                    }
                }
            });
        });
    if let Some(i) = dismissed {
        app.notifications.remove(i);
        return;
    }
    if let Some(i) = clicked {
        if let Some((_, action)) = app.notifications.remove(i).action {
            action(app);
        }
    }
}
