use crate::detector::CapturedFrame;

#[cfg(windows)]
mod windows;
#[cfg(not(windows))]
mod stub;

#[cfg(windows)]
use windows as imp;
#[cfg(not(windows))]
use stub as imp;

/// Snapshot of relevant global hotkey states polled from the OS.
#[derive(Debug, Default, Clone, Copy)]
pub struct GlobalKeyState {
    pub tab: bool,
    pub f1: bool,
    pub f2: bool,
    pub f3: bool,
    pub f4: bool,
    pub f5: bool,
    pub f6: bool,
    pub f7: bool,
    pub f8: bool,
    pub f9: bool,
    pub end: bool,
}

/// Edge-detected hotkey events derived from consecutive GlobalKeyState polls.
#[derive(Debug, Default, Clone, Copy)]
pub struct HotkeyEvents {
    pub tab_down: bool,
    pub tab_pressed: bool,
    pub tab_released: bool,
    pub f1_pressed: bool,
    pub f2_pressed: bool,
    pub f3_pressed: bool,
    pub f4_pressed: bool,
    pub f5_pressed: bool,
    pub f6_pressed: bool,
    pub f7_pressed: bool,
    pub f8_pressed: bool,
    pub f9_pressed: bool,
    pub exit_pressed: bool,
}

#[derive(Debug, Default)]
pub struct HotkeyTracker {
    prev: GlobalKeyState,
}

impl HotkeyTracker {
    pub fn update(&mut self, current: GlobalKeyState) -> HotkeyEvents {
        let events = HotkeyEvents {
            tab_down: current.tab,
            tab_pressed: current.tab && !self.prev.tab,
            tab_released: !current.tab && self.prev.tab,
            f1_pressed: current.f1 && !self.prev.f1,
            f2_pressed: current.f2 && !self.prev.f2,
            f3_pressed: current.f3 && !self.prev.f3,
            f4_pressed: current.f4 && !self.prev.f4,
            f5_pressed: current.f5 && !self.prev.f5,
            f6_pressed: current.f6 && !self.prev.f6,
            f7_pressed: current.f7 && !self.prev.f7,
            f8_pressed: current.f8 && !self.prev.f8,
            f9_pressed: current.f9 && !self.prev.f9,
            exit_pressed: current.end && !self.prev.end,
        };
        self.prev = current;
        events
    }
}

pub fn primary_monitor_size() -> (f32, f32) {
    imp::primary_monitor_size()
}

pub fn poll_global_keys() -> GlobalKeyState {
    imp::poll_global_keys()
}

pub fn apply_window_passthrough(window_title: &str, passthrough: bool) {
    imp::apply_window_passthrough(window_title, passthrough)
}

pub fn capture_screen_region(x: i32, y: i32, width: i32, height: i32) -> Option<CapturedFrame> {
    imp::capture_screen_region(x, y, width, height)
}

pub fn is_windows_native() -> bool {
    cfg!(windows)
}
