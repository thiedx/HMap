use crate::detector::CapturedFrame;
use crate::platform::GlobalKeyState;

pub fn primary_monitor_size() -> (f32, f32) {
    (1600.0, 900.0)
}

/// On non-Windows platforms, global OS polling is disabled; the app listens to egui input
/// directly in preview/editor mode so development and UI verification work smoothly.
pub fn poll_global_keys() -> GlobalKeyState {
    GlobalKeyState::default()
}

pub fn apply_window_passthrough(_window_title: &str, _passthrough: bool) {}

pub fn capture_screen_region(_x: i32, _y: i32, _width: i32, _height: i32) -> Option<CapturedFrame> {
    None
}
