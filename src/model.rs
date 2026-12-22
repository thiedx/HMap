use egui::{Color32, Pos2, Rect, Vec2};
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
}

/// All supported Hunt: Showdown 1896 (Update 2.10) fixed POI categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerKind {
    Spawn,
    #[serde(alias = "cache", alias = "arsenal")]
    Armory,
    #[serde(alias = "tower")]
    HuntingTower,
    #[serde(alias = "big_tower", alias = "watch_tower")]
    Watchtower,
    Workbench,
    WildTarget,
    Beetle,
    EasterEgg,
    MeleeWeapon,
    CashRegister,
    #[serde(alias = "xmas_tree", alias = "christmas_gift")]
    ChristmasBox,
}

impl MarkerKind {
    pub const ALL: [MarkerKind; 11] = [
        MarkerKind::Spawn,
        MarkerKind::Armory,
        MarkerKind::HuntingTower,
        MarkerKind::Watchtower,
        MarkerKind::Workbench,
        MarkerKind::WildTarget,
        MarkerKind::Beetle,
        MarkerKind::EasterEgg,
        MarkerKind::MeleeWeapon,
        MarkerKind::CashRegister,
        MarkerKind::ChristmasBox,
    ];

    /// The six active POI categories displayed in the control panel and map overlay.
    pub const DISPLAYED: [MarkerKind; 6] = [
        MarkerKind::Armory,
        MarkerKind::HuntingTower,
        MarkerKind::Watchtower,
        MarkerKind::Workbench,
        MarkerKind::CashRegister,
        MarkerKind::ChristmasBox,
    ];

    pub fn is_displayed(self) -> bool {
        matches!(
            self,
            MarkerKind::Armory
                | MarkerKind::HuntingTower
                | MarkerKind::Watchtower
                | MarkerKind::Workbench
                | MarkerKind::CashRegister
                | MarkerKind::ChristmasBox
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            MarkerKind::Spawn => "出生点",
            MarkerKind::Armory => "军械库",
            MarkerKind::HuntingTower => "猎塔",
            MarkerKind::Watchtower => "瞭望塔",
            MarkerKind::Workbench => "工作台",
            MarkerKind::WildTarget => "野外 Boss",
            MarkerKind::Beetle => "甲虫点",
            MarkerKind::EasterEgg => "彩蛋",
            MarkerKind::MeleeWeapon => "近战武器",
            MarkerKind::CashRegister => "收银机",
            MarkerKind::ChristmasBox => "圣诞箱",
        }
    }

    pub fn default_rgb(self) -> [u8; 3] {
        match self {
            MarkerKind::Spawn => [18, 18, 22],
            MarkerKind::Armory => [124, 138, 152],
            MarkerKind::HuntingTower => [216, 132, 54],
            MarkerKind::Watchtower => [146, 86, 36],
            MarkerKind::Workbench => [44, 168, 232],
            MarkerKind::WildTarget => [194, 34, 34],
            MarkerKind::Beetle => [184, 72, 246],
            MarkerKind::EasterEgg => [46, 188, 78],
            MarkerKind::MeleeWeapon => [234, 58, 92],
            MarkerKind::CashRegister => [246, 198, 28],
            MarkerKind::ChristmasBox => [245, 42, 42],
        }
    }

    pub fn default_visible(self) -> bool {
        matches!(
            self,
            MarkerKind::Armory
                | MarkerKind::HuntingTower
                | MarkerKind::Watchtower
                | MarkerKind::Workbench
                | MarkerKind::CashRegister
                | MarkerKind::ChristmasBox
        )
    }
}

/// Customizable keyboard / mouse button code mapped cleanly to Win32 VK codes and egui keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyCode {
    Tab,
    CapsLock,
    Space,
    Backquote,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    LeftShift,
    RightShift,
    LeftCtrl,
    RightCtrl,
    LeftAlt,
    RightAlt,
    Minus,
    Equals,
    LeftBracket,
    RightBracket,
    Semicolon,
    Comma,
    Period,
    Slash,
    MouseMiddle,
    Mouse4,
    Mouse5,
}

impl KeyCode {
    pub const ALL: &'static [KeyCode] = &[
        KeyCode::Tab,
        KeyCode::CapsLock,
        KeyCode::Space,
        KeyCode::Backquote,
        KeyCode::Insert,
        KeyCode::Delete,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
        KeyCode::A,
        KeyCode::B,
        KeyCode::C,
        KeyCode::D,
        KeyCode::E,
        KeyCode::F,
        KeyCode::G,
        KeyCode::H,
        KeyCode::I,
        KeyCode::J,
        KeyCode::K,
        KeyCode::L,
        KeyCode::M,
        KeyCode::N,
        KeyCode::O,
        KeyCode::P,
        KeyCode::Q,
        KeyCode::R,
        KeyCode::S,
        KeyCode::T,
        KeyCode::U,
        KeyCode::V,
        KeyCode::W,
        KeyCode::X,
        KeyCode::Y,
        KeyCode::Z,
        KeyCode::Num0,
        KeyCode::Num1,
        KeyCode::Num2,
        KeyCode::Num3,
        KeyCode::Num4,
        KeyCode::Num5,
        KeyCode::Num6,
        KeyCode::Num7,
        KeyCode::Num8,
        KeyCode::Num9,
        KeyCode::Numpad0,
        KeyCode::Numpad1,
        KeyCode::Numpad2,
        KeyCode::Numpad3,
        KeyCode::Numpad4,
        KeyCode::Numpad5,
        KeyCode::Numpad6,
        KeyCode::Numpad7,
        KeyCode::Numpad8,
        KeyCode::Numpad9,
        KeyCode::LeftShift,
        KeyCode::RightShift,
        KeyCode::LeftCtrl,
        KeyCode::RightCtrl,
        KeyCode::LeftAlt,
        KeyCode::RightAlt,
        KeyCode::Minus,
        KeyCode::Equals,
        KeyCode::LeftBracket,
        KeyCode::RightBracket,
        KeyCode::Semicolon,
        KeyCode::Comma,
        KeyCode::Period,
        KeyCode::Slash,
        KeyCode::MouseMiddle,
        KeyCode::Mouse4,
        KeyCode::Mouse5,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            KeyCode::Tab => "Tab",
            KeyCode::CapsLock => "CapsLock",
            KeyCode::Space => "Space",
            KeyCode::Backquote => "`",
            KeyCode::Insert => "Insert",
            KeyCode::Delete => "Delete",
            KeyCode::Home => "Home",
            KeyCode::End => "End",
            KeyCode::PageUp => "PageUp",
            KeyCode::PageDown => "PageDown",
            KeyCode::F1 => "F1",
            KeyCode::F2 => "F2",
            KeyCode::F3 => "F3",
            KeyCode::F4 => "F4",
            KeyCode::F5 => "F5",
            KeyCode::F6 => "F6",
            KeyCode::F7 => "F7",
            KeyCode::F8 => "F8",
            KeyCode::F9 => "F9",
            KeyCode::F10 => "F10",
            KeyCode::F11 => "F11",
            KeyCode::F12 => "F12",
            KeyCode::A => "A",
            KeyCode::B => "B",
            KeyCode::C => "C",
            KeyCode::D => "D",
            KeyCode::E => "E",
            KeyCode::F => "F",
            KeyCode::G => "G",
            KeyCode::H => "H",
            KeyCode::I => "I",
            KeyCode::J => "J",
            KeyCode::K => "K",
            KeyCode::L => "L",
            KeyCode::M => "M",
            KeyCode::N => "N",
            KeyCode::O => "O",
            KeyCode::P => "P",
            KeyCode::Q => "Q",
            KeyCode::R => "R",
            KeyCode::S => "S",
            KeyCode::T => "T",
            KeyCode::U => "U",
            KeyCode::V => "V",
            KeyCode::W => "W",
            KeyCode::X => "X",
            KeyCode::Y => "Y",
            KeyCode::Z => "Z",
            KeyCode::Num0 => "0",
            KeyCode::Num1 => "1",
            KeyCode::Num2 => "2",
            KeyCode::Num3 => "3",
            KeyCode::Num4 => "4",
            KeyCode::Num5 => "5",
            KeyCode::Num6 => "6",
            KeyCode::Num7 => "7",
            KeyCode::Num8 => "8",
            KeyCode::Num9 => "9",
            KeyCode::Numpad0 => "Num0",
            KeyCode::Numpad1 => "Num1",
            KeyCode::Numpad2 => "Num2",
            KeyCode::Numpad3 => "Num3",
            KeyCode::Numpad4 => "Num4",
            KeyCode::Numpad5 => "Num5",
            KeyCode::Numpad6 => "Num6",
            KeyCode::Numpad7 => "Num7",
            KeyCode::Numpad8 => "Num8",
            KeyCode::Numpad9 => "Num9",
            KeyCode::LeftShift => "LShift",
            KeyCode::RightShift => "RShift",
            KeyCode::LeftCtrl => "LCtrl",
            KeyCode::RightCtrl => "RCtrl",
            KeyCode::LeftAlt => "LAlt",
            KeyCode::RightAlt => "RAlt",
            KeyCode::Minus => "-",
            KeyCode::Equals => "=",
            KeyCode::LeftBracket => "[",
            KeyCode::RightBracket => "]",
            KeyCode::Semicolon => ";",
            KeyCode::Comma => ",",
            KeyCode::Period => ".",
            KeyCode::Slash => "/",
            KeyCode::MouseMiddle => "鼠标中键",
            KeyCode::Mouse4 => "鼠标侧键1",
            KeyCode::Mouse5 => "鼠标侧键2",
        }
    }

    /// Standard Windows Virtual-Key (VK) code for Win32 GetAsyncKeyState.
    pub fn to_vk(self) -> u16 {
        match self {
            KeyCode::MouseMiddle => 0x04,
            KeyCode::Mouse4 => 0x05,
            KeyCode::Mouse5 => 0x06,
            KeyCode::Tab => 0x09,
            KeyCode::CapsLock => 0x14,
            KeyCode::Space => 0x20,
            KeyCode::PageUp => 0x21,
            KeyCode::PageDown => 0x22,
            KeyCode::End => 0x23,
            KeyCode::Home => 0x24,
            KeyCode::Insert => 0x2D,
            KeyCode::Delete => 0x2E,
            KeyCode::Num0 => 0x30,
            KeyCode::Num1 => 0x31,
            KeyCode::Num2 => 0x32,
            KeyCode::Num3 => 0x33,
            KeyCode::Num4 => 0x34,
            KeyCode::Num5 => 0x35,
            KeyCode::Num6 => 0x36,
            KeyCode::Num7 => 0x37,
            KeyCode::Num8 => 0x38,
            KeyCode::Num9 => 0x39,
            KeyCode::A => 0x41,
            KeyCode::B => 0x42,
            KeyCode::C => 0x43,
            KeyCode::D => 0x44,
            KeyCode::E => 0x45,
            KeyCode::F => 0x46,
            KeyCode::G => 0x47,
            KeyCode::H => 0x48,
            KeyCode::I => 0x49,
            KeyCode::J => 0x4A,
            KeyCode::K => 0x4B,
            KeyCode::L => 0x4C,
            KeyCode::M => 0x4D,
            KeyCode::N => 0x4E,
            KeyCode::O => 0x4F,
            KeyCode::P => 0x50,
            KeyCode::Q => 0x51,
            KeyCode::R => 0x52,
            KeyCode::S => 0x53,
            KeyCode::T => 0x54,
            KeyCode::U => 0x55,
            KeyCode::V => 0x56,
            KeyCode::W => 0x57,
            KeyCode::X => 0x58,
            KeyCode::Y => 0x59,
            KeyCode::Z => 0x5A,
            KeyCode::Numpad0 => 0x60,
            KeyCode::Numpad1 => 0x61,
            KeyCode::Numpad2 => 0x62,
            KeyCode::Numpad3 => 0x63,
            KeyCode::Numpad4 => 0x64,
            KeyCode::Numpad5 => 0x65,
            KeyCode::Numpad6 => 0x66,
            KeyCode::Numpad7 => 0x67,
            KeyCode::Numpad8 => 0x68,
            KeyCode::Numpad9 => 0x69,
            KeyCode::F1 => 0x70,
            KeyCode::F2 => 0x71,
            KeyCode::F3 => 0x72,
            KeyCode::F4 => 0x73,
            KeyCode::F5 => 0x74,
            KeyCode::F6 => 0x75,
            KeyCode::F7 => 0x76,
            KeyCode::F8 => 0x77,
            KeyCode::F9 => 0x78,
            KeyCode::F10 => 0x79,
            KeyCode::F11 => 0x7A,
            KeyCode::F12 => 0x7B,
            KeyCode::LeftShift => 0xA0,
            KeyCode::RightShift => 0xA1,
            KeyCode::LeftCtrl => 0xA2,
            KeyCode::RightCtrl => 0xA3,
            KeyCode::LeftAlt => 0xA4,
            KeyCode::RightAlt => 0xA5,
            KeyCode::Semicolon => 0xBA,
            KeyCode::Equals => 0xBB,
            KeyCode::Comma => 0xBC,
            KeyCode::Minus => 0xBD,
            KeyCode::Period => 0xBE,
            KeyCode::Slash => 0xBF,
            KeyCode::Backquote => 0xC0,
            KeyCode::LeftBracket => 0xDB,
            KeyCode::RightBracket => 0xDD,
        }
    }

    pub fn from_egui_key(key: egui::Key) -> Option<Self> {
        use egui::Key;
        Some(match key {
            Key::Tab => KeyCode::Tab,
            Key::Space => KeyCode::Space,
            Key::Backtick => KeyCode::Backquote,
            Key::Insert => KeyCode::Insert,
            Key::Delete => KeyCode::Delete,
            Key::Home => KeyCode::Home,
            Key::End => KeyCode::End,
            Key::PageUp => KeyCode::PageUp,
            Key::PageDown => KeyCode::PageDown,
            Key::F1 => KeyCode::F1,
            Key::F2 => KeyCode::F2,
            Key::F3 => KeyCode::F3,
            Key::F4 => KeyCode::F4,
            Key::F5 => KeyCode::F5,
            Key::F6 => KeyCode::F6,
            Key::F7 => KeyCode::F7,
            Key::F8 => KeyCode::F8,
            Key::F9 => KeyCode::F9,
            Key::F10 => KeyCode::F10,
            Key::F11 => KeyCode::F11,
            Key::F12 => KeyCode::F12,
            Key::A => KeyCode::A,
            Key::B => KeyCode::B,
            Key::C => KeyCode::C,
            Key::D => KeyCode::D,
            Key::E => KeyCode::E,
            Key::F => KeyCode::F,
            Key::G => KeyCode::G,
            Key::H => KeyCode::H,
            Key::I => KeyCode::I,
            Key::J => KeyCode::J,
            Key::K => KeyCode::K,
            Key::L => KeyCode::L,
            Key::M => KeyCode::M,
            Key::N => KeyCode::N,
            Key::O => KeyCode::O,
            Key::P => KeyCode::P,
            Key::Q => KeyCode::Q,
            Key::R => KeyCode::R,
            Key::S => KeyCode::S,
            Key::T => KeyCode::T,
            Key::U => KeyCode::U,
            Key::V => KeyCode::V,
            Key::W => KeyCode::W,
            Key::X => KeyCode::X,
            Key::Y => KeyCode::Y,
            Key::Z => KeyCode::Z,
            Key::Num0 => KeyCode::Num0,
            Key::Num1 => KeyCode::Num1,
            Key::Num2 => KeyCode::Num2,
            Key::Num3 => KeyCode::Num3,
            Key::Num4 => KeyCode::Num4,
            Key::Num5 => KeyCode::Num5,
            Key::Num6 => KeyCode::Num6,
            Key::Num7 => KeyCode::Num7,
            Key::Num8 => KeyCode::Num8,
            Key::Num9 => KeyCode::Num9,
            Key::Minus => KeyCode::Minus,
            Key::Equals => KeyCode::Equals,
            Key::OpenBracket => KeyCode::LeftBracket,
            Key::CloseBracket => KeyCode::RightBracket,
            Key::Semicolon => KeyCode::Semicolon,
            Key::Comma => KeyCode::Comma,
            Key::Period => KeyCode::Period,
            Key::Slash => KeyCode::Slash,
            _ => return None,
        })
    }

    pub fn to_egui_key(self) -> Option<egui::Key> {
        use egui::Key;
        Some(match self {
            KeyCode::Tab => Key::Tab,
            KeyCode::Space => Key::Space,
            KeyCode::Backquote => Key::Backtick,
            KeyCode::Insert => Key::Insert,
            KeyCode::Delete => Key::Delete,
            KeyCode::Home => Key::Home,
            KeyCode::End => Key::End,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::F1 => Key::F1,
            KeyCode::F2 => Key::F2,
            KeyCode::F3 => Key::F3,
            KeyCode::F4 => Key::F4,
            KeyCode::F5 => Key::F5,
            KeyCode::F6 => Key::F6,
            KeyCode::F7 => Key::F7,
            KeyCode::F8 => Key::F8,
            KeyCode::F9 => Key::F9,
            KeyCode::F10 => Key::F10,
            KeyCode::F11 => Key::F11,
            KeyCode::F12 => Key::F12,
            KeyCode::A => Key::A,
            KeyCode::B => Key::B,
            KeyCode::C => Key::C,
            KeyCode::D => Key::D,
            KeyCode::E => Key::E,
            KeyCode::F => Key::F,
            KeyCode::G => Key::G,
            KeyCode::H => Key::H,
            KeyCode::I => Key::I,
            KeyCode::J => Key::J,
            KeyCode::K => Key::K,
            KeyCode::L => Key::L,
            KeyCode::M => Key::M,
            KeyCode::N => Key::N,
            KeyCode::O => Key::O,
            KeyCode::P => Key::P,
            KeyCode::Q => Key::Q,
            KeyCode::R => Key::R,
            KeyCode::S => Key::S,
            KeyCode::T => Key::T,
            KeyCode::U => Key::U,
            KeyCode::V => Key::V,
            KeyCode::W => Key::W,
            KeyCode::X => Key::X,
            KeyCode::Y => Key::Y,
            KeyCode::Z => Key::Z,
            KeyCode::Num0 => Key::Num0,
            KeyCode::Num1 => Key::Num1,
            KeyCode::Num2 => Key::Num2,
            KeyCode::Num3 => Key::Num3,
            KeyCode::Num4 => Key::Num4,
            KeyCode::Num5 => Key::Num5,
            KeyCode::Num6 => Key::Num6,
            KeyCode::Num7 => Key::Num7,
            KeyCode::Num8 => Key::Num8,
            KeyCode::Num9 => Key::Num9,
            KeyCode::Minus => Key::Minus,
            KeyCode::Equals => Key::Equals,
            KeyCode::LeftBracket => Key::OpenBracket,
            KeyCode::RightBracket => Key::CloseBracket,
            KeyCode::Semicolon => Key::Semicolon,
            KeyCode::Comma => Key::Comma,
            KeyCode::Period => Key::Period,
            KeyCode::Slash => Key::Slash,
            _ => return None,
        })
    }
}

/// All bindable hotkey actions shown in the Hotkeys menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    ShowOverlay,
    MapStillwater,
    MapLawson,
    MapDeSalle,
    MapMammons,
    ToggleControlPanel,
    LockOverlay,
    ExitApp,
    ToggleArmory,
    ToggleHuntingTower,
    ToggleWatchtower,
    ToggleWorkbench,
    ToggleCashRegister,
    ToggleChristmasBox,
}

impl HotkeyAction {
    pub const GENERAL: [HotkeyAction; 8] = [
        HotkeyAction::ShowOverlay,
        HotkeyAction::MapStillwater,
        HotkeyAction::MapLawson,
        HotkeyAction::MapDeSalle,
        HotkeyAction::MapMammons,
        HotkeyAction::ToggleControlPanel,
        HotkeyAction::LockOverlay,
        HotkeyAction::ExitApp,
    ];

    pub const POINT_TOGGLES: [HotkeyAction; 6] = [
        HotkeyAction::ToggleArmory,
        HotkeyAction::ToggleHuntingTower,
        HotkeyAction::ToggleWatchtower,
        HotkeyAction::ToggleWorkbench,
        HotkeyAction::ToggleCashRegister,
        HotkeyAction::ToggleChristmasBox,
    ];

    pub const ALL: [HotkeyAction; 14] = [
        HotkeyAction::ShowOverlay,
        HotkeyAction::MapStillwater,
        HotkeyAction::MapLawson,
        HotkeyAction::MapDeSalle,
        HotkeyAction::MapMammons,
        HotkeyAction::ToggleControlPanel,
        HotkeyAction::LockOverlay,
        HotkeyAction::ExitApp,
        HotkeyAction::ToggleArmory,
        HotkeyAction::ToggleHuntingTower,
        HotkeyAction::ToggleWatchtower,
        HotkeyAction::ToggleWorkbench,
        HotkeyAction::ToggleCashRegister,
        HotkeyAction::ToggleChristmasBox,
    ];

    pub fn marker_kind(self) -> Option<MarkerKind> {
        match self {
            HotkeyAction::ToggleArmory => Some(MarkerKind::Armory),
            HotkeyAction::ToggleHuntingTower => Some(MarkerKind::HuntingTower),
            HotkeyAction::ToggleWatchtower => Some(MarkerKind::Watchtower),
            HotkeyAction::ToggleWorkbench => Some(MarkerKind::Workbench),
            HotkeyAction::ToggleCashRegister => Some(MarkerKind::CashRegister),
            HotkeyAction::ToggleChristmasBox => Some(MarkerKind::ChristmasBox),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            HotkeyAction::ShowOverlay => "显示地图覆盖层（长按/点按）",
            HotkeyAction::MapStillwater => "切换到：静水河口",
            HotkeyAction::MapLawson => "切换到：劳森三角洲",
            HotkeyAction::MapDeSalle => "切换到：德萨尔",
            HotkeyAction::MapMammons => "切换到：玛门峡谷",
            HotkeyAction::ToggleControlPanel => "打开 / 隐藏控制面板（穿透切换）",
            HotkeyAction::LockOverlay => "锁定覆盖层常显",
            HotkeyAction::ExitApp => "退出程序",
            HotkeyAction::ToggleArmory => "开关：军械库",
            HotkeyAction::ToggleHuntingTower => "开关：猎塔",
            HotkeyAction::ToggleWatchtower => "开关：瞭望塔",
            HotkeyAction::ToggleWorkbench => "开关：工作台",
            HotkeyAction::ToggleCashRegister => "开关：收银机",
            HotkeyAction::ToggleChristmasBox => "开关：圣诞箱",
        }
    }
}

/// Persistent user-customizable hotkey bindings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    pub show_overlay: KeyCode,
    pub map_stillwater: KeyCode,
    pub map_lawson: KeyCode,
    pub map_desalle: KeyCode,
    pub map_mammons: KeyCode,
    pub toggle_control_panel: KeyCode,
    pub lock_overlay: KeyCode,
    pub exit_app: KeyCode,
    pub toggle_armory: KeyCode,
    pub toggle_hunting_tower: KeyCode,
    pub toggle_watchtower: KeyCode,
    pub toggle_workbench: KeyCode,
    pub toggle_cash_register: KeyCode,
    pub toggle_christmas_box: KeyCode,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            show_overlay: KeyCode::Tab,
            map_stillwater: KeyCode::F1,
            map_lawson: KeyCode::F2,
            map_desalle: KeyCode::F3,
            map_mammons: KeyCode::F4,
            toggle_control_panel: KeyCode::F8,
            lock_overlay: KeyCode::F9,
            exit_app: KeyCode::End,
            toggle_armory: KeyCode::Numpad1,
            toggle_hunting_tower: KeyCode::Numpad2,
            toggle_watchtower: KeyCode::Numpad3,
            toggle_workbench: KeyCode::Numpad4,
            toggle_cash_register: KeyCode::Numpad5,
            toggle_christmas_box: KeyCode::Numpad6,
        }
    }
}

impl HotkeyConfig {
    pub fn get(&self, action: HotkeyAction) -> KeyCode {
        match action {
            HotkeyAction::ShowOverlay => self.show_overlay,
            HotkeyAction::MapStillwater => self.map_stillwater,
            HotkeyAction::MapLawson => self.map_lawson,
            HotkeyAction::MapDeSalle => self.map_desalle,
            HotkeyAction::MapMammons => self.map_mammons,
            HotkeyAction::ToggleControlPanel => self.toggle_control_panel,
            HotkeyAction::LockOverlay => self.lock_overlay,
            HotkeyAction::ExitApp => self.exit_app,
            HotkeyAction::ToggleArmory => self.toggle_armory,
            HotkeyAction::ToggleHuntingTower => self.toggle_hunting_tower,
            HotkeyAction::ToggleWatchtower => self.toggle_watchtower,
            HotkeyAction::ToggleWorkbench => self.toggle_workbench,
            HotkeyAction::ToggleCashRegister => self.toggle_cash_register,
            HotkeyAction::ToggleChristmasBox => self.toggle_christmas_box,
        }
    }

    pub fn set(&mut self, action: HotkeyAction, key: KeyCode) {
        match action {
            HotkeyAction::ShowOverlay => self.show_overlay = key,
            HotkeyAction::MapStillwater => self.map_stillwater = key,
            HotkeyAction::MapLawson => self.map_lawson = key,
            HotkeyAction::MapDeSalle => self.map_desalle = key,
            HotkeyAction::MapMammons => self.map_mammons = key,
            HotkeyAction::ToggleControlPanel => self.toggle_control_panel = key,
            HotkeyAction::LockOverlay => self.lock_overlay = key,
            HotkeyAction::ExitApp => self.exit_app = key,
            HotkeyAction::ToggleArmory => self.toggle_armory = key,
            HotkeyAction::ToggleHuntingTower => self.toggle_hunting_tower = key,
            HotkeyAction::ToggleWatchtower => self.toggle_watchtower = key,
            HotkeyAction::ToggleWorkbench => self.toggle_workbench = key,
            HotkeyAction::ToggleCashRegister => self.toggle_cash_register = key,
            HotkeyAction::ToggleChristmasBox => self.toggle_christmas_box = key,
        }
    }

    pub fn map_key(&self, map_id: MapId) -> KeyCode {
        match map_id {
            MapId::StillwaterBayou => self.map_stillwater,
            MapId::LawsonDelta => self.map_lawson,
            MapId::DeSalle => self.map_desalle,
            MapId::MammonsGulch => self.map_mammons,
        }
    }
}

/// Per-category customizable RGB dot colors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MarkerColorConfig {
    pub spawn: [u8; 3],
    pub armory: [u8; 3],
    pub hunting_tower: [u8; 3],
    pub watchtower: [u8; 3],
    pub workbench: [u8; 3],
    pub wild_target: [u8; 3],
    pub beetle: [u8; 3],
    pub easter_egg: [u8; 3],
    pub melee_weapon: [u8; 3],
    pub cash_register: [u8; 3],
    pub christmas_box: [u8; 3],
}

impl Default for MarkerColorConfig {
    fn default() -> Self {
        Self {
            spawn: MarkerKind::Spawn.default_rgb(),
            armory: MarkerKind::Armory.default_rgb(),
            hunting_tower: MarkerKind::HuntingTower.default_rgb(),
            watchtower: MarkerKind::Watchtower.default_rgb(),
            workbench: MarkerKind::Workbench.default_rgb(),
            wild_target: MarkerKind::WildTarget.default_rgb(),
            beetle: MarkerKind::Beetle.default_rgb(),
            easter_egg: MarkerKind::EasterEgg.default_rgb(),
            melee_weapon: MarkerKind::MeleeWeapon.default_rgb(),
            cash_register: MarkerKind::CashRegister.default_rgb(),
            christmas_box: MarkerKind::ChristmasBox.default_rgb(),
        }
    }
}

impl MarkerColorConfig {
    pub fn rgb(&self, kind: MarkerKind) -> [u8; 3] {
        match kind {
            MarkerKind::Spawn => self.spawn,
            MarkerKind::Armory => self.armory,
            MarkerKind::HuntingTower => self.hunting_tower,
            MarkerKind::Watchtower => self.watchtower,
            MarkerKind::Workbench => self.workbench,
            MarkerKind::WildTarget => self.wild_target,
            MarkerKind::Beetle => self.beetle,
            MarkerKind::EasterEgg => self.easter_egg,
            MarkerKind::MeleeWeapon => self.melee_weapon,
            MarkerKind::CashRegister => self.cash_register,
            MarkerKind::ChristmasBox => self.christmas_box,
        }
    }

    pub fn rgb_mut(&mut self, kind: MarkerKind) -> &mut [u8; 3] {
        match kind {
            MarkerKind::Spawn => &mut self.spawn,
            MarkerKind::Armory => &mut self.armory,
            MarkerKind::HuntingTower => &mut self.hunting_tower,
            MarkerKind::Watchtower => &mut self.watchtower,
            MarkerKind::Workbench => &mut self.workbench,
            MarkerKind::WildTarget => &mut self.wild_target,
            MarkerKind::Beetle => &mut self.beetle,
            MarkerKind::EasterEgg => &mut self.easter_egg,
            MarkerKind::MeleeWeapon => &mut self.melee_weapon,
            MarkerKind::CashRegister => &mut self.cash_register,
            MarkerKind::ChristmasBox => &mut self.christmas_box,
        }
    }

    pub fn color32(&self, kind: MarkerKind) -> Color32 {
        let [r, g, b] = self.rgb(kind);
        Color32::from_rgb(r, g, b)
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
    pub data_version: String,
    #[serde(default)]
    pub compounds: Vec<Compound>,
    #[serde(default)]
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub fingerprints: Vec<MapFingerprint>,
}

fn default_map_version() -> u32 {
    2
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

    pub fn enforce_square(&mut self, screen_size: Vec2) {
        if screen_size.x > 0.0 && screen_size.y > 0.0 {
            let side_px = (self.height * screen_size.y).min(screen_size.x);
            self.width = (side_px / screen_size.x).clamp(0.10, 1.0);
            self.height = (side_px / screen_size.y).clamp(0.10, 1.0);
            self.clamp();
        }
    }

    pub fn enforce_square_from_width(&mut self, screen_size: Vec2) {
        if screen_size.x > 0.0 && screen_size.y > 0.0 {
            let side_px = (self.width * screen_size.x).min(screen_size.y);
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
    pub armory: bool,
    pub hunting_tower: bool,
    pub watchtower: bool,
    pub workbench: bool,
    pub wild_target: bool,
    pub beetle: bool,
    pub easter_egg: bool,
    pub melee_weapon: bool,
    pub cash_register: bool,
    pub christmas_box: bool,
    pub show_labels: bool,
    pub show_compounds: bool,
    pub show_hud_badge: bool,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            spawn: MarkerKind::Spawn.default_visible(),
            armory: MarkerKind::Armory.default_visible(),
            hunting_tower: MarkerKind::HuntingTower.default_visible(),
            watchtower: MarkerKind::Watchtower.default_visible(),
            workbench: MarkerKind::Workbench.default_visible(),
            wild_target: MarkerKind::WildTarget.default_visible(),
            beetle: MarkerKind::Beetle.default_visible(),
            easter_egg: MarkerKind::EasterEgg.default_visible(),
            melee_weapon: MarkerKind::MeleeWeapon.default_visible(),
            cash_register: MarkerKind::CashRegister.default_visible(),
            christmas_box: MarkerKind::ChristmasBox.default_visible(),
            show_labels: false,
            show_compounds: false,
            show_hud_badge: true,
        }
    }
}

impl FilterConfig {
    pub fn is_visible(&self, kind: MarkerKind) -> bool {
        if !kind.is_displayed() {
            return false;
        }
        match kind {
            MarkerKind::Armory => self.armory,
            MarkerKind::HuntingTower => self.hunting_tower,
            MarkerKind::Watchtower => self.watchtower,
            MarkerKind::Workbench => self.workbench,
            MarkerKind::CashRegister => self.cash_register,
            MarkerKind::ChristmasBox => self.christmas_box,
            _ => false,
        }
    }

    pub fn set_visible(&mut self, kind: MarkerKind, visible: bool) {
        match kind {
            MarkerKind::Spawn => self.spawn = visible,
            MarkerKind::Armory => self.armory = visible,
            MarkerKind::HuntingTower => self.hunting_tower = visible,
            MarkerKind::Watchtower => self.watchtower = visible,
            MarkerKind::Workbench => self.workbench = visible,
            MarkerKind::WildTarget => self.wild_target = visible,
            MarkerKind::Beetle => self.beetle = visible,
            MarkerKind::EasterEgg => self.easter_egg = visible,
            MarkerKind::MeleeWeapon => self.melee_weapon = visible,
            MarkerKind::CashRegister => self.cash_register = visible,
            MarkerKind::ChristmasBox => self.christmas_box = visible,
        }
    }

    pub fn visible_count(&self) -> usize {
        MarkerKind::DISPLAYED
            .iter()
            .filter(|&&k| self.is_visible(k))
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub active_map: MapId,
    pub trigger_mode: TriggerMode,
    pub map_rect: MapRect,
    pub lock_square: bool,
    /// Global dot size multiplier (e.g. 1.00 = default radius, adjustable 0.40..=3.00).
    #[serde(alias = "icon_scale")]
    pub dot_scale: f32,
    pub opacity: f32,
    pub filters: FilterConfig,
    pub colors: MarkerColorConfig,
    pub hotkeys: HotkeyConfig,
    pub custom_background_dir: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_map: MapId::StillwaterBayou,
            trigger_mode: TriggerMode::HoldTab,
            map_rect: MapRect::default(),
            lock_square: true,
            dot_scale: 1.0,
            opacity: 0.94,
            filters: FilterConfig::default(),
            colors: MarkerColorConfig::default(),
            hotkeys: HotkeyConfig::default(),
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
    fn test_filter_only_six_displayed_kinds() {
        let mut f = FilterConfig::default();
        assert_eq!(f.visible_count(), 6);
        assert!(!f.is_visible(MarkerKind::Spawn));
        assert!(!f.is_visible(MarkerKind::WildTarget));
        assert!(f.is_visible(MarkerKind::Armory));
        assert!(f.is_visible(MarkerKind::ChristmasBox));
        f.set_visible(MarkerKind::Armory, false);
        assert_eq!(f.visible_count(), 5);
    }

    #[test]
    fn test_hotkey_get_set_roundtrip() {
        let mut hk = HotkeyConfig::default();
        assert_eq!(hk.get(HotkeyAction::ShowOverlay), KeyCode::Tab);
        assert_eq!(hk.get(HotkeyAction::ToggleArmory), KeyCode::Numpad1);
        assert_eq!(hk.get(HotkeyAction::ToggleHuntingTower), KeyCode::Numpad2);
        assert_eq!(hk.get(HotkeyAction::ToggleWatchtower), KeyCode::Numpad3);
        assert_eq!(hk.get(HotkeyAction::ToggleWorkbench), KeyCode::Numpad4);
        assert_eq!(hk.get(HotkeyAction::ToggleCashRegister), KeyCode::Numpad5);
        assert_eq!(hk.get(HotkeyAction::ToggleChristmasBox), KeyCode::Numpad6);
        assert_eq!(KeyCode::Numpad1.to_vk(), 0x61);
        assert_eq!(KeyCode::Numpad6.to_vk(), 0x66);
        hk.set(HotkeyAction::ShowOverlay, KeyCode::M);
        hk.set(HotkeyAction::ToggleArmory, KeyCode::Numpad9);
        assert_eq!(hk.get(HotkeyAction::ShowOverlay), KeyCode::M);
        assert_eq!(hk.get(HotkeyAction::ToggleArmory), KeyCode::Numpad9);
        assert_eq!(KeyCode::M.to_vk(), 0x4D);
    }
}
