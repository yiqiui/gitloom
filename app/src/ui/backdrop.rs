//! Optional background image behind the main window, like IDEA / VS Code / motty.
//! Loads lazily from a user-picked file and caches the decoded texture; no bundled assets.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions};

struct Cache {
    path: Option<String>,
    texture: Option<TextureHandle>,
}

static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();

fn cache() -> &'static Mutex<Cache> {
    CACHE.get_or_init(|| {
        Mutex::new(Cache {
            path: None,
            texture: None,
        })
    })
}

/// Loads the configured background image if it changed, and paints it behind the UI
/// with the configured opacity so text stays legible.
pub fn paint(ctx: &Context, path: Option<&str>, opacity: f32) {
    let Some(path) = path.filter(|p| !p.trim().is_empty()) else {
        return;
    };
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    if c.path.as_deref() != Some(path) {
        c.texture = None;
        if let Ok(bytes) = std::fs::read(PathBuf::from(path)) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                c.path = Some(path.to_string());
                let img = img.to_rgba8();
                let (w, h) = (img.width() as usize, img.height() as usize);
                let color = ColorImage::from_rgba_unmultiplied([w, h], img.as_raw());
                c.texture = Some(ctx.load_texture(
                    "gitloom_background",
                    color,
                    TextureOptions::LINEAR,
                ));
            }
        }
    }
    let Some(texture) = c.texture.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("gitloom_background_layer"))
        .order(egui::Order::Background)
        .interactable(false)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.painter().image(
                texture.id(),
                Rect::from_min_size(screen.min, screen.size()),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0) as u8),
            );
        });
}
