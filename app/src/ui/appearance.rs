//! Appearance settings: IDEA-style presets, RGB custom colors and background image.

use egui::Ui;
use gitloom_core::i18n::tr;
use gitloom_core::settings::Lang;

use crate::app::GitLoomApp;
use crate::ui::widgets::{self, pal};

pub fn appearance(app: &mut GitLoomApp, ctx: &egui::Context, ui: &mut Ui) {
    let p = pal();
    let mut ct = app.settings.custom_theme.clone();
    let mut changed = false;

    section(ui, &tr("Theme Presets"), |ui| {
        // 3 cards per row via native columns: never overflows the content width.
        for chunk in crate::ui::theme::PRESETS.chunks(3) {
            ui.columns(chunk.len(), |cols| {
                for (col, (id, label, accent, bg, panel, text, button, border, _dark)) in
                    cols.iter_mut().zip(chunk.iter())
                {
                    let active = ct.preset == *id;
                    // Uniform fixed-size clickable card: allocate an explicit rect with
                    // Sense::click() so hit-testing matches the painted card exactly.
                    let (card_rect, resp) = col.allocate_exact_size(
                        egui::vec2(col.available_width(), 56.0), egui::Sense::click());
                    let painter = col.painter().with_clip_rect(card_rect);
                    painter.rect_filled(card_rect, 8.0, hex_color(bg));
                    painter.rect_stroke(
                        card_rect, 8.0,
                        egui::Stroke::new(
                            if active { 2.0_f32 } else { 1.0_f32 },
                            if active { hex_color(accent) } else { hex_color(border) },
                        ),
                        egui::StrokeKind::Outside,
                    );
                    if resp.hovered() {
                        painter.rect_stroke(card_rect, 8.0,
                            egui::Stroke::new(2.0_f32, hex_color(accent)), egui::StrokeKind::Inside);
                    }
                    // Title + accent dot.
                    let dot = egui::pos2(card_rect.left() + 14.0, card_rect.top() + 16.0);
                    painter.circle_filled(dot, 4.0, hex_color(accent));
                    widgets::text(
                        &painter,
                        egui::pos2(card_rect.left() + 26.0, dot.y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(12.0),
                        hex_color(text),
                    );
                    // Four color swatches, evenly spaced.
                    for (i, c) in [accent, panel, text, border].iter().enumerate() {
                        let sw = egui::Rect::from_min_size(
                            egui::pos2(card_rect.left() + 12.0 + i as f32 * 34.0, card_rect.top() + 32.0),
                            egui::vec2(26.0, 10.0),
                        );
                        painter.rect_filled(sw, 2.0, hex_color(c));
                        painter.rect_stroke(sw, 2.0, egui::Stroke::new(0.5_f32, hex_color(border)), egui::StrokeKind::Inside);
                    }
                    let resp = resp.on_hover_text(*label);
                    if resp.clicked() {
                        ct.preset = (*id).to_string();
                        ct.accent = (*accent).to_string();
                        ct.background = (*bg).to_string();
                        ct.panel = (*panel).to_string();
                        ct.text = (*text).to_string();
                        ct.button = (*button).to_string();
                        ct.border = (*border).to_string();
                        changed = true;
                    }
                }
            });
        }
    });

    section(ui, &tr("Custom Colors (RGB)"), |ui| {
        let labels = [
            tr("Accent:"), tr("Background:"), tr("Panel:"),
            tr("Text:"), tr("Button:"), tr("Border:"),
        ];
        let mut color_rows: Vec<(&str, &mut String)> = labels.iter().map(|s| s.as_str())
            .zip([
                &mut ct.accent, &mut ct.background, &mut ct.panel,
                &mut ct.text, &mut ct.button, &mut ct.border,
            ]).collect();
        for (label, key) in color_rows.iter_mut() {
            ui.horizontal(|ui| {
                ui.add_sized([110.0, 22.0], egui::Label::new(
                    egui::RichText::new(*label).font(widgets::font()).color(p.text_dim)));
                let mut rgba = hex_to_rgb(key).unwrap_or(egui::Color32::DARK_GRAY);
                if egui::color_picker::color_edit_button_srgba(
                    ui, &mut rgba, egui::color_picker::Alpha::OnlyBlend).changed()
                {
                    **key = format!("#{:02X}{:02X}{:02X}", rgba.r(), rgba.g(), rgba.b());
                    ct.preset = "custom".into();
                    changed = true;
                }
                let mut hex = (*key).clone();
                if ui.add(egui::TextEdit::singleline(&mut hex)
                    .desired_width(84.0).font(widgets::mono_small())).changed()
                {
                    **key = hex;
                    ct.preset = "custom".into();
                    changed = true;
                }
            });
        }
    });

    section(ui, &tr("Background Image"), |ui| {
        let mut path = ct.background_image.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 22.0], egui::Label::new(
                egui::RichText::new(tr("Image:")).font(widgets::font()).color(p.text_dim)));
            // Fixed widths so Browse is always visible regardless of available width.
            ui.add_sized([240.0, 24.0], egui::TextEdit::singleline(&mut path)
                .hint_text("PNG / JPG")
                .margin(egui::Margin::symmetric(8, 4)));
            if ui.add_sized([88.0, 24.0], egui::Button::new(tr("Browse..."))).clicked() {
                if let Some(f) = rfd::FileDialog::new()
                    .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                {
                    path = f.display().to_string();
                }
            }
        });
        if path.trim().is_empty() {
            ct.background_image = None;
            changed = true;
        } else if ct.background_image.as_deref() != Some(path.trim()) {
            ct.background_image = Some(path.trim().to_string());
            changed = true;
        }
        row(ui, &tr("Opacity:"), |ui| {
            if ui.add(egui::Slider::new(&mut ct.background_opacity, 0.05..=0.8).show_value(true)).changed() {
                changed = true;
            }
        });
        if ct.background_image.is_some() && ui.button(tr("Remove Image")).clicked() {
            ct.background_image = None;
            changed = true;
        }
    });

    section(ui, &tr("General Settings"), |ui| {
        let mut lang = app.settings.lang;
        row(ui, &tr("Language:"), |ui| {
            let mut chosen: Option<Lang> = None;
            ui.menu_button(lang_label(lang), |ui| {
                ui.set_min_width(160.0);
                for l in [Lang::En, Lang::Zh, Lang::ZhTw, Lang::Ja, Lang::Ko,
                          Lang::Fr, Lang::De, Lang::Ru, Lang::Es, Lang::Pt] {
                    if ui.selectable_label(lang == l, lang_label(l)).clicked() { chosen = Some(l); }
                }
            });
            if let Some(l) = chosen { lang = l; }
        });
        if lang != app.settings.lang {
            app.settings.lang = lang;
            gitloom_core::i18n::set_lang(lang);
            app.save_settings();
        }
        let mut size = app.settings.font_size;
        row(ui, &tr("Font size:"), |ui| {
            if ui.add(egui::Slider::new(&mut size, 10.0..=18.0).suffix(" pt")).changed() {
                app.settings.font_size = size;
                app.apply_theme(ctx);
                app.save_settings();
            }
        });
        let mut side = app.diff.prefs.side_by_side;
        row(ui, &tr("Diff viewer:"), |ui| {
            ui.radio_value(&mut side, true, tr("Side-by-side"));
            ui.radio_value(&mut side, false, tr("Unified"));
        });
        if side != app.diff.prefs.side_by_side {
            app.diff.prefs.side_by_side = side;
            app.save_settings();
        }
        let mut blame = app.diff.prefs.inline_blame;
        row(ui, &tr("Inline blame:"), |ui| {
            ui.checkbox(&mut blame, tr("Show author and time beside code lines"));
        });
        if blame != app.diff.prefs.inline_blame {
            app.diff.prefs.inline_blame = blame;
            app.save_settings();
        }
    });

    if changed {
        app.settings.custom_theme = ct;
        app.apply_theme(ctx);
        app.save_settings();
    }
}

pub fn hex_color(s: &str) -> egui::Color32 {
    hex_to_rgb(s).unwrap_or(egui::Color32::DARK_GRAY)
}

pub fn hex_to_rgb(s: &str) -> Result<egui::Color32, ()> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 { return Err(()); }
    let v = u32::from_str_radix(s, 16).map_err(|_| ())?;
    Ok(egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([110.0, 22.0], egui::Label::new(
            egui::RichText::new(label).font(widgets::font()).color(pal().text_dim)));
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), add);
    });
}

fn section(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    let p = pal();
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).font(widgets::bold()).color(p.text));
    ui.separator();
    body(ui);
    ui.add_space(6.0);
}

fn lang_label(lang: Lang) -> String {
    match lang {
        Lang::En => "English", Lang::Zh => "简体中文", Lang::ZhTw => "繁體中文",
        Lang::Ja => "日本語", Lang::Ko => "한국어", Lang::Fr => "Français",
        Lang::De => "Deutsch", Lang::Ru => "Русский", Lang::Es => "Español",
        Lang::Pt => "Português",
    }.to_string()
}
