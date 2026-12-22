#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

use hmap::app::{HMapApp, WINDOW_TITLE};
use hmap::platform;

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let start_in_editor = std::env::args().any(|a| a == "--editor" || a == "-e");
    let (screen_w, screen_h) = platform::primary_monitor_size();

    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_decorations(!platform::is_windows_native())
        .with_transparent(true)
        .with_always_on_top()
        .with_position([0.0, 0.0])
        .with_inner_size([screen_w, screen_h])
        .with_mouse_passthrough(platform::is_windows_native() && !start_in_editor);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(HMapApp::new(cc, start_in_editor)))),
    )
}
