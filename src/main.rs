#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

use hmap::app::{HMapApp, WINDOW_TITLE};
use hmap::platform;

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Open the interactive control/calibration panel by default when double-clicked on desktop
    // so users immediately see the UI. Pass `--overlay` or `--silent` to launch directly into
    // click-through hold-Tab game overlay mode.
    let start_in_overlay = std::env::args().any(|a| a == "--overlay" || a == "--silent");
    let start_in_editor = !start_in_overlay;
    let (screen_w, screen_h) = platform::primary_monitor_size();

    // Always initialize with `mouse_passthrough(false)` to avoid the winit/eframe Windows bug
    // (emilk/egui#2537) where enabling WS_EX_LAYERED before the first present makes the window
    // permanently invisible. Passthrough is applied cleanly after the first frames render.
    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_decorations(!platform::is_windows_native())
        .with_resizable(!platform::is_windows_native())
        .with_minimize_button(false)
        .with_maximize_button(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_position([0.0, 0.0])
        .with_inner_size([screen_w, screen_h])
        .with_mouse_passthrough(false);

    let options = eframe::NativeOptions {
        viewport,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(HMapApp::new(cc, start_in_editor)))),
    )
}
