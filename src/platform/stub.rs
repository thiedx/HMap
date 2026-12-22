use crate::detector::CapturedFrame;
use crate::model::KeyCode;

pub fn primary_monitor_size() -> (f32, f32) {
    (1600.0, 900.0)
}

pub fn is_key_down(_key: KeyCode) -> bool {
    false
}

pub fn is_escape_down() -> bool {
    false
}

pub fn apply_window_passthrough(_window_title: &str, _passthrough: bool) {}

pub fn maintain_overlay_window(_window_title: &str, _passthrough: bool, _force_topmost: bool) {}

pub fn capture_screen_region(_x: i32, _y: i32, _width: i32, _height: i32) -> Option<CapturedFrame> {
    None
}
