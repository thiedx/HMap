use std::collections::HashMap;

use crate::detector::CapturedFrame;
use crate::model::{HotkeyAction, HotkeyConfig, KeyCode};

#[cfg(windows)]
mod windows;
#[cfg(not(windows))]
mod stub;

#[cfg(windows)]
use windows as imp;
#[cfg(not(windows))]
use stub as imp;

/// Edge-detected hotkey events for all customizable actions in `HotkeyConfig`.
#[derive(Debug, Default, Clone, Copy)]
pub struct HotkeyEvents {
    pub show_overlay_down: bool,
    pub show_overlay_pressed: bool,
    pub show_overlay_released: bool,
    pub map_stillwater_pressed: bool,
    pub map_lawson_pressed: bool,
    pub map_desalle_pressed: bool,
    pub map_mammons_pressed: bool,
    pub toggle_control_panel_pressed: bool,
    pub lock_overlay_pressed: bool,
    pub exit_app_pressed: bool,
    pub toggle_armory_pressed: bool,
    pub toggle_hunting_tower_pressed: bool,
    pub toggle_watchtower_pressed: bool,
    pub toggle_workbench_pressed: bool,
    pub toggle_cash_register_pressed: bool,
    pub toggle_christmas_box_pressed: bool,
}

#[derive(Debug, Default)]
pub struct HotkeyTracker {
    prev_down: HashMap<KeyCode, bool>,
}

impl HotkeyTracker {
    /// Reset tracked key edges (e.g. right after finishing hotkey recording so the newly
    /// recorded key does not immediately trigger its action on the same keypress).
    pub fn sync_without_firing<F>(&mut self, config: &HotkeyConfig, mut is_down: F)
    where
        F: FnMut(KeyCode) -> bool,
    {
        for action in HotkeyAction::ALL {
            let key = config.get(action);
            self.prev_down.insert(key, is_down(key));
        }
    }

    pub fn update<F>(&mut self, config: &HotkeyConfig, mut is_down: F) -> HotkeyEvents
    where
        F: FnMut(KeyCode) -> bool,
    {
        // Sample each distinct bound key once per frame.
        let mut current = HashMap::new();
        for action in HotkeyAction::ALL {
            let key = config.get(action);
            current.entry(key).or_insert_with(|| is_down(key));
        }

        let is_pressed = |key: KeyCode, prev: &HashMap<KeyCode, bool>| -> bool {
            let now = *current.get(&key).unwrap_or(&false);
            let was = *prev.get(&key).unwrap_or(&false);
            now && !was
        };

        let ov_key = config.show_overlay;
        let ov_now = *current.get(&ov_key).unwrap_or(&false);
        let ov_was = *self.prev_down.get(&ov_key).unwrap_or(&false);

        let events = HotkeyEvents {
            show_overlay_down: ov_now,
            show_overlay_pressed: ov_now && !ov_was,
            show_overlay_released: !ov_now && ov_was,
            map_stillwater_pressed: is_pressed(config.map_stillwater, &self.prev_down),
            map_lawson_pressed: is_pressed(config.map_lawson, &self.prev_down),
            map_desalle_pressed: is_pressed(config.map_desalle, &self.prev_down),
            map_mammons_pressed: is_pressed(config.map_mammons, &self.prev_down),
            toggle_control_panel_pressed: is_pressed(config.toggle_control_panel, &self.prev_down),
            lock_overlay_pressed: is_pressed(config.lock_overlay, &self.prev_down),
            exit_app_pressed: is_pressed(config.exit_app, &self.prev_down),
            toggle_armory_pressed: is_pressed(config.toggle_armory, &self.prev_down),
            toggle_hunting_tower_pressed: is_pressed(config.toggle_hunting_tower, &self.prev_down),
            toggle_watchtower_pressed: is_pressed(config.toggle_watchtower, &self.prev_down),
            toggle_workbench_pressed: is_pressed(config.toggle_workbench, &self.prev_down),
            toggle_cash_register_pressed: is_pressed(config.toggle_cash_register, &self.prev_down),
            toggle_christmas_box_pressed: is_pressed(config.toggle_christmas_box, &self.prev_down),
        };

        for (k, v) in current {
            self.prev_down.insert(k, v);
        }

        events
    }
}

pub fn primary_monitor_size() -> (f32, f32) {
    imp::primary_monitor_size()
}

pub fn is_key_down(key: KeyCode) -> bool {
    imp::is_key_down(key)
}

pub fn is_escape_down() -> bool {
    imp::is_escape_down()
}

/// Scan all bindable keys and return the first currently pressed key (for hotkey recording).
pub fn first_pressed_key() -> Option<KeyCode> {
    KeyCode::ALL.iter().copied().find(|&k| imp::is_key_down(k))
}

pub fn apply_window_passthrough(window_title: &str, passthrough: bool) {
    imp::apply_window_passthrough(window_title, passthrough)
}

pub fn maintain_overlay_window(window_title: &str, passthrough: bool, force_topmost: bool) {
    imp::maintain_overlay_window(window_title, passthrough, force_topmost)
}

pub fn capture_screen_region(x: i32, y: i32, width: i32, height: i32) -> Option<CapturedFrame> {
    imp::capture_screen_region(x, y, width, height)
}

pub fn is_windows_native() -> bool {
    cfg!(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_poi_toggle_hotkeys_edge_triggered() {
        let cfg = HotkeyConfig::default();
        let mut tracker = HotkeyTracker::default();

        // Frame 1: Numpad1 & Numpad6 pressed -> edge fires once
        let ev1 = tracker.update(&cfg, |k| {
            matches!(k, KeyCode::Numpad1 | KeyCode::Numpad6)
        });
        assert!(ev1.toggle_armory_pressed);
        assert!(ev1.toggle_christmas_box_pressed);
        assert!(!ev1.toggle_hunting_tower_pressed);

        // Frame 2: Still held -> edge does NOT refire
        let ev2 = tracker.update(&cfg, |k| {
            matches!(k, KeyCode::Numpad1 | KeyCode::Numpad6)
        });
        assert!(!ev2.toggle_armory_pressed);
        assert!(!ev2.toggle_christmas_box_pressed);

        // Frame 3: Released
        let _ = tracker.update(&cfg, |_| false);

        // Frame 4: Numpad3 pressed -> watchtower fires
        let ev4 = tracker.update(&cfg, |k| k == KeyCode::Numpad3);
        assert!(ev4.toggle_watchtower_pressed);
        assert!(!ev4.toggle_armory_pressed);
    }
}

