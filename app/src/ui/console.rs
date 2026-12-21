//! The Console tool window: every git command GitLoom ran and what it printed.

use egui::{Align, Layout, TextWrapMode, Ui, UiBuilder};
use gitloom_core::i18n::tr;

use crate::app::{GitLoomApp, LineKind};
use crate::ui::{
    icons::Icon,
    widgets::{self, pal},
};

pub fn toolbar(app: &mut GitLoomApp, ui: &mut Ui) {
    if widgets::icon_button(
        ui,
        Icon::Split,
        app.console_wrap,
        &tr("Use Soft-Wrap in Console"),
    ) {
        app.console_wrap = !app.console_wrap;
    }
    if widgets::icon_button(ui, Icon::Trash, false, &tr("Clear All")) {
        app.console.clear();
    }
}

pub fn show(app: &mut GitLoomApp, ui: &mut Ui) {
    let p = pal();
    let rect = ui.max_rect();
    let mut c = ui.new_child(
        UiBuilder::new()
            .id_salt(ui.next_auto_id())
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    c.set_clip_rect(rect);
    let lines = app.console.clone();
    let wrap = app.console_wrap;
    if lines.is_empty() {
        widgets::empty_hint(ui, rect, &tr("No commands yet. Git operations will appear here as they run."));
        return;
    }
    let _area = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(&mut c, |ui| {
            ui.set_clip_rect(rect);
            ui.set_width(rect.width());
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 1.0);
            ui.add_space(4.0);
            for (kind, text) in &lines {
                let (color, font) = match kind {
                    LineKind::Cmd => (p.accent, widgets::font()),
                    LineKind::Out => (p.text, widgets::mono()),
                    LineKind::Err => (p.error, widgets::mono()),
                };
                let mut label = egui::RichText::new(text.as_str()).color(color).font(font);
                if !wrap {
                    label = label.monospace();
                }
                let resp = ui.add(egui::Label::new(label).wrap_mode(if wrap {
                    TextWrapMode::Wrap
                } else {
                    TextWrapMode::Extend
                }));
                if resp.double_clicked() {
                    app.copy_text(ui.ctx(), text);
                }
            }
            ui.add_space(8.0);
        });
}
