use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Layout, Order, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, ViewportCommand,
};

use crate::detector::{
    compute_fingerprint, fingerprint_from_image_file, identify_map, DEFAULT_GRID_SIZE,
};
use crate::icons::{draw_marker, draw_ui_swatch_dot};
use crate::model::{
    AppConfig, HotkeyAction, HotkeyConfig, KeyCode, MapData, MapId, MapRect, Marker,
    MarkerColorConfig, MarkerKind, TriggerMode,
};
use crate::platform::{self, HotkeyEvents, HotkeyTracker};
use crate::storage;

pub const WINDOW_TITLE: &str = "HMap Overlay";

// Sleek dark control panel palette matching the reference style
const BG_WINDOW: Color32 = Color32::from_rgb(15, 19, 26);
const BG_CARD: Color32 = Color32::from_rgb(22, 27, 36);
const BG_CARD_ALT: Color32 = Color32::from_rgb(28, 34, 46);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(40, 48, 62);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(234, 239, 247);
const TEXT_MUTED: Color32 = Color32::from_rgb(138, 150, 168);
const ACCENT_CRIMSON: Color32 = Color32::from_rgb(220, 38, 56);
const TOGGLE_OFF_BG: Color32 = Color32::from_rgb(46, 55, 69);
const TOGGLE_OFF_KNOB: Color32 = Color32::from_rgb(142, 154, 172);
const TOGGLE_ON_KNOB: Color32 = Color32::from_rgb(15, 19, 26);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelTab {
    Points,
    Hotkeys,
    Calibration,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorTool {
    SelectDrag,
    PlaceMarker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameDragMode {
    Move,
    ResizeNw,
    ResizeNe,
    ResizeSw,
    ResizeSe,
}

#[derive(Debug, Clone)]
enum PendingCapture {
    AutoDetect,
    LearnFingerprint(MapId),
}

pub struct HMapApp {
    base_dir: PathBuf,
    config: AppConfig,
    maps: HashMap<MapId, MapData>,

    // Runtime state
    hotkey_tracker: HotkeyTracker,
    overlay_toggled_visible: bool,
    locked_visible: bool,
    panel_open: bool,
    last_passthrough: Option<bool>,
    frame_count: u32,
    passthrough_reassert_frames: u8,

    // Hotkey recording state
    recording_hotkey: Option<HotkeyAction>,
    recording_wait_release: bool,

    // Auto-detection & fingerprint learning
    pending_detect_at: Option<Instant>,
    last_detect_at: Option<Instant>,
    pending_clean_capture: Option<(u8, PendingCapture)>,
    detection_badge: String,
    toast_message: Option<(String, Instant)>,

    // Control panel & editor state
    panel_tab: PanelTab,
    expanded_color_kind: Option<MarkerKind>,
    editor_tool: EditorTool,
    place_kind: MarkerKind,
    selected_marker_idx: Option<usize>,
    dragging_marker_idx: Option<usize>,
    frame_drag: Option<(FrameDragMode, Pos2, Rect)>,
    undo_stack: Vec<(MapId, Vec<Marker>)>,
    dirty_config: bool,
    dirty_maps: HashMap<MapId, bool>,

    // Optional offline background image preview per map
    bg_textures: HashMap<MapId, Option<TextureHandle>>,
    show_bg_preview: bool,
    bg_preview_opacity: f32,
}

impl HMapApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_in_panel: bool) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        configure_visuals(&cc.egui_ctx);

        let base_dir = storage::resolve_base_dir();
        if let Err(err) = storage::ensure_default_files(&base_dir) {
            log::error!("Failed to initialize default files: {err}");
        }

        let config = storage::load_config(&base_dir);
        let maps = storage::load_all_maps(&base_dir);
        let initial_panel = start_in_panel || !platform::is_windows_native();
        let panel_key = config.hotkeys.toggle_control_panel.display_name();
        let show_key = config.hotkeys.show_overlay.display_name();
        let exit_key = config.hotkeys.exit_app.display_name();

        let mut app = Self {
            base_dir,
            config,
            maps,
            hotkey_tracker: HotkeyTracker::default(),
            overlay_toggled_visible: false,
            locked_visible: false,
            panel_open: initial_panel,
            last_passthrough: None,
            frame_count: 0,
            passthrough_reassert_frames: 0,
            recording_hotkey: None,
            recording_wait_release: false,
            pending_detect_at: None,
            last_detect_at: None,
            pending_clean_capture: None,
            detection_badge: "Hunt 2.10".to_string(),
            toast_message: None,
            panel_tab: PanelTab::Points,
            expanded_color_kind: None,
            editor_tool: EditorTool::SelectDrag,
            place_kind: MarkerKind::ChristmasBox,
            selected_marker_idx: None,
            dragging_marker_idx: None,
            frame_drag: None,
            undo_stack: Vec::new(),
            dirty_config: false,
            dirty_maps: HashMap::new(),
            bg_textures: HashMap::new(),
            show_bg_preview: true,
            bg_preview_opacity: 0.72,
        };

        if initial_panel {
            app.set_toast(format!(
                "HMap 2.10 已启动 — 按 {panel_key} 切换游戏内长按 {show_key} 穿透覆盖模式"
            ));
        } else {
            app.set_toast(format!(
                "HMap 2.10 已启动 — 长按 {show_key} 显示点位 · {panel_key} 打开控制面板 · {exit_key} 退出"
            ));
        }
        app
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast_message = Some((msg.into(), Instant::now() + Duration::from_secs(4)));
    }

    fn active_map_data(&self) -> Option<&MapData> {
        self.maps.get(&self.config.active_map)
    }

    fn switch_map(&mut self, map_id: MapId, source: &str) {
        if self.config.active_map != map_id {
            self.config.active_map = map_id;
            self.selected_marker_idx = None;
            self.dragging_marker_idx = None;
            self.dirty_config = true;
        }
        self.detection_badge = source.to_string();
    }

    fn push_undo(&mut self) {
        let map_id = self.config.active_map;
        if let Some(map) = self.maps.get(&map_id) {
            self.undo_stack.push((map_id, map.markers.clone()));
            if self.undo_stack.len() > 40 {
                self.undo_stack.remove(0);
            }
        }
    }

    fn perform_undo(&mut self) {
        if let Some((map_id, prev_markers)) = self.undo_stack.pop() {
            if let Some(map) = self.maps.get_mut(&map_id) {
                map.markers = prev_markers;
                self.dirty_maps.insert(map_id, true);
                self.selected_marker_idx = None;
                self.set_toast("已撤销上一步点位操作");
            }
        }
    }

    fn save_all(&mut self) {
        let mut errors = Vec::new();
        if let Err(err) = storage::save_config(&self.base_dir, &self.config) {
            errors.push(format!("config.json: {err}"));
        } else {
            self.dirty_config = false;
        }

        let dirty_ids: Vec<MapId> = self
            .dirty_maps
            .iter()
            .filter_map(|(&id, &dirty)| if dirty { Some(id) } else { None })
            .collect();

        for id in dirty_ids {
            if let Some(map) = self.maps.get(&id) {
                if let Err(err) = storage::save_map(&self.base_dir, map) {
                    errors.push(format!("{}: {err}", id.slug()));
                } else {
                    self.dirty_maps.insert(id, false);
                }
            }
        }

        if errors.is_empty() {
            self.set_toast("已保存控制面板设置、RGB 配色、快捷键与地图点位");
        } else {
            self.set_toast(format!("保存失败: {}", errors.join("; ")));
        }
    }

    fn reload_all(&mut self) {
        self.config = storage::load_config(&self.base_dir);
        self.maps = storage::load_all_maps(&self.base_dir);
        self.bg_textures.clear();
        self.selected_marker_idx = None;
        self.recording_hotkey = None;
        self.dirty_config = false;
        self.dirty_maps.clear();
        self.set_toast("已从磁盘重新加载配置与点位数据");
    }

    fn sync_passthrough(&mut self, ctx: &egui::Context) {
        self.frame_count = self.frame_count.saturating_add(1);
        let desired_passthrough = !self.panel_open;

        // Wait for the first 2 frames to present before activating Win32 WS_EX_LAYERED
        // so the window is guaranteed visible before switching into click-through mode.
        if desired_passthrough && self.frame_count < 3 {
            ctx.request_repaint();
            return;
        }

        if self.last_passthrough != Some(desired_passthrough) {
            ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(desired_passthrough));
            platform::apply_window_passthrough(WINDOW_TITLE, desired_passthrough);
            self.last_passthrough = Some(desired_passthrough);
            self.passthrough_reassert_frames = 3;
            ctx.request_repaint();
        } else if self.passthrough_reassert_frames > 0 {
            platform::apply_window_passthrough(WINDOW_TITLE, desired_passthrough);
            self.passthrough_reassert_frames -= 1;
            ctx.request_repaint();
        }
    }

    fn check_key_down(&self, ctx: &egui::Context, key: KeyCode) -> bool {
        if platform::is_windows_native() {
            platform::is_key_down(key)
        } else {
            key.to_egui_key()
                .map(|ek| ctx.input(|i| i.key_down(ek)))
                .unwrap_or(false)
        }
    }

    fn poll_hotkeys(&mut self, ctx: &egui::Context) -> HotkeyEvents {
        let hotkeys = self.config.hotkeys.clone();
        let is_win = platform::is_windows_native();
        self.hotkey_tracker.update(&hotkeys, |key| {
            if is_win {
                platform::is_key_down(key)
            } else {
                key.to_egui_key()
                    .map(|ek| ctx.input(|i| i.key_down(ek)))
                    .unwrap_or(false)
            }
        })
    }

    fn sync_hotkey_tracker(&mut self, ctx: &egui::Context) {
        let hotkeys = self.config.hotkeys.clone();
        let is_win = platform::is_windows_native();
        self.hotkey_tracker.sync_without_firing(&hotkeys, |key| {
            if is_win {
                platform::is_key_down(key)
            } else {
                key.to_egui_key()
                    .map(|ek| ctx.input(|i| i.key_down(ek)))
                    .unwrap_or(false)
            }
        });
    }

    fn handle_hotkey_recording(&mut self, ctx: &egui::Context) -> bool {
        let Some(action) = self.recording_hotkey else {
            return false;
        };

        let esc_down = if platform::is_windows_native() {
            platform::is_escape_down()
        } else {
            ctx.input(|i| i.key_pressed(egui::Key::Escape))
        };

        if esc_down {
            self.recording_hotkey = None;
            self.recording_wait_release = false;
            self.sync_hotkey_tracker(ctx);
            self.set_toast("已取消快捷键录制");
            return true;
        }

        let pressed_key = if platform::is_windows_native() {
            platform::first_pressed_key()
        } else {
            ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => KeyCode::from_egui_key(*key),
                    _ => None,
                })
            })
        };

        // Wait until user releases the button that triggered recording before capturing
        if self.recording_wait_release {
            if pressed_key.is_none() {
                self.recording_wait_release = false;
            }
            return true;
        }

        if let Some(new_key) = pressed_key {
            self.assign_hotkey(action, new_key);
            self.recording_hotkey = None;
            self.sync_hotkey_tracker(ctx);
        }

        true
    }

    fn assign_hotkey(&mut self, action: HotkeyAction, new_key: KeyCode) {
        let old_key = self.config.hotkeys.get(action);
        if old_key == new_key {
            return;
        }
        // Swap if another action already uses `new_key` to avoid conflicting bindings.
        let mut swapped_with: Option<HotkeyAction> = None;
        for other in HotkeyAction::ALL {
            if other != action && self.config.hotkeys.get(other) == new_key {
                self.config.hotkeys.set(other, old_key);
                swapped_with = Some(other);
                break;
            }
        }
        self.config.hotkeys.set(action, new_key);
        self.dirty_config = true;

        if let Some(other) = swapped_with {
            self.set_toast(format!(
                "已绑定 [{}] → {}（并与 [{}] 互换为 {}）",
                action.label_zh(),
                new_key.display_name(),
                other.label_zh(),
                old_key.display_name()
            ));
        } else {
            self.set_toast(format!(
                "已绑定 [{}] → {}",
                action.label_zh(),
                new_key.display_name()
            ));
        }
    }

    fn capture_map_region_pixels(
        &self,
        ctx: &egui::Context,
    ) -> Option<crate::detector::CapturedFrame> {
        let screen_pts = ctx.screen_rect().size();
        let ppp = ctx.pixels_per_point();
        let rect_pts = self.config.map_rect.to_screen_rect(screen_pts);
        let x = (rect_pts.min.x * ppp).round() as i32;
        let y = (rect_pts.min.y * ppp).round() as i32;
        let w = (rect_pts.width() * ppp).round() as i32;
        let h = (rect_pts.height() * ppp).round() as i32;
        platform::capture_screen_region(x, y, w, h)
    }

    fn execute_capture_action(&mut self, ctx: &egui::Context, action: PendingCapture) {
        let Some(frame) = self.capture_map_region_pixels(ctx) else {
            if matches!(action, PendingCapture::LearnFingerprint(_)) {
                self.set_toast("未能捕获屏幕区域（仅 Windows 原生运行时支持 GDI 截屏）");
            }
            return;
        };

        let Some(sample) = compute_fingerprint(
            &frame,
            DEFAULT_GRID_SIZE,
            format!("实时采样 {}x{}", frame.width, frame.height),
        ) else {
            return;
        };

        match action {
            PendingCapture::AutoDetect => {
                self.last_detect_at = Some(Instant::now());
                if let Some(res) =
                    identify_map(&sample, &self.maps, self.config.auto_detect.min_confidence)
                {
                    let pct = (res.confidence * 100.0).round() as i32;
                    let badge = format!("自动识别 ({pct}%)");
                    self.switch_map(res.map_id, &badge);
                }
            }
            PendingCapture::LearnFingerprint(map_id) => {
                if let Some(map) = self.maps.get_mut(&map_id) {
                    map.fingerprints.push(sample);
                    if map.fingerprints.len() > 6 {
                        map.fingerprints.remove(0);
                    }
                    let count = map.fingerprints.len();
                    self.dirty_maps.insert(map_id, true);
                    let _ = storage::save_map(&self.base_dir, map);
                    self.dirty_maps.insert(map_id, false);
                    self.set_toast(format!(
                        "已保存 [{}] 地图指纹（共 {count} 份样本）",
                        map_id.name_zh()
                    ));
                }
            }
        }
    }

    fn ensure_bg_texture(&mut self, ctx: &egui::Context, map_id: MapId) -> Option<TextureHandle> {
        if let Some(entry) = self.bg_textures.get(&map_id) {
            return entry.clone();
        }
        let handle = storage::find_background_image(
            &self.base_dir,
            &self.config.custom_background_dir,
            map_id,
        )
        .and_then(|path| load_texture_from_path(ctx, &path, map_id.slug()).ok());
        self.bg_textures.insert(map_id, handle.clone());
        handle
    }

    fn has_any_fingerprints(&self) -> bool {
        self.maps.values().any(|m| !m.fingerprints.is_empty())
    }

    fn nearest_compound_name(&self, nx: f32, ny: f32) -> Option<String> {
        let map = self.active_map_data()?;
        map.compounds
            .iter()
            .min_by(|a, b| {
                let da = (a.x - nx).hypot(a.y - ny);
                let db = (b.x - nx).hypot(b.y - ny);
                da.total_cmp(&db)
            })
            .filter(|c| (c.x - nx).hypot(c.y - ny) < 0.16)
            .map(|c| {
                if c.name_zh.is_empty() {
                    c.name.clone()
                } else {
                    format!("{} / {}", c.name_zh, c.name)
                }
            })
    }

    fn draw_map_canvas(&mut self, ctx: &egui::Context, screen_rect: Rect) {
        let screen_size = screen_rect.size();
        let map_screen_rect = self.config.map_rect.to_screen_rect(screen_size);
        let active_id = self.config.active_map;

        let bg_tex = if self.panel_open && self.show_bg_preview {
            self.ensure_bg_texture(ctx, active_id)
        } else {
            None
        };

        let painter = ctx.layer_painter(egui::LayerId::new(
            Order::Background,
            egui::Id::new("hmap_canvas_layer"),
        ));

        if let Some(tex) = bg_tex {
            let tint = Color32::from_rgba_unmultiplied(
                255,
                255,
                255,
                (self.bg_preview_opacity.clamp(0.1, 1.0) * 255.0) as u8,
            );
            painter.image(
                tex.id(),
                map_screen_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
        } else if self.panel_open {
            painter.rect_filled(
                map_screen_rect,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(15, 19, 26, 78),
            );
        }

        // Calibration grid & compound names
        if self.panel_open || self.config.filters.show_compounds {
            let grid_alpha = if self.panel_open { 88 } else { 42 };
            let grid_stroke = Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(220, 228, 240, grid_alpha),
            );
            for step in 1..4 {
                let t = step as f32 / 4.0;
                let gx = map_screen_rect.min.x + map_screen_rect.width() * t;
                let gy = map_screen_rect.min.y + map_screen_rect.height() * t;
                painter.line_segment(
                    [
                        Pos2::new(gx, map_screen_rect.min.y),
                        Pos2::new(gx, map_screen_rect.max.y),
                    ],
                    grid_stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(map_screen_rect.min.x, gy),
                        Pos2::new(map_screen_rect.max.x, gy),
                    ],
                    grid_stroke,
                );
            }

            if let Some(map) = self.maps.get(&active_id) {
                for comp in &map.compounds {
                    let pos = self
                        .config
                        .map_rect
                        .norm_to_screen(comp.x, comp.y, screen_size);
                    let text = if comp.name_zh.is_empty() {
                        comp.name.clone()
                    } else {
                        format!("{}\n{}", comp.name_zh, comp.name)
                    };
                    let font = FontId::proportional(10.5);
                    let color = Color32::from_rgba_unmultiplied(
                        238,
                        242,
                        250,
                        if self.panel_open { 200 } else { 155 },
                    );
                    painter.text(pos, Align2::CENTER_CENTER, text, font, color);
                }
            }
        }

        // Render all visible POI markers as customizable solid RGB dots
        let dot_scale = self.config.dot_scale;
        let opacity = self.config.opacity;
        let show_labels = self.config.filters.show_labels;
        let selected_idx = self.selected_marker_idx;
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());

        if let Some(map) = self.maps.get(&active_id) {
            for (idx, marker) in map.markers.iter().enumerate() {
                if !self.config.filters.is_visible(marker.kind) {
                    continue;
                }
                let pos = self
                    .config
                    .map_rect
                    .norm_to_screen(marker.x, marker.y, screen_size);
                let is_selected = self.panel_open && selected_idx == Some(idx);
                let is_hovered = self.panel_open
                    && pointer_pos
                        .map(|p| p.distance(pos) <= (8.5 * dot_scale).max(10.0))
                        .unwrap_or(false);
                draw_marker(
                    &painter,
                    pos,
                    marker,
                    &self.config.colors,
                    dot_scale,
                    opacity,
                    show_labels || is_selected || is_hovered,
                    is_selected,
                );
            }
        }

        if self.config.filters.show_hud_badge || self.panel_open {
            self.draw_hud_badge(&painter, map_screen_rect);
        }

        if self.panel_open {
            self.draw_canvas_interactions(ctx, &painter, screen_size, map_screen_rect);
        }
    }

    fn draw_hud_badge(&self, painter: &egui::Painter, map_rect: Rect) {
        let active_id = self.config.active_map;
        let visible_markers = self
            .active_map_data()
            .map(|m| {
                m.markers
                    .iter()
                    .filter(|mk| self.config.filters.is_visible(mk.kind))
                    .count()
            })
            .unwrap_or(0);

        let hk = &self.config.hotkeys;
        let mode_str = if self.panel_open {
            "控制面板"
        } else if self.locked_visible {
            "锁定显示"
        } else {
            &self.detection_badge
        };

        let text = format!(
            "HMap 2.10 | [{}] {} ({}) · {} · 点位 {}  |  {} 面板 · {} 采样 · {} 锁定",
            hk.map_key(active_id).display_name(),
            active_id.name_zh(),
            active_id.name_en(),
            mode_str,
            visible_markers,
            hk.toggle_control_panel.display_name(),
            hk.capture_fingerprint.display_name(),
            hk.lock_overlay.display_name(),
        );

        let font = FontId::proportional(12.0);
        let galley = painter.layout_no_wrap(text, font, TEXT_PRIMARY);
        let pad = Vec2::new(10.0, 5.0);
        let pill_size = galley.size() + pad * 2.0;
        let top_y = (map_rect.min.y - pill_size.y - 6.0).max(6.0);
        let pill_rect = Rect::from_min_size(Pos2::new(map_rect.min.x, top_y), pill_size);

        painter.rect_filled(
            pill_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(15, 19, 26, 224),
        );
        painter.rect_stroke(
            pill_rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(220, 38, 56, 175)),
            StrokeKind::Inside,
        );
        painter.galley(pill_rect.min + pad, galley, Color32::WHITE);

        // Compact RGB dot legend along the bottom edge of the map square
        let legend_y = (map_rect.max.y + 14.0).min(painter.clip_rect().max.y - 12.0);
        let mut cursor_x = map_rect.min.x + 4.0;
        let max_x = map_rect.max.x;
        for kind in MarkerKind::ALL {
            if !self.config.filters.is_visible(kind) {
                continue;
            }
            let label = painter.layout_no_wrap(
                kind.label_zh().to_string(),
                FontId::proportional(11.0),
                TEXT_PRIMARY,
            );
            let pill_w = label.size().x + 24.0;
            if cursor_x + pill_w > max_x + 120.0 {
                break;
            }
            let bg = Rect::from_min_size(
                Pos2::new(cursor_x, legend_y - 10.0),
                Vec2::new(pill_w, 20.0),
            );
            painter.rect_filled(
                bg,
                CornerRadius::same(5),
                Color32::from_rgba_unmultiplied(15, 19, 26, 205),
            );
            draw_ui_swatch_dot(
                painter,
                Pos2::new(cursor_x + 10.0, legend_y),
                self.config.colors.rgb(kind),
                5.0,
            );
            let text_pos = Pos2::new(cursor_x + 19.0, legend_y - label.size().y * 0.5);
            painter.galley(text_pos, label, Color32::WHITE);
            cursor_x += pill_w + 6.0;
        }
    }

    fn draw_canvas_interactions(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        screen_size: Vec2,
        map_rect: Rect,
    ) {
        let border_color = if self.panel_tab == PanelTab::Calibration {
            ACCENT_CRIMSON
        } else {
            Color32::from_rgba_unmultiplied(220, 38, 56, 175)
        };
        painter.rect_stroke(
            map_rect,
            CornerRadius::ZERO,
            Stroke::new(2.0_f32, border_color),
            StrokeKind::Middle,
        );

        let corners = [
            (FrameDragMode::ResizeNw, map_rect.left_top()),
            (FrameDragMode::ResizeNe, map_rect.right_top()),
            (FrameDragMode::ResizeSw, map_rect.left_bottom()),
            (FrameDragMode::ResizeSe, map_rect.right_bottom()),
        ];

        for &(_, cpos) in &corners {
            let hrect = Rect::from_center_size(cpos, Vec2::splat(11.0));
            painter.rect_filled(hrect, CornerRadius::same(2), border_color);
            painter.rect_stroke(
                hrect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, Color32::WHITE),
                StrokeKind::Inside,
            );
        }

        if ctx.is_pointer_over_area() || self.recording_hotkey.is_some() {
            return;
        }

        let (
            pointer_pos,
            primary_pressed,
            primary_down,
            primary_released,
            secondary_pressed,
            shift_down,
        ) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.secondary_pressed(),
                i.modifiers.shift,
            )
        });

        let Some(pos) = pointer_pos else {
            if primary_released {
                self.frame_drag = None;
                self.dragging_marker_idx = None;
            }
            return;
        };

        // 1. Continue active frame drag/resize
        if let Some((mode, start_pos, start_rect)) = self.frame_drag {
            if primary_down {
                let delta = pos - start_pos;
                let mut r = start_rect;
                match mode {
                    FrameDragMode::Move => r = start_rect.translate(delta),
                    FrameDragMode::ResizeNw => {
                        r.min.x = (start_rect.min.x + delta.x).min(start_rect.max.x - 100.0);
                        r.min.y = (start_rect.min.y + delta.y).min(start_rect.max.y - 100.0);
                    }
                    FrameDragMode::ResizeNe => {
                        r.max.x = (start_rect.max.x + delta.x).max(start_rect.min.x + 100.0);
                        r.min.y = (start_rect.min.y + delta.y).min(start_rect.max.y - 100.0);
                    }
                    FrameDragMode::ResizeSw => {
                        r.min.x = (start_rect.min.x + delta.x).min(start_rect.max.x - 100.0);
                        r.max.y = (start_rect.max.y + delta.y).max(start_rect.min.y + 100.0);
                    }
                    FrameDragMode::ResizeSe => {
                        r.max.x = (start_rect.max.x + delta.x).max(start_rect.min.x + 100.0);
                        r.max.y = (start_rect.max.y + delta.y).max(start_rect.min.y + 100.0);
                    }
                }
                let mut new_mr = MapRect::from_screen_rect(r, screen_size);
                if self.config.lock_square && mode != FrameDragMode::Move {
                    new_mr.enforce_square(screen_size);
                }
                self.config.map_rect = new_mr;
                self.dirty_config = true;
            } else {
                self.frame_drag = None;
            }
            return;
        }

        // 2. Continue dragging a selected marker
        if let Some(drag_idx) = self.dragging_marker_idx {
            if primary_down {
                let (nx, ny) = self.config.map_rect.screen_to_norm(pos, screen_size);
                let active_id = self.config.active_map;
                if let Some(map) = self.maps.get_mut(&active_id) {
                    if let Some(m) = map.markers.get_mut(drag_idx) {
                        m.x = nx;
                        m.y = ny;
                        self.dirty_maps.insert(active_id, true);
                    }
                }
            } else {
                self.dragging_marker_idx = None;
            }
            return;
        }

        // 3. Corner handle drag
        if primary_pressed {
            for &(mode, cpos) in &corners {
                if pos.distance(cpos) <= 12.0 {
                    self.frame_drag = Some((mode, pos, map_rect));
                    return;
                }
            }
        }

        // 4. Right-click a marker to delete (in Editor tab)
        if secondary_pressed && map_rect.contains(pos) && self.panel_tab == PanelTab::Editor {
            if let Some(hit_idx) = self.hit_test_marker(pos, screen_size) {
                self.push_undo();
                let active_id = self.config.active_map;
                if let Some(map) = self.maps.get_mut(&active_id) {
                    let removed = map.markers.remove(hit_idx);
                    self.dirty_maps.insert(active_id, true);
                    self.selected_marker_idx = None;
                    self.set_toast(format!("已删除点位: {}（Ctrl+Z 可撤销）", removed.label));
                }
            }
            return;
        }

        // 5. Left-click inside map frame
        if primary_pressed && map_rect.contains(pos) {
            if self.panel_tab == PanelTab::Calibration && !shift_down {
                self.frame_drag = Some((FrameDragMode::Move, pos, map_rect));
                return;
            }

            let placing =
                (self.panel_tab == PanelTab::Editor && self.editor_tool == EditorTool::PlaceMarker)
                    || shift_down;
            if placing {
                let (nx, ny) = self.config.map_rect.screen_to_norm(pos, screen_size);
                let compound = self.nearest_compound_name(nx, ny);
                self.push_undo();
                let active_id = self.config.active_map;
                let kind = self.place_kind;
                if let Some(map) = self.maps.get_mut(&active_id) {
                    let id = storage::next_marker_id(map, kind);
                    let label = match &compound {
                        Some(c) => format!(
                            "{} {}",
                            c.split(" / ").next().unwrap_or(c),
                            kind.label_zh()
                        ),
                        None => kind.label_zh().to_string(),
                    };
                    map.markers.push(Marker {
                        id,
                        kind,
                        x: nx,
                        y: ny,
                        label,
                        compound,
                        note: None,
                        priority: false,
                    });
                    self.selected_marker_idx = Some(map.markers.len() - 1);
                    self.dirty_maps.insert(active_id, true);
                }
                return;
            }

            if let Some(hit_idx) = self.hit_test_marker(pos, screen_size) {
                self.push_undo();
                self.selected_marker_idx = Some(hit_idx);
                self.dragging_marker_idx = Some(hit_idx);
                self.panel_tab = PanelTab::Editor;
            } else {
                let inner = map_rect.shrink(14.0);
                if !inner.contains(pos) {
                    self.frame_drag = Some((FrameDragMode::Move, pos, map_rect));
                } else {
                    self.selected_marker_idx = None;
                }
            }
        }
    }

    fn hit_test_marker(&self, pos: Pos2, screen_size: Vec2) -> Option<usize> {
        let map = self.active_map_data()?;
        let hit_radius = (9.5 * self.config.dot_scale).clamp(10.0, 22.0);
        let mut best: Option<(usize, f32)> = None;
        for (idx, m) in map.markers.iter().enumerate() {
            if !self.config.filters.is_visible(m.kind) {
                continue;
            }
            let mp = self.config.map_rect.norm_to_screen(m.x, m.y, screen_size);
            let dist = mp.distance(pos);
            if dist <= hit_radius && best.map(|b| dist < b.1).unwrap_or(true) {
                best = Some((idx, dist));
            }
        }
        best.map(|b| b.0)
    }

    fn draw_control_panel(&mut self, ctx: &egui::Context) {
        let screen_size = ctx.screen_rect().size();
        let mut should_exit = false;

        egui::Window::new("HMap 2.10 · 猎杀对决战术地图控制面板")
            .default_pos(Pos2::new(20.0, 20.0))
            .default_width(390.0)
            .min_width(360.0)
            .max_height((screen_size.y - 40.0).max(460.0))
            .resizable(true)
            .collapsible(true)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(BG_WINDOW)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                // 1. Unified map switcher strip
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for map_id in MapId::ALL {
                        let selected = self.config.active_map == map_id;
                        let key_name = self.config.hotkeys.map_key(map_id).display_name();
                        let btn = egui::Button::new(
                            RichText::new(format!("[{}] {}", key_name, map_id.name_zh()))
                                .size(12.0)
                                .color(if selected { Color32::WHITE } else { TEXT_PRIMARY }),
                        )
                        .fill(if selected { ACCENT_CRIMSON } else { BG_CARD_ALT })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if selected { ACCENT_CRIMSON } else { BORDER_SUBTLE },
                        ))
                        .corner_radius(CornerRadius::same(6));
                        if ui.add(btn).clicked() {
                            self.switch_map(map_id, "手动切换");
                        }
                    }
                });

                ui.add_space(8.0);

                // 2. Unified top navigation tabs inside this single control panel
                egui::Frame::NONE
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(4))
                    .show(ui, |ui| {
                        ui.columns(4, |cols| {
                            let tabs = [
                                (PanelTab::Points, "点位控制"),
                                (PanelTab::Hotkeys, "快捷键"),
                                (PanelTab::Calibration, "位置校准"),
                                (PanelTab::Editor, "点位编辑"),
                            ];
                            for (i, (tab, title)) in tabs.into_iter().enumerate() {
                                let active = self.panel_tab == tab;
                                let btn = egui::Button::new(
                                    RichText::new(title)
                                        .size(12.5)
                                        .color(if active { Color32::WHITE } else { TEXT_MUTED }),
                                )
                                .fill(if active {
                                    BG_CARD_ALT
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if active {
                                    Stroke::new(1.0_f32, ACCENT_CRIMSON)
                                } else {
                                    Stroke::NONE
                                })
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(cols[i].available_width(), 26.0));
                                if cols[i].add(btn).clicked() {
                                    self.panel_tab = tab;
                                    if tab != PanelTab::Hotkeys {
                                        self.recording_hotkey = None;
                                    }
                                }
                            }
                        });
                    });

                ui.add_space(10.0);

                // 3. Main scrollable tab body
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height((screen_size.y - 220.0).max(280.0))
                    .show(ui, |ui| match self.panel_tab {
                        PanelTab::Points => self.ui_tab_points(ui),
                        PanelTab::Hotkeys => self.ui_tab_hotkeys(ui),
                        PanelTab::Calibration => self.ui_tab_calibration(ui, screen_size),
                        PanelTab::Editor => self.ui_tab_editor(ui),
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                // 4. Unified footer actions
                let has_unsaved = self.dirty_config || self.dirty_maps.values().any(|&d| d);
                let panel_key = self.config.hotkeys.toggle_control_panel.display_name();
                let exit_key = self.config.hotkeys.exit_app.display_name();
                let show_key = self.config.hotkeys.show_overlay.display_name();

                ui.horizontal_wrapped(|ui| {
                    let save_text = if has_unsaved { "保存修改 *" } else { "保存配置" };
                    let save_btn = egui::Button::new(
                        RichText::new(save_text).color(Color32::WHITE),
                    )
                    .fill(if has_unsaved { ACCENT_CRIMSON } else { BG_CARD_ALT })
                    .corner_radius(CornerRadius::same(6));
                    if ui.add(save_btn).clicked() {
                        self.save_all();
                    }

                    if ui
                        .add(
                            egui::Button::new("重载")
                                .fill(BG_CARD_ALT)
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        self.reload_all();
                    }

                    if ui
                        .add(
                            egui::Button::new(format!("进入游戏穿透 ({panel_key})"))
                                .fill(BG_CARD_ALT)
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        self.recording_hotkey = None;
                        self.panel_open = false;
                        self.set_toast(format!(
                            "已进入游戏穿透覆盖模式 — 按住 {show_key} 显示点位 · 按 {panel_key} 重新呼出面板"
                        ));
                    }

                    if ui
                        .add(
                            egui::Button::new(format!("退出 ({exit_key})"))
                                .fill(BG_CARD_ALT)
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        should_exit = true;
                    }
                });
            });

        if should_exit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn ui_tab_points(&mut self, ui: &mut Ui) {
        // Unified dot size row matching the reference screenshot:
        // 点位大小  [ - ]  [ 1.35 ]  [ + ]  全局缩放
        ui.horizontal(|ui| {
            ui.label(RichText::new("点位大小").color(TEXT_MUTED).size(13.0));
            ui.add_space(4.0);

            let minus_btn = egui::Button::new(RichText::new("－").size(14.0).color(TEXT_PRIMARY))
                .fill(BG_CARD_ALT)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(30.0, 28.0));
            if ui.add(minus_btn).clicked() {
                self.config.dot_scale = (self.config.dot_scale - 0.05).clamp(0.4, 3.0);
                self.dirty_config = true;
            }

            let val_frame = egui::Frame::NONE
                .fill(BG_CARD_ALT)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 5));
            val_frame.show(ui, |ui| {
                let mut scale = self.config.dot_scale;
                let resp = ui.add(
                    egui::DragValue::new(&mut scale)
                        .speed(0.02)
                        .range(0.40..=3.00)
                        .fixed_decimals(2),
                );
                if resp.changed() {
                    self.config.dot_scale = scale;
                    self.dirty_config = true;
                }
            });

            let plus_btn = egui::Button::new(RichText::new("＋").size(14.0).color(TEXT_PRIMARY))
                .fill(BG_CARD_ALT)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(30.0, 28.0));
            if ui.add(plus_btn).clicked() {
                self.config.dot_scale = (self.config.dot_scale + 0.05).clamp(0.4, 3.0);
                self.dirty_config = true;
            }

            ui.add_space(4.0);
            ui.label(RichText::new("全局缩放").color(TEXT_MUTED).size(12.0));
        });

        ui.add_space(8.0);

        // Compact opacity & trigger mode card
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                let show_key = self.config.hotkeys.show_overlay.display_name();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("触发方式").color(TEXT_MUTED).size(12.0));
                    if ui
                        .radio_value(
                            &mut self.config.trigger_mode,
                            TriggerMode::HoldTab,
                            format!("长按 {show_key}"),
                        )
                        .changed()
                    {
                        self.dirty_config = true;
                    }
                    if ui
                        .radio_value(
                            &mut self.config.trigger_mode,
                            TriggerMode::ToggleTab,
                            format!("点按 {show_key}"),
                        )
                        .changed()
                    {
                        self.dirty_config = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("透明度   ").color(TEXT_MUTED).size(12.0));
                    if ui
                        .add(
                            egui::Slider::new(&mut self.config.opacity, 0.25..=1.0)
                                .fixed_decimals(2),
                        )
                        .changed()
                    {
                        self.dirty_config = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .checkbox(&mut self.config.filters.show_compounds, "据点名称")
                        .changed()
                    {
                        self.dirty_config = true;
                    }
                    if ui
                        .checkbox(&mut self.config.filters.show_labels, "点位文字")
                        .changed()
                    {
                        self.dirty_config = true;
                    }
                    if ui
                        .checkbox(&mut self.config.filters.show_hud_badge, "顶部状态栏")
                        .changed()
                    {
                        self.dirty_config = true;
                    }
                });
            });

        ui.add_space(10.0);

        // Category section header (matching screenshot: "点位类别" ... "12 类")
        ui.horizontal(|ui| {
            ui.label(RichText::new("点位类别").color(TEXT_PRIMARY).strong().size(13.5));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} 类", MarkerKind::ALL.len() + 1))
                        .color(TEXT_MUTED)
                        .size(12.0),
                );
                if ui.small_button("全关").clicked() {
                    for kind in MarkerKind::ALL {
                        self.config.filters.set_visible(kind, false);
                    }
                    self.dirty_config = true;
                }
                if ui.small_button("重置RGB").clicked() {
                    self.config.colors = MarkerColorConfig::default();
                    self.dirty_config = true;
                    self.set_toast("已恢复全部点位默认 RGB 颜色");
                }
            });
        });

        ui.add_space(5.0);

        // Count markers per kind on active map
        let mut counts: HashMap<MarkerKind, usize> = HashMap::new();
        if let Some(map) = self.active_map_data() {
            for m in &map.markers {
                *counts.entry(m.kind).or_insert(0) += 1;
            }
        }

        // Unified dark rounded card with capsule slider switches + clickable RGB color dots
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                // Row 0: Convenience master switch for XP envelope spots (猎塔/瞭望塔/军械库)
                let mut xp_on = self.config.filters.is_xp_group_enabled();
                let xp_count = counts.get(&MarkerKind::Armory).copied().unwrap_or(0)
                    + counts.get(&MarkerKind::HuntingTower).copied().unwrap_or(0)
                    + counts.get(&MarkerKind::Watchtower).copied().unwrap_or(0);
                ui.horizontal(|ui| {
                    if toggle_switch(ui, &mut xp_on).changed() {
                        self.config.filters.set_xp_group(xp_on);
                        self.dirty_config = true;
                    }
                    ui.add_space(4.0);
                    let (swatch_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    draw_ui_swatch_dot(ui.painter(), swatch_rect.center(), [250, 208, 72], 7.0);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("可刷经验点（猎塔/瞭望塔/军械库）")
                            .color(if xp_on { TEXT_PRIMARY } else { TEXT_MUTED })
                            .size(13.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{xp_count}"))
                                .color(TEXT_MUTED)
                                .size(11.5),
                        );
                    });
                });

                // Rows 1..11: Each real MarkerKind with toggle slider + solid RGB dot + inline RGB editor
                for kind in MarkerKind::ALL {
                    draw_row_divider(ui);

                    let mut on = self.config.filters.is_visible(kind);
                    let rgb = self.config.colors.rgb(kind);
                    let count = counts.get(&kind).copied().unwrap_or(0);
                    let is_expanded = self.expanded_color_kind == Some(kind);

                    ui.horizontal(|ui| {
                        if toggle_switch(ui, &mut on).changed() {
                            self.config.filters.set_visible(kind, on);
                            self.dirty_config = true;
                        }
                        ui.add_space(4.0);

                        // Clickable solid color dot to expand/collapse RGB sliders
                        let (swatch_rect, swatch_resp) =
                            ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                        draw_ui_swatch_dot(ui.painter(), swatch_rect.center(), rgb, 7.2);
                        if swatch_resp
                            .on_hover_text("点击调节该类别的 RGB 颜色")
                            .clicked()
                        {
                            self.expanded_color_kind = if is_expanded { None } else { Some(kind) };
                        }

                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(kind.label_zh())
                                .color(if on { TEXT_PRIMARY } else { TEXT_MUTED })
                                .size(13.0),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let rgb_btn = egui::Button::new(
                                RichText::new(if is_expanded { "收起" } else { "RGB" })
                                    .size(11.0)
                                    .color(if is_expanded {
                                        Color32::WHITE
                                    } else {
                                        TEXT_MUTED
                                    }),
                            )
                            .fill(if is_expanded {
                                ACCENT_CRIMSON
                            } else {
                                BG_CARD_ALT
                            })
                            .corner_radius(CornerRadius::same(4))
                            .min_size(Vec2::new(38.0, 20.0));
                            if ui.add(rgb_btn).clicked() {
                                self.expanded_color_kind =
                                    if is_expanded { None } else { Some(kind) };
                            }
                            ui.label(
                                RichText::new(format!("{count}"))
                                    .color(TEXT_MUTED)
                                    .size(11.5),
                            );
                        });
                    });

                    // Inline RGB color picker drawer when expanded
                    if self.expanded_color_kind == Some(kind) {
                        ui.add_space(4.0);
                        egui::Frame::NONE
                            .fill(BG_CARD_ALT)
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                let rgb_mut = self.config.colors.rgb_mut(kind);
                                let mut r = rgb_mut[0];
                                let mut g = rgb_mut[1];
                                let mut b = rgb_mut[2];
                                let mut changed = false;

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("R")
                                            .color(Color32::from_rgb(248, 113, 113))
                                            .strong(),
                                    );
                                    changed |= ui
                                        .add(egui::Slider::new(&mut r, 0..=255).integer())
                                        .changed();
                                });
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("G")
                                            .color(Color32::from_rgb(74, 222, 128))
                                            .strong(),
                                    );
                                    changed |= ui
                                        .add(egui::Slider::new(&mut g, 0..=255).integer())
                                        .changed();
                                });
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("B")
                                            .color(Color32::from_rgb(96, 165, 250))
                                            .strong(),
                                    );
                                    changed |= ui
                                        .add(egui::Slider::new(&mut b, 0..=255).integer())
                                        .changed();
                                });

                                if changed {
                                    *rgb_mut = [r, g, b];
                                    self.dirty_config = true;
                                }

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "#{:02X}{:02X}{:02X}  ({}, {}, {})",
                                            r, g, b, r, g, b
                                        ))
                                        .color(TEXT_MUTED)
                                        .monospace()
                                        .size(11.5),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("恢复默认色").clicked() {
                                            *self.config.colors.rgb_mut(kind) = kind.default_rgb();
                                            self.dirty_config = true;
                                        }
                                    });
                                });
                            });
                    }
                }
            });
    }

    fn ui_tab_hotkeys(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("自定义快捷键").color(TEXT_PRIMARY).strong().size(13.5));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("恢复默认快捷键").clicked() {
                    self.config.hotkeys = HotkeyConfig::default();
                    self.recording_hotkey = None;
                    self.dirty_config = true;
                    self.set_toast("已恢复全部默认快捷键");
                }
            });
        });
        ui.label(
            RichText::new("点击右侧按键按钮即可直接按键录制（支持键盘及鼠标侧键），按 Esc 取消录制。")
                .color(TEXT_MUTED)
                .size(11.5),
        );
        ui.add_space(6.0);

        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                for (i, action) in HotkeyAction::ALL.into_iter().enumerate() {
                    if i > 0 {
                        draw_row_divider(ui);
                    }
                    let current = self.config.hotkeys.get(action);
                    let is_recording = self.recording_hotkey == Some(action);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(action.label_zh())
                                .color(TEXT_PRIMARY)
                                .size(12.5),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            // Backup dropdown picker
                            egui::ComboBox::from_id_salt(("hk_combo", i))
                                .width(22.0)
                                .selected_text("")
                                .show_ui(ui, |ui| {
                                    for &k in KeyCode::ALL {
                                        if ui
                                            .selectable_label(current == k, k.display_name())
                                            .clicked()
                                        {
                                            self.recording_hotkey = None;
                                            self.assign_hotkey(action, k);
                                        }
                                    }
                                });

                            let btn_label = if is_recording {
                                "请按键... (Esc)".to_string()
                            } else {
                                current.display_name().to_string()
                            };
                            let btn = egui::Button::new(
                                RichText::new(btn_label)
                                    .size(12.0)
                                    .color(if is_recording {
                                        Color32::WHITE
                                    } else {
                                        TEXT_PRIMARY
                                    }),
                            )
                            .fill(if is_recording {
                                ACCENT_CRIMSON
                            } else {
                                BG_CARD_ALT
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if is_recording {
                                    ACCENT_CRIMSON
                                } else {
                                    BORDER_SUBTLE
                                },
                            ))
                            .corner_radius(CornerRadius::same(5))
                            .min_size(Vec2::new(92.0, 24.0));

                            if ui.add(btn).clicked() {
                                if is_recording {
                                    self.recording_hotkey = None;
                                    self.recording_wait_release = false;
                                } else {
                                    self.recording_hotkey = Some(action);
                                    self.recording_wait_release = true;
                                }
                            }
                        });
                    });
                }
            });
    }

    fn ui_tab_calibration(&mut self, ui: &mut Ui, screen_size: Vec2) {
        ui.label(
            RichText::new("可直接拖拽屏幕上红色地图框与四个角点，将 16 个据点网格对准游戏内 Tab 地图。")
                .color(TEXT_MUTED)
                .size(11.5),
        );
        ui.add_space(6.0);

        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.label(RichText::new("屏幕比例预设").color(TEXT_PRIMARY).strong());
                ui.horizontal(|ui| {
                    if ui.button("16:9 标准").clicked() {
                        self.config.map_rect = MapRect::preset_16_9();
                        self.dirty_config = true;
                    }
                    if ui.button("16:10").clicked() {
                        self.config.map_rect = MapRect::preset_16_10();
                        self.dirty_config = true;
                    }
                    if ui.button("21:9 带鱼屏").clicked() {
                        self.config.map_rect = MapRect::preset_21_9();
                        self.dirty_config = true;
                    }
                });

                if ui
                    .checkbox(&mut self.config.lock_square, "锁定 1:1 正方形地图框")
                    .changed()
                {
                    if self.config.lock_square {
                        self.config.map_rect.enforce_square(screen_size);
                    }
                    self.dirty_config = true;
                }

                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label("左偏移 X");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.config.map_rect.x, 0.0..=0.8)
                                .fixed_decimals(4),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("上偏移 Y");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.config.map_rect.y, 0.0..=0.8)
                                .fixed_decimals(4),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("宽度 W  ");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.config.map_rect.width, 0.15..=1.0)
                                .fixed_decimals(4),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("高度 H  ");
                    if ui
                        .add(
                            egui::Slider::new(&mut self.config.map_rect.height, 0.15..=1.0)
                                .fixed_decimals(4),
                        )
                        .changed()
                    {
                        if self.config.lock_square {
                            self.config.map_rect.enforce_square(screen_size);
                        }
                        changed = true;
                    }
                });
                if changed {
                    self.config.map_rect.clamp();
                    self.dirty_config = true;
                }
            });

        ui.add_space(8.0);

        // Auto-detection card
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if toggle_switch(ui, &mut self.config.auto_detect.enabled).changed() {
                        self.dirty_config = true;
                    }
                    ui.label(
                        RichText::new("长按地图键自动识别当前地图")
                            .color(TEXT_PRIMARY)
                            .strong(),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("匹配阈值").color(TEXT_MUTED));
                    if ui
                        .add(
                            egui::Slider::new(
                                &mut self.config.auto_detect.min_confidence,
                                0.55..=0.95,
                            )
                            .fixed_decimals(2),
                        )
                        .changed()
                    {
                        self.dirty_config = true;
                    }
                });

                let active_id = self.config.active_map;
                let fp_count = self
                    .maps
                    .get(&active_id)
                    .map(|m| m.fingerprints.len())
                    .unwrap_or(0);
                let cap_key = self.config.hotkeys.capture_fingerprint.display_name();
                ui.label(
                    RichText::new(format!(
                        "[{}] 当前指纹样本: {} 份（已内置基准指纹，局内按 {} 可追加实时校准样本）",
                        active_id.name_zh(),
                        fp_count,
                        cap_key
                    ))
                    .color(TEXT_MUTED)
                    .size(11.5),
                );

                ui.horizontal_wrapped(|ui| {
                    if ui.button("立即采集屏幕指纹").clicked() {
                        self.pending_clean_capture =
                            Some((2, PendingCapture::LearnFingerprint(active_id)));
                    }
                    if ui.button("从参考底图生成指纹").clicked() {
                        if let Some(path) = storage::find_background_image(
                            &self.base_dir,
                            &self.config.custom_background_dir,
                            active_id,
                        ) {
                            match fingerprint_from_image_file(&path, "参考底图生成") {
                                Ok(fp) => {
                                    if let Some(map) = self.maps.get_mut(&active_id) {
                                        map.fingerprints.push(fp);
                                        self.dirty_maps.insert(active_id, true);
                                        self.set_toast(format!(
                                            "已从底图生成 [{}] 地图指纹",
                                            active_id.name_zh()
                                        ));
                                    }
                                }
                                Err(err) => self.set_toast(format!("读取底图失败: {err}")),
                            }
                        } else {
                            self.set_toast(format!(
                                "未找到 data/backgrounds/{}.png（或 .jpg/.webp）",
                                active_id.slug()
                            ));
                        }
                    }
                    if fp_count > 0 && ui.button("清空样本").clicked() {
                        if let Some(map) = self.maps.get_mut(&active_id) {
                            map.fingerprints.clear();
                            self.dirty_maps.insert(active_id, true);
                            self.set_toast("已清空当前地图的自动识别样本");
                        }
                    }
                });
            });

        ui.add_space(8.0);
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.label(RichText::new("离线参考底图预览（可选）").color(TEXT_PRIMARY).strong());
                ui.label(
                    RichText::new(format!(
                        "把地图图片放入 data/backgrounds/{}.png 可离线对照微调",
                        self.config.active_map.slug()
                    ))
                    .color(TEXT_MUTED)
                    .size(11.5),
                );
                ui.checkbox(&mut self.show_bg_preview, "控制面板打开时显示参考底图");
                if self.show_bg_preview {
                    ui.horizontal(|ui| {
                        ui.label("底图透明度");
                        ui.add(egui::Slider::new(&mut self.bg_preview_opacity, 0.15..=1.0));
                    });
                }
                if ui.button("刷新底图缓存").clicked() {
                    self.bg_textures.clear();
                }
            });
    }

    fn ui_tab_editor(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.editor_tool,
                EditorTool::SelectDrag,
                "选择 / 拖拽点位",
            );
            ui.selectable_value(
                &mut self.editor_tool,
                EditorTool::PlaceMarker,
                "点击新增点位",
            );
        });
        ui.label(
            RichText::new("Shift+左键随时新增 · 右键点位删除 · Ctrl+Z 撤销")
                .color(TEXT_MUTED)
                .size(11.5),
        );

        ui.add_space(6.0);
        ui.label(RichText::new("新增点位类别").color(TEXT_PRIMARY).strong());
        ui.horizontal_wrapped(|ui| {
            for kind in MarkerKind::ALL {
                let selected = self.place_kind == kind;
                let color = self.config.colors.color32(kind);
                let btn = egui::Button::new(
                    RichText::new(format!("● {}", kind.label_zh()))
                        .size(12.0)
                        .color(if selected { Color32::WHITE } else { color }),
                )
                .fill(if selected { ACCENT_CRIMSON } else { BG_CARD_ALT })
                .corner_radius(CornerRadius::same(5));
                if ui.add(btn).clicked() {
                    self.place_kind = kind;
                }
            }
        });

        ui.add_space(8.0);
        let active_id = self.config.active_map;
        if let Some(idx) = self.selected_marker_idx {
            let mut delete_requested = false;
            let mut modified = false;

            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    if let Some(map) = self.maps.get_mut(&active_id) {
                        if let Some(marker) = map.markers.get_mut(idx) {
                            ui.label(
                                RichText::new(format!("已选中点位 (#{})", idx + 1))
                                    .color(TEXT_PRIMARY)
                                    .strong(),
                            );
                            ui.horizontal(|ui| {
                                ui.label("类别");
                                egui::ComboBox::from_id_salt("marker_kind_combo")
                                    .selected_text(marker.kind.label_zh())
                                    .show_ui(ui, |ui| {
                                        for kind in MarkerKind::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut marker.kind,
                                                    kind,
                                                    kind.label_zh(),
                                                )
                                                .changed()
                                            {
                                                modified = true;
                                            }
                                        }
                                    });
                            });
                            ui.horizontal(|ui| {
                                ui.label("名称");
                                if ui.text_edit_singleline(&mut marker.label).changed() {
                                    modified = true;
                                }
                            });
                            let mut note_str = marker.note.clone().unwrap_or_default();
                            ui.horizontal(|ui| {
                                ui.label("备注");
                                if ui.text_edit_singleline(&mut note_str).changed() {
                                    marker.note = if note_str.trim().is_empty() {
                                        None
                                    } else {
                                        Some(note_str)
                                    };
                                    modified = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("坐标");
                                modified |= ui
                                    .add(
                                        egui::DragValue::new(&mut marker.x)
                                            .speed(0.002)
                                            .range(0.0..=1.0)
                                            .prefix("X: "),
                                    )
                                    .changed();
                                modified |= ui
                                    .add(
                                        egui::DragValue::new(&mut marker.y)
                                            .speed(0.002)
                                            .range(0.0..=1.0)
                                            .prefix("Y: "),
                                    )
                                    .changed();
                            });
                            if ui.button("删除该点位").clicked() {
                                delete_requested = true;
                            }
                        } else {
                            self.selected_marker_idx = None;
                        }
                    }
                });

            if modified {
                self.dirty_maps.insert(active_id, true);
            }
            if delete_requested {
                self.push_undo();
                if let Some(map) = self.maps.get_mut(&active_id) {
                    if idx < map.markers.len() {
                        map.markers.remove(idx);
                        self.dirty_maps.insert(active_id, true);
                        self.selected_marker_idx = None;
                    }
                }
            }
        } else {
            ui.label(
                RichText::new("在地图上点击任意圆点即可选中、拖拽位置或编辑属性。")
                    .color(TEXT_MUTED)
                    .size(12.0),
            );
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.undo_stack.is_empty(), egui::Button::new("撤销 (Ctrl+Z)"))
                .clicked()
            {
                self.perform_undo();
            }
            if ui.button("恢复当前地图 2.10 默认点位").clicked() {
                match storage::reset_map_to_default(&self.base_dir, active_id) {
                    Ok(fresh) => {
                        self.maps.insert(active_id, fresh);
                        self.dirty_maps.insert(active_id, false);
                        self.selected_marker_idx = None;
                        self.set_toast(format!("已恢复 [{}] 2.10 默认点位", active_id.name_zh()));
                    }
                    Err(err) => self.set_toast(format!("恢复失败: {err}")),
                }
            }
        });
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some((msg, until)) = self.toast_message.clone() else {
            return;
        };
        if Instant::now() > until {
            self.toast_message = None;
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            Order::Tooltip,
            egui::Id::new("hmap_toast"),
        ));
        let screen = ctx.screen_rect();
        let galley = painter.layout_no_wrap(msg, FontId::proportional(13.0), TEXT_PRIMARY);
        let pad = Vec2::new(14.0, 8.0);
        let size = galley.size() + pad * 2.0;
        let rect =
            Rect::from_center_size(Pos2::new(screen.center().x, screen.min.y + 34.0), size);
        painter.rect_filled(
            rect,
            CornerRadius::same(7),
            Color32::from_rgba_unmultiplied(15, 19, 26, 238),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.2_f32, ACCENT_CRIMSON),
            StrokeKind::Inside,
        );
        painter.galley(rect.min + pad, galley, Color32::WHITE);
    }
}

impl eframe::App for HMapApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Handle clean hidden-frame screen capture for fingerprints / auto-detect
        if let Some((remaining_frames, action)) = self.pending_clean_capture.clone() {
            if remaining_frames > 0 {
                self.pending_clean_capture = Some((remaining_frames - 1, action));
                ctx.request_repaint();
                return;
            } else {
                self.pending_clean_capture = None;
                self.execute_capture_action(ctx, action);
            }
        }

        if self.panel_open && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
            self.perform_undo();
        }

        // If recording a new custom hotkey, suspend global hotkey actions so binding never fires accidentally
        let recording = self.handle_hotkey_recording(ctx);
        let events = if recording {
            HotkeyEvents::default()
        } else {
            self.poll_hotkeys(ctx)
        };

        if events.exit_app_pressed {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if events.map_stillwater_pressed {
            self.switch_map(MapId::StillwaterBayou, "手动切换");
        }
        if events.map_lawson_pressed {
            self.switch_map(MapId::LawsonDelta, "手动切换");
        }
        if events.map_desalle_pressed {
            self.switch_map(MapId::DeSalle, "手动切换");
        }
        if events.map_mammons_pressed {
            self.switch_map(MapId::MammonsGulch, "手动切换");
        }
        if events.toggle_xp_group_pressed {
            let next = !self.config.filters.is_xp_group_enabled();
            self.config.filters.set_xp_group(next);
            self.dirty_config = true;
            self.set_toast(if next {
                "可刷经验点（猎塔/瞭望塔/军械库）: 已开启"
            } else {
                "可刷经验点（猎塔/瞭望塔/军械库）: 已关闭"
            });
        }
        if events.capture_fingerprint_pressed {
            let active_id = self.config.active_map;
            self.pending_clean_capture = Some((2, PendingCapture::LearnFingerprint(active_id)));
            ctx.request_repaint();
            return;
        }
        if events.toggle_auto_detect_pressed {
            self.config.auto_detect.enabled = !self.config.auto_detect.enabled;
            self.dirty_config = true;
            self.set_toast(if self.config.auto_detect.enabled {
                "自动识别地图: 已开启"
            } else {
                "自动识别地图: 已关闭"
            });
        }
        if events.toggle_control_panel_pressed {
            self.panel_open = !self.panel_open;
            let show_key = self.config.hotkeys.show_overlay.display_name();
            let panel_key = self.config.hotkeys.toggle_control_panel.display_name();
            self.set_toast(if self.panel_open {
                format!("已打开控制面板 ({panel_key} 返回游戏穿透覆盖)")
            } else {
                format!("已返回游戏穿透覆盖模式 — 按住 {show_key} 显示点位")
            });
        }
        if events.lock_overlay_pressed {
            self.locked_visible = !self.locked_visible;
            let show_key = self.config.hotkeys.show_overlay.display_name();
            let lock_key = self.config.hotkeys.lock_overlay.display_name();
            self.set_toast(if self.locked_visible {
                format!("覆盖层已锁定常显 ({lock_key} 解锁)")
            } else {
                format!("覆盖层已恢复 {show_key} 触发")
            });
        }

        if events.show_overlay_pressed {
            if self.config.trigger_mode == TriggerMode::ToggleTab {
                self.overlay_toggled_visible = !self.overlay_toggled_visible;
            }
            if self.config.auto_detect.enabled && self.has_any_fingerprints() {
                let cooldown_ok = self
                    .last_detect_at
                    .map(|t| {
                        t.elapsed() >= Duration::from_millis(self.config.auto_detect.cooldown_ms)
                    })
                    .unwrap_or(true);
                if cooldown_ok {
                    self.pending_detect_at = Some(
                        Instant::now() + Duration::from_millis(self.config.auto_detect.delay_ms),
                    );
                }
            }
        }
        if events.show_overlay_released {
            self.pending_detect_at = None;
        }

        let overlay_active = self.panel_open
            || self.locked_visible
            || match self.config.trigger_mode {
                TriggerMode::HoldTab => {
                    events.show_overlay_down
                        || self.check_key_down(ctx, self.config.hotkeys.show_overlay)
                }
                TriggerMode::ToggleTab => self.overlay_toggled_visible,
            };

        if overlay_active && !self.panel_open {
            if let Some(target_time) = self.pending_detect_at {
                if Instant::now() >= target_time {
                    self.pending_detect_at = None;
                    self.pending_clean_capture = Some((1, PendingCapture::AutoDetect));
                    ctx.request_repaint();
                    return;
                }
            }
        }

        self.sync_passthrough(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |_ui| {});

        if overlay_active {
            let screen_rect = ctx.screen_rect();
            self.draw_map_canvas(ctx, screen_rect);
        }

        if self.panel_open {
            self.draw_control_panel(ctx);
        }

        self.draw_toast(ctx);

        let interval = if self.panel_open || overlay_active || self.recording_hotkey.is_some() {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(25)
        };
        ctx.request_repaint_after(interval);
    }
}

/// Custom animated capsule toggle slider matching the reference dark UI (crimson red ON / slate OFF).
fn toggle_switch(ui: &mut Ui, on: &mut bool) -> Response {
    let desired_size = Vec2::new(38.0, 21.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let radius = rect.height() * 0.5;
        let bg = lerp_color(TOGGLE_OFF_BG, ACCENT_CRIMSON, how_on);
        let bg = if response.hovered() {
            brighten(bg, 14)
        } else {
            bg
        };

        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius.round() as u8), bg);

        let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let center = Pos2::new(circle_x, rect.center().y);
        let knob_color = lerp_color(TOGGLE_OFF_KNOB, TOGGLE_ON_KNOB, how_on);
        ui.painter().circle_filled(center, radius - 3.2, knob_color);
    }

    response
}

fn draw_row_divider(ui: &mut Ui) {
    let available = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(available, 7.0), Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment(
        [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
        Stroke::new(1.0_f32, Color32::from_rgb(30, 37, 49)),
    );
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp_u8 = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(
        lerp_u8(a.r(), b.r()),
        lerp_u8(a.g(), b.g()),
        lerp_u8(a.b(), b.b()),
    )
}

fn brighten(c: Color32, delta: u8) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(delta),
        c.g().saturating_add(delta),
        c.b().saturating_add(delta),
    )
}

fn load_texture_from_path(
    ctx: &egui::Context,
    path: &Path,
    name: &str,
) -> anyhow::Result<TextureHandle> {
    let img = image::open(path)?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Ok(ctx.load_texture(
        format!("bg_{name}"),
        color_image,
        TextureOptions::LINEAR,
    ))
}

fn configure_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_WINDOW;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.extreme_bg_color = Color32::from_rgb(12, 15, 22);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.selection.bg_fill = ACCENT_CRIMSON;
    visuals.widgets.inactive.bg_fill = BG_CARD_ALT;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD_ALT;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 46, 62);
    visuals.widgets.active.bg_fill = ACCENT_CRIMSON;
    ctx.set_visuals(visuals);
}

fn install_cjk_fonts(ctx: &egui::Context) {
    let candidates = [
        "assets/font.ttf",
        "assets/font.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/System/Library/Fonts/PingFang.ttc",
    ];

    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("cjk_fallback".to_owned(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("cjk_fallback".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("cjk_fallback".to_owned());
            ctx.set_fonts(fonts);
            log::info!("Loaded CJK font from {path}");
            return;
        }
    }
    log::warn!("No CJK system font found; place a font at assets/font.ttf if needed");
}
