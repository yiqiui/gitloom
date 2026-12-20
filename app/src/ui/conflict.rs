//! IDEA's "Conflicts" dialog: pick conflicted files and take one side or merge them.

use std::collections::HashSet;

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui, UiBuilder};
use gitloom_core::i18n::tr;
use gitloom_core::model::{replace_separator, Side};

use crate::app::GitLoomApp;
use crate::ui::{icons::{self, Icon}, widgets::{self, pal}};

pub fn dialog(app: &mut GitLoomApp, ui: &mut Ui, files: &mut Vec<String>, selected: &mut HashSet<String>, error: &mut Option<String>) -> bool {
    let p = pal();
    let full = ui.max_rect();
    // The frame wraps what the content claims, so claim the area the rows are laid out in.
    ui.set_min_size(full.size().max(vec2(620.0, 360.0)));
    ui.add_space(4.0);
    widgets::wrap_label(
        ui,
        &tr("The following files have conflicts or text problems that prevent a successful merge.\nSelect files and resolve conflicts using one of the actions below."),
        p.text,
    );
    ui.add_space(10.0);
    let mut merge = None;
    let mut resolve: Option<Side> = None;
    let mut both = false;
    ui.horizontal_top(|ui| {
        let list = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width() - 190.0, 260.0));
        let mut c = ui.new_child(UiBuilder::new().id_salt(ui.next_auto_id()).max_rect(list).layout(Layout::top_down(Align::Min)));
        c.set_clip_rect(list);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("conflict_files")
            .show(&mut c, |ui| {
                ui.set_clip_rect(list);
                ui.set_width(list.width());
                ui.painter().rect_filled(list, 0.0, p.field_bg);
                widgets::outline(ui.painter(), list, p.field_border);
                ui.add_space(4.0);
                if files.is_empty() {
                    widgets::dim_label(ui, &tr("There are no conflicts"));
                }
                for f in files.iter() {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, widgets::ROW), Sense::click());
                    let on = selected.contains(f);
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 0.0, p.hover);
                    }
                    let cb = Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(16.0, 16.0));
                    if widgets::checkbox(ui, ui.id().with(("conflict", f.clone())), cb, on) {
                        if on { selected.remove(f); } else { selected.insert(f.clone()); }
                    }
                    icons::draw(ui.painter(), Icon::Warning, Rect::from_center_size(pos2(r.left() + 40.0, r.center().y), vec2(15.0, 15.0)), p.conflict);
                    widgets::row_text(ui.painter(), r, r.left() + 54.0, &replace_separator(f), widgets::font(), if on { p.text } else { p.text_dim });
                    let resp = resp.on_hover_text(replace_separator(f));
                    if resp.clicked() {
                        if on { selected.remove(f); } else { selected.insert(f.clone()); }
                    }
                    if resp.double_clicked() {
                        selected.insert(f.clone());
                        merge = Some(f.clone());
                    }
                }
            });
        let panel = Rect::from_min_size(pos2(list.right() + 14.0, list.top()), vec2(176.0, list.height()));
        let mut a = ui.new_child(
            UiBuilder::new().id_salt(ui.next_auto_id())
                .max_rect(panel.shrink2(vec2(2.0, 0.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        a.spacing_mut().item_spacing.y = 6.0;
        let one = selected.len() == 1;
        let act = |ui: &mut Ui, label: &str, enabled: bool| {
            if enabled {
                ui.add_sized([panel.width() - 4.0, 28.0], egui::Button::new(label)).clicked()
            } else {
                ui.add_sized([panel.width() - 4.0, 28.0], egui::Button::new(label).sense(Sense::hover()));
                false
            }
        };
        if act(&mut a, &tr("Merge..."), one) {
            merge = selected.iter().next().cloned();
        }
        if act(&mut a, &tr("Accept Yours"), !selected.is_empty()) {
            resolve = Some(Side::Ours);
        }
        if act(&mut a, &tr("Accept Theirs"), !selected.is_empty()) {
            resolve = Some(Side::Theirs);
        }
        if act(&mut a, &tr("Accept Both"), !selected.is_empty()) {
            both = true;
        }
        // The list and the buttons are placed by hand; this is what they take in the dialog.
        let _ = ui.allocate_exact_size(vec2(ui.available_width(), list.height()), Sense::hover());
    });
    if let Some(e) = error {
        ui.add_space(8.0);
        widgets::wrap_label(ui, e, p.error);
    }
    ui.add_space(10.0);
    let mut close = false;
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        if widgets::button(ui, &tr("Close")) {
            close = true;
        }
    });
    if both {
        let paths: Vec<String> = selected.iter().cloned().collect();
        app.resolve_both(paths);
    } else if let Some(side) = resolve {
        let paths: Vec<String> = selected.iter().cloned().collect();
        app.resolve(paths, side);
    }
    if let Some(f) = merge {
        match app.can_merge_text(&f) {
            Ok(()) => app.open_merge(&f),
            Err(e) => *error = Some(e),
        }
    }
    close
}
