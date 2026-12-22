use egui::{Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

/// The four playable maps in Hunt: Showdown 1896.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapId {
    StillwaterBayou,
    LawsonDelta,
    #[serde(rename = "desalle", alias = "de_salle")]
    DeSalle,
    MammonsGulch,
}

impl MapId {
    pub const ALL: [MapId; 4] = [
        MapId::StillwaterBayou,
        MapId::LawsonDelta,
        MapId::DeSalle,
        MapId::MammonsGulch,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            MapId::StillwaterBayou => "stillwater_bayou",
            MapId::LawsonDelta => "lawson_delta",
            MapId::DeSalle => "desalle",
            MapId::MammonsGulch => "mammons_gulch",
        }
    }

    pub fn name_en(self) -> &'static str {
        match self {
            MapId::StillwaterBayou => "Stillwater Bayou",
            MapId::LawsonDelta => "Lawson Delta",
            MapId::DeSalle => "DeSalle",
            MapId::MammonsGulch => "Mammon's Gulch",
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            MapId::StillwaterBayou => "静水河口",
            MapId::LawsonDelta => "劳森三角洲",
            MapId::DeSalle => "德萨尔",
            MapId::MammonsGulch => "玛门峡谷",
        }
    }

    pub fn hotkey_label(self) -> &'static str {
        match self {
            MapId::StillwaterBayou => "F1",
            MapId::LawsonDelta => "F2",
            MapId::DeSalle => "F3",
            MapId::MammonsGulch => "F4",
        }
    }

    pub fn display_name(self) -> String {
        format!("{} ({})", self.name_zh(), self.name_en())
    }
}

/// Supported fixed point-of-interest categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerKind {
    Spawn,
    Workbench,
    CashRegister,
    Watchtower,
    Cache,
}

impl MarkerKind {
    pub const ALL: [MarkerKind; 5] = [
        MarkerKind::Spawn,
        MarkerKind::Workbench,
        MarkerKind::CashRegister,
        MarkerKind::Watchtower,
        MarkerKind::Cache,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            MarkerKind::Spawn => "玩家出生点",
            MarkerKind::Workbench => "工作台 / 蓝图 / 枪油",
            MarkerKind::CashRegister => "收银机 / 金收银机",
            MarkerKind::Watchtower => "瞭望塔 / 狩猎塔",
            MarkerKind::Cache => "补给点 / 密闭点位",
        }
    }

    pub fn short_label_zh(self) -> &'static str {
        match self {
            MarkerKind::Spawn => "出生点",
            MarkerKind::Workbench => "工作台",
            MarkerKind::CashRegister => "收银机",
            MarkerKind::Watchtower => "瞭望塔",
            MarkerKind::Cache => "补给/密闭",
        }
    }
}

/// A single POI marker using normalized map coordinates in [0.0, 1.0].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    #[serde(default)]
    pub id: String,
    pub kind: MarkerKind,
    /// Horizontal normalized position on the map (0.0 = west edge, 1.0 = east edge).
    pub x: f32,
    /// Vertical normalized position on the map (0.0 = north edge, 1.0 = south edge).
    pub y: f32,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub compound: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Optional highlight flag (e.g., Golden Cash Register candidate, Arsenal, or high-density spawn).
    #[serde(default)]
    pub priority: bool,
}

/// Named compound location on a map, useful as an alignment reference grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compound {
    pub name: String,
    #[serde(default)]
    pub name_zh: String,
    pub x: f32,
    pub y: f32,
}

/// Downsampled RGB fingerprint of the in-game map area for lightweight auto-detection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapFingerprint {
    #[serde(default)]
    pub label: String,
    pub grid_size: usize,
    pub rgb: Vec<u8>,
}

/// Complete map dataset stored in `data/maps/<slug>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapData {
    pub id: MapId,
    pub name: String,
    #[serde(default)]
    pub name_zh: String,
    #[serde(default = "default_map_version")]
    pub version: u32,
    #[serde(default)]
    pub compounds: Vec<Compound>,
    #[serde(default)]
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub fingerprints: Vec<MapFingerprint>,
}

fn default_map_version() -> u32 {
    1
}

/// Normalized rectangle on screen where the in-game Tab map appears.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MapRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for MapRect {
    fn default() -> Self {
        Self::preset_16_9()
    }
}

impl MapRect {
    /// Approximate Hunt: Showdown 1896 Tab map bounds on a standard 16:9 screen.
    pub fn preset_16_9() -> Self {
        let height = 0.82;
        let width = height * (9.0 / 16.0);
        Self {
            x: (1.0 - width) * 0.5,
            y: (1.0 - height) * 0.5,
            width,
            height,
        }
    }

    /// Approximate Hunt: Showdown 1896 Tab map bounds on a 16:10 screen.
    pub fn preset_16_10() -> Self {
        let height = 0.82;
        let width = height * (10.0 / 16.0);
        Self {
            x: (1.0 - width) * 0.5,
            y: (1.0 - height) * 0.5,
            width,
            height,
        }
    }

    /// Approximate Hunt: Showdown 1896 Tab map bounds on a 21:9 ultrawide screen.
    pub fn preset_21_9() -> Self {
        let height = 0.82;
        let width = height * (9.0 / 21.0);
        Self {
            x: (1.0 - width) * 0.5,
            y: (1.0 - height) * 0.5,
            width,
            height,
        }
    }

    pub fn to_screen_rect(self, screen_size: Vec2) -> Rect {
        let min = Pos2::new(self.x * screen_size.x, self.y * screen_size.y);
        let size = Vec2::new(self.width * screen_size.x, self.height * screen_size.y);
        Rect::from_min_size(min, size)
    }

    pub fn from_screen_rect(rect: Rect, screen_size: Vec2) -> Self {
        let sw = screen_size.x.max(1.0);
        let sh = screen_size.y.max(1.0);
        let mut mr = Self {
            x: rect.min.x / sw,
            y: rect.min.y / sh,
            width: rect.width() / sw,
            height: rect.height() / sh,
        };
        mr.clamp();
        mr
    }

    pub fn norm_to_screen(self, nx: f32, ny: f32, screen_size: Vec2) -> Pos2 {
        let rect = self.to_screen_rect(screen_size);
        Pos2::new(
            rect.min.x + nx.clamp(0.0, 1.0) * rect.width(),
            rect.min.y + ny.clamp(0.0, 1.0) * rect.height(),
        )
    }

    pub fn screen_to_norm(self, pos: Pos2, screen_size: Vec2) -> (f32, f32) {
        let rect = self.to_screen_rect(screen_size);
        let nx = ((pos.x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let ny = ((pos.y - rect.min.y) / rect.height().max(1.0)).clamp(0.0, 1.0);
        (nx, ny)
    }

    pub fn clamp(&mut self) {
        self.width = self.width.clamp(0.10, 1.0);
        self.height = self.height.clamp(0.10, 1.0);
        self.x = self.x.clamp(0.0, (1.0 - self.width).max(0.0));
        self.y = self.y.clamp(0.0, (1.0 - self.height).max(0.0));
    }

    /// Adjust width to match height in physical pixels so the map box remains a strict 1:1 square.
    pub fn enforce_square(&mut self, screen_size: Vec2) {
        if screen_size.x > 0.0 && screen_size.y > 0.0 {
            let side_px = (self.height * screen_size.y).min(screen_size.x);
            self.width = (side_px / screen_size.x).clamp(0.10, 1.0);
            self.height = (side_px / screen_size.y).clamp(0.10, 1.0);
            self.clamp();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerMode {
    HoldTab,
    ToggleTab,
}

impl Default for TriggerMode {
    fn default() -> Self {
        TriggerMode::HoldTab
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilterConfig {
    pub spawn: bool,
    pub workbench: bool,
    pub cash_register: bool,
    pub watchtower: bool,
    pub cache: bool,
    pub show_labels: bool,
    pub show_compounds: bool,
    pub show_hud_badge: bool,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            spawn: true,
            workbench: true,
            cash_register: true,
            watchtower: true,
            cache: true,
            show_labels: false,
            show_compounds: false,
            show_hud_badge: true,
        }
    }
}

impl FilterConfig {
    pub fn is_visible(&self, kind: MarkerKind) -> bool {
        match kind {
            MarkerKind::Spawn => self.spawn,
            MarkerKind::Workbench => self.workbench,
            MarkerKind::CashRegister => self.cash_register,
            MarkerKind::Watchtower => self.watchtower,
            MarkerKind::Cache => self.cache,
        }
    }

    pub fn set_visible(&mut self, kind: MarkerKind, visible: bool) {
        match kind {
            MarkerKind::Spawn => self.spawn = visible,
            MarkerKind::Workbench => self.workbench = visible,
            MarkerKind::CashRegister => self.cash_register = visible,
            MarkerKind::Watchtower => self.watchtower = visible,
            MarkerKind::Cache => self.cache = visible,
        }
    }

    pub fn visible_count(&self) -> usize {
        MarkerKind::ALL
            .iter()
            .filter(|&&k| self.is_visible(k))
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoDetectConfig {
    pub enabled: bool,
    /// Delay after Tab is pressed before capturing the map region (lets fade-in complete).
    pub delay_ms: u64,
    /// Minimum normalized cross-correlation score in [0.0, 1.0] to accept an auto-switch.
    pub min_confidence: f32,
    /// Minimum milliseconds between automatic recognition runs.
    pub cooldown_ms: u64,
}

impl Default for AutoDetectConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            delay_ms: 140,
            min_confidence: 0.78,
            cooldown_ms: 1500,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub active_map: MapId,
    pub trigger_mode: TriggerMode,
    pub map_rect: MapRect,
    pub lock_square: bool,
    pub icon_scale: f32,
    pub opacity: f32,
    pub filters: FilterConfig,
    pub auto_detect: AutoDetectConfig,
    pub custom_background_dir: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_map: MapId::StillwaterBayou,
            trigger_mode: TriggerMode::HoldTab,
            map_rect: MapRect::default(),
            lock_square: true,
            icon_scale: 1.0,
            opacity: 0.92,
            filters: FilterConfig::default(),
            auto_detect: AutoDetectConfig::default(),
            custom_background_dir: "data/backgrounds".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_rect_roundtrip() {
        let screen = Vec2::new(1920.0, 1080.0);
        let rect = MapRect::preset_16_9();
        let pos = rect.norm_to_screen(0.25, 0.75, screen);
        let (nx, ny) = rect.screen_to_norm(pos, screen);
        assert!((nx - 0.25).abs() < 1e-4);
        assert!((ny - 0.75).abs() < 1e-4);
    }

    #[test]
    fn test_map_rect_square_enforcement() {
        let screen = Vec2::new(2560.0, 1440.0);
        let mut rect = MapRect {
            x: 0.2,
            y: 0.1,
            width: 0.6,
            height: 0.8,
        };
        rect.enforce_square(screen);
        let px_rect = rect.to_screen_rect(screen);
        assert!((px_rect.width() - px_rect.height()).abs() < 1.0);
    }

    #[test]
    fn test_filter_toggle() {
        let mut f = FilterConfig::default();
        assert_eq!(f.visible_count(), 5);
        f.set_visible(MarkerKind::CashRegister, false);
        assert!(!f.is_visible(MarkerKind::CashRegister));
        assert_eq!(f.visible_count(), 4);
    }
}
