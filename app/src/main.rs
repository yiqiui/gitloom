#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! GitLoom: a Git client with the look and feel of IntelliJ IDEA's Git tool window.

mod actions;
mod app;
mod ui;
mod watcher;

fn main() -> eframe::Result {
    let settings = gitloom_core::settings::Settings::load();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([960.0, 640.0])
            .with_title("GitLoom")
            .with_icon(std::sync::Arc::new(ui::icons::app_icon(64))),
        ..Default::default()
    };
    eframe::run_native(
        "GitLoom",
        options,
        Box::new(|cc| Ok(Box::new(app::GitLoomApp::new(cc, settings, args)))),
    )
}
