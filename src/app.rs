use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Order, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
    ViewportCommand,
};

use crate::detector::{
    compute_fingerprint, fingerprint_from_image_file, identify_map, DEFAULT_GRID_SIZE,
};
use crate::icons::{draw_marker, draw_marker_icon, kind_color};
use crate::model::{AppConfig, MapData, MapId, Marker, MarkerKind, MapRect, TriggerMode};
use crate::platform::{self, HotkeyTracker};
use crate::storage;

pub const WINDOW_TITLE: &str = "HMap Overlay";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorTab {
    General,
    Calibration,
    Markers,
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
    tab_toggled_visible: bool,
    locked_visible: bool,
    editor_mode: bool,
    last_passthrough: Option<bool>,
    frame_count: u32,
    passthrough_reassert_frames: u8,

    // Auto-detection & fingerprint learning
    pending_detect_at: Option<Instant>,
    last_detect_at: Option<Instant>,
    pending_clean_capture: Option<(u8, PendingCapture)>,
    detection_badge: String,
    toast_message: Option<(String, Instant)>,

    // Editor state
    editor_tab: EditorTab,
    editor_tool: EditorTool,
    place_kind: MarkerKind,
    place_priority: bool,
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
    pub fn new(cc: &eframe::CreationContext<'_>, start_in_editor: bool) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        configure_visuals(&cc.egui_ctx);

        let base_dir = storage::resolve_base_dir();
        if let Err(err) = storage::ensure_default_files(&base_dir) {
            log::error!("Failed to initialize default files: {err}");
        }

        let config = storage::load_config(&base_dir);
        let maps = storage::load_all_maps(&base_dir);
        let initial_editor = start_in_editor || !platform::is_windows_native();

        let mut app = Self {
            base_dir,
            config,
            maps,
            hotkey_tracker: HotkeyTracker::default(),
            tab_toggled_visible: false,
            locked_visible: false,
            editor_mode: initial_editor,
            last_passthrough: None,
            frame_count: 0,
            passthrough_reassert_frames: 0,
            pending_detect_at: None,
            last_detect_at: None,
            pending_clean_capture: None,
            detection_badge: "手动选择".to_string(),
            toast_message: None,
            editor_tab: EditorTab::General,
            editor_tool: EditorTool::SelectDrag,
            place_kind: MarkerKind::Spawn,
            place_priority: false,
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

        if initial_editor {
            app.set_toast("HMap 已启动 — 可直接校准/编辑点位，按 F8 进入游戏长按 Tab 穿透模式");
        } else {
            app.set_toast("HMap 已启动 — 局内长按 Tab 显示点位 · 按 F8 打开设置 · 按 End 退出");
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
            self.set_toast("已保存配置与地图点位数据");
        } else {
            self.set_toast(format!("保存失败: {}", errors.join("; ")));
        }
    }

    fn reload_all(&mut self) {
        self.config = storage::load_config(&self.base_dir);
        self.maps = storage::load_all_maps(&self.base_dir);
        self.bg_textures.clear();
        self.selected_marker_idx = None;
        self.dirty_config = false;
        self.dirty_maps.clear();
        self.set_toast("已重新加载磁盘上的配置与点位数据");
    }

    fn sync_passthrough(&mut self, ctx: &egui::Context) {
        self.frame_count = self.frame_count.saturating_add(1);
        let desired_passthrough = !self.editor_mode;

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

    fn poll_keys(&mut self, ctx: &egui::Context) -> crate::platform::HotkeyEvents {
        let mut state = platform::poll_global_keys();
        // On non-Windows (or inside Editor Mode when window has focus), also listen to egui keys.
        if !platform::is_windows_native() {
            ctx.input(|i| {
                state.tab = i.key_down(egui::Key::Tab);
                state.f1 = i.key_down(egui::Key::F1);
                state.f2 = i.key_down(egui::Key::F2);
                state.f3 = i.key_down(egui::Key::F3);
                state.f4 = i.key_down(egui::Key::F4);
                state.f5 = i.key_down(egui::Key::F5);
                state.f6 = i.key_down(egui::Key::F6);
                state.f7 = i.key_down(egui::Key::F7);
                state.f8 = i.key_down(egui::Key::F8);
                state.f9 = i.key_down(egui::Key::F9);
                state.end = i.key_down(egui::Key::End);
            });
        }
        self.hotkey_tracker.update(state)
    }

    fn capture_map_region_pixels(&self, ctx: &egui::Context) -> Option<crate::detector::CapturedFrame> {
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
                    // Keep up to 6 recent fingerprints per map.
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

        // Background texture preview in Editor Mode (optional offline editing support)
        let bg_tex = if self.editor_mode && self.show_bg_preview {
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
        } else if self.editor_mode {
            // Subtle dark translucent backing in editor mode so calibration bounds are crystal clear.
            painter.rect_filled(
                map_screen_rect,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(18, 16, 14, 72),
            );
        }

        // Calibration grid & compound labels
        if self.editor_mode || self.config.filters.show_compounds {
            let grid_alpha = if self.editor_mode { 95 } else { 45 };
            let grid_stroke = Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(232, 200, 128, grid_alpha),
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
                        245,
                        230,
                        196,
                        if self.editor_mode { 205 } else { 155 },
                    );
                    painter.text(pos, Align2::CENTER_CENTER, text, font, color);
                }
            }
        }

        // Draw POI markers
        let icon_scale = self.config.icon_scale;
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
                let is_selected = self.editor_mode && selected_idx == Some(idx);
                let is_hovered = self.editor_mode
                    && pointer_pos
                        .map(|p| p.distance(pos) <= 14.0 * icon_scale)
                        .unwrap_or(false);
                draw_marker(
                    &painter,
                    pos,
                    marker,
                    icon_scale,
                    opacity,
                    show_labels || is_selected || is_hovered,
                    is_selected,
                );
            }
        }

        // Subtle HUD status pill above the map square
        if self.config.filters.show_hud_badge || self.editor_mode {
            self.draw_hud_badge(&painter, map_screen_rect);
        }

        // Interactive calibration handles & marker editing overlay
        if self.editor_mode {
            self.draw_editor_interactions(ctx, &painter, screen_size, map_screen_rect);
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

        let mode_str = if self.editor_mode {
            "编辑校准模式"
        } else if self.locked_visible {
            "锁定显示"
        } else {
            &self.detection_badge
        };

        let text = format!(
            "HMap | [{}] {} ({}) · {} · 点位 {}  |  F1-F4 切图 · F6 采样 · F8 编辑 · F9 锁定",
            active_id.hotkey_label(),
            active_id.name_zh(),
            active_id.name_en(),
            mode_str,
            visible_markers
        );

        let font = FontId::proportional(12.0);
        let galley = painter.layout_no_wrap(text, font, Color32::from_rgb(245, 236, 214));
        let pad = Vec2::new(10.0, 5.0);
        let pill_size = galley.size() + pad * 2.0;
        let top_y = (map_rect.min.y - pill_size.y - 6.0).max(6.0);
        let pill_rect = Rect::from_min_size(Pos2::new(map_rect.min.x, top_y), pill_size);

        painter.rect_filled(
            pill_rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(16, 14, 12, 215),
        );
        painter.rect_stroke(
            pill_rect,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(198, 158, 86, 190)),
            StrokeKind::Inside,
        );
        painter.galley(pill_rect.min + pad, galley, Color32::WHITE);

        // Compact icon legend row along the bottom edge of the map box
        let legend_y = (map_rect.max.y + 14.0).min(painter.clip_rect().max.y - 12.0);
        let mut cursor_x = map_rect.min.x + 8.0;
        for kind in MarkerKind::ALL {
            if !self.config.filters.is_visible(kind) {
                continue;
            }
            let icon_center = Pos2::new(cursor_x + 6.0, legend_y);
            draw_marker_icon(painter, icon_center, kind, 6.5, 0.95, false, false);
            let label = painter.layout_no_wrap(
                kind.short_label_zh().to_string(),
                FontId::proportional(11.0),
                Color32::from_rgb(236, 229, 212),
            );
            let text_pos = Pos2::new(cursor_x + 17.0, legend_y - label.size().y * 0.5);
            let bg = Rect::from_min_size(
                Pos2::new(cursor_x - 3.0, legend_y - 10.0),
                Vec2::new(label.size().x + 25.0, 20.0),
            );
            painter.rect_filled(
                bg,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(14, 12, 10, 185),
            );
            draw_marker_icon(painter, icon_center, kind, 6.5, 0.95, false, false);
            painter.galley(text_pos, label, Color32::WHITE);
            cursor_x += bg.width() + 8.0;
        }
    }

    fn draw_editor_interactions(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        screen_size: Vec2,
        map_rect: Rect,
    ) {
        // Draw calibration border & corner handles
        let border_color = if self.editor_tab == EditorTab::Calibration {
            Color32::from_rgb(250, 204, 21)
        } else {
            Color32::from_rgba_unmultiplied(212, 175, 55, 190)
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
            let hrect = Rect::from_center_size(cpos, Vec2::splat(12.0));
            painter.rect_filled(hrect, CornerRadius::same(2), border_color);
            painter.rect_stroke(
                hrect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, Color32::BLACK),
                StrokeKind::Inside,
            );
        }

        // Only process canvas pointer actions if pointer is not over any egui control window.
        if ctx.is_pointer_over_area() {
            return;
        }

        let (pointer_pos, primary_pressed, primary_down, primary_released, secondary_pressed, shift_down) =
            ctx.input(|i| {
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

        // 3. Start corner resize handle drag
        if primary_pressed {
            for &(mode, cpos) in &corners {
                if pos.distance(cpos) <= 12.0 {
                    self.frame_drag = Some((mode, pos, map_rect));
                    return;
                }
            }
        }

        // 4. Right-click a marker to delete it (with Undo)
        if secondary_pressed && map_rect.contains(pos) {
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

        // 5. Left-click inside map rect
        if primary_pressed && map_rect.contains(pos) {
            // Calibration tab: drag anywhere inside the box to move the frame smoothly
            if self.editor_tab == EditorTab::Calibration && !shift_down {
                self.frame_drag = Some((FrameDragMode::Move, pos, map_rect));
                return;
            }

            let placing = self.editor_tool == EditorTool::PlaceMarker || shift_down;
            if placing {
                let (nx, ny) = self.config.map_rect.screen_to_norm(pos, screen_size);
                let compound = self.nearest_compound_name(nx, ny);
                self.push_undo();
                let active_id = self.config.active_map;
                let kind = self.place_kind;
                let priority = self.place_priority;
                if let Some(map) = self.maps.get_mut(&active_id) {
                    let id = storage::next_marker_id(map, kind);
                    let label = match (&compound, priority, kind) {
                        (Some(c), true, MarkerKind::CashRegister) => {
                            format!("{} 金收银机", c.split(" / ").next().unwrap_or(c))
                        }
                        (Some(c), _, _) => {
                            format!(
                                "{} {}",
                                c.split(" / ").next().unwrap_or(c),
                                kind.short_label_zh()
                            )
                        }
                        (None, _, _) => kind.short_label_zh().to_string(),
                    };
                    map.markers.push(Marker {
                        id,
                        kind,
                        x: nx,
                        y: ny,
                        label,
                        compound,
                        note: None,
                        priority,
                    });
                    self.selected_marker_idx = Some(map.markers.len() - 1);
                    self.dirty_maps.insert(active_id, true);
                }
                return;
            }

            // Select or start dragging an existing marker
            if let Some(hit_idx) = self.hit_test_marker(pos, screen_size) {
                self.push_undo();
                self.selected_marker_idx = Some(hit_idx);
                self.dragging_marker_idx = Some(hit_idx);
                self.editor_tab = EditorTab::Markers;
            } else {
                // Drag near border edge to move frame even from other tabs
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
        let hit_radius = 15.0 * self.config.icon_scale.clamp(0.7, 1.8);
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

    fn draw_editor_panel(&mut self, ctx: &egui::Context) {
        let screen_size = ctx.screen_rect().size();
        let mut should_exit = false;

        egui::Window::new("HMap · 猎杀对决地图校准与点位编辑器")
            .default_pos(Pos2::new(24.0, 24.0))
            .default_width(345.0)
            .resizable(true)
            .collapsible(true)
            .show(ctx, |ui| {
                // Top map switcher bar
                ui.horizontal_wrapped(|ui| {
                    for map_id in MapId::ALL {
                        let selected = self.config.active_map == map_id;
                        let label = format!("{} {}", map_id.hotkey_label(), map_id.name_zh());
                        if ui.selectable_label(selected, label).clicked() {
                            self.switch_map(map_id, "手动切换");
                        }
                    }
                });

                ui.separator();

                // Editor tab strip
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.editor_tab, EditorTab::General, "总览与筛选");
                    ui.selectable_value(&mut self.editor_tab, EditorTab::Calibration, "位置校准");
                    ui.selectable_value(&mut self.editor_tab, EditorTab::Markers, "点位编辑");
                });

                ui.separator();

                match self.editor_tab {
                    EditorTab::General => self.ui_tab_general(ui),
                    EditorTab::Calibration => self.ui_tab_calibration(ui, screen_size),
                    EditorTab::Markers => self.ui_tab_markers(ui),
                }

                ui.separator();

                // Bottom persistence & mode controls
                let has_unsaved =
                    self.dirty_config || self.dirty_maps.values().any(|&d| d);
                ui.horizontal_wrapped(|ui| {
                    let save_label = if has_unsaved {
                        "💾 保存修改 *"
                    } else {
                        "💾 保存配置与点位"
                    };
                    if ui.button(save_label).clicked() {
                        self.save_all();
                    }
                    if ui.button("🔄 重载").clicked() {
                        self.reload_all();
                    }
                    if ui.button("🎮 返回穿透覆盖 (F8)").clicked() {
                        self.editor_mode = false;
                        self.set_toast("已进入游戏穿透覆盖模式 — 按住 Tab 显示地图标记");
                    }
                    if ui.button("✖ 退出 (End)").clicked() {
                        should_exit = true;
                    }
                });

                ui.add_space(4.0);
                ui.small("提示：游戏请使用「无边框窗口化」。纯外部置顶透明窗口，不读取内存/不注入 DLL。");
            });

        if should_exit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn ui_tab_general(&mut self, ui: &mut egui::Ui) {
        ui.label("触发方式");
        ui.horizontal(|ui| {
            if ui
                .radio_value(
                    &mut self.config.trigger_mode,
                    TriggerMode::HoldTab,
                    "长按 Tab 显示（默认）",
                )
                .changed()
            {
                self.dirty_config = true;
            }
            if ui
                .radio_value(
                    &mut self.config.trigger_mode,
                    TriggerMode::ToggleTab,
                    "点按 Tab 切换",
                )
                .changed()
            {
                self.dirty_config = true;
            }
        });

        ui.add_space(6.0);
        ui.label("点位图标筛选");
        for kind in MarkerKind::ALL {
            let mut visible = self.config.filters.is_visible(kind);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                draw_marker_icon(ui.painter(), rect.center(), kind, 7.0, 1.0, false, false);
                if ui.checkbox(&mut visible, kind.label_zh()).changed() {
                    self.config.filters.set_visible(kind, visible);
                    self.dirty_config = true;
                }
            });
        }

        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut self.config.filters.show_labels, "常驻文字标签")
                .changed()
            {
                self.dirty_config = true;
            }
            if ui
                .checkbox(&mut self.config.filters.show_compounds, "显示据点名称")
                .changed()
            {
                self.dirty_config = true;
            }
            if ui
                .checkbox(&mut self.config.filters.show_hud_badge, "顶部状态条")
                .changed()
            {
                self.dirty_config = true;
            }
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("图标大小");
            if ui
                .add(egui::Slider::new(&mut self.config.icon_scale, 0.6..=2.0).fixed_decimals(2))
                .changed()
            {
                self.dirty_config = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("透明度  ");
            if ui
                .add(egui::Slider::new(&mut self.config.opacity, 0.25..=1.0).fixed_decimals(2))
                .changed()
            {
                self.dirty_config = true;
            }
        });

        ui.separator();
        ui.label("自动识别当前地图（轻量画面指纹匹配）");
        if ui
            .checkbox(
                &mut self.config.auto_detect.enabled,
                "启用长按 Tab 自动识别 (F7 开关)",
            )
            .changed()
        {
            self.dirty_config = true;
        }
        ui.horizontal(|ui| {
            ui.label("置信度阈值");
            if ui
                .add(
                    egui::Slider::new(&mut self.config.auto_detect.min_confidence, 0.55..=0.95)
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
        ui.small(format!(
            "当前地图 [{}] 已存指纹样本: {} 份（局内按住 Tab 时按 F6 即可一键采样）",
            active_id.name_zh(),
            fp_count
        ));

        ui.horizontal_wrapped(|ui| {
            if ui.button("📷 立即采集屏幕指纹").clicked() {
                // Hide overlay/editor for 2 frames so the captured map image is pristine.
                self.pending_clean_capture = Some((2, PendingCapture::LearnFingerprint(active_id)));
            }
            if ui.button("🖼 从参考底图生成指纹").clicked() {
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
                                    "已从 {} 生成 [{}] 地图指纹",
                                    path.file_name().unwrap_or_default().to_string_lossy(),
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
    }

    fn ui_tab_calibration(&mut self, ui: &mut egui::Ui, screen_size: Vec2) {
        ui.small("提示：可直接拖拽地图黄色方框移动位置，拖拽四个角点缩放大小，对准游戏内 Tab 地图边缘即可。");
        ui.add_space(4.0);

        ui.label("快速比例预设");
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
                .add(egui::Slider::new(&mut self.config.map_rect.x, 0.0..=0.8).fixed_decimals(4))
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label("上偏移 Y");
            changed |= ui
                .add(egui::Slider::new(&mut self.config.map_rect.y, 0.0..=0.8).fixed_decimals(4))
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
            let h_changed = ui
                .add(
                    egui::Slider::new(&mut self.config.map_rect.height, 0.15..=1.0)
                        .fixed_decimals(4),
                )
                .changed();
            if h_changed {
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

        ui.separator();
        ui.label("离线参考底图预览（可选）");
        ui.small(format!(
            "将截图放入 data/backgrounds/{}.png 后可离线精准打点",
            self.config.active_map.slug()
        ));
        ui.checkbox(&mut self.show_bg_preview, "编辑模式显示参考底图");
        if self.show_bg_preview {
            ui.horizontal(|ui| {
                ui.label("底图透明度");
                ui.add(egui::Slider::new(&mut self.bg_preview_opacity, 0.15..=1.0));
            });
        }
        if ui.button("刷新底图缓存").clicked() {
            self.bg_textures.clear();
        }
    }

    fn ui_tab_markers(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.editor_tool,
                EditorTool::SelectDrag,
                "🖱 选择/拖拽点位",
            );
            ui.selectable_value(
                &mut self.editor_tool,
                EditorTool::PlaceMarker,
                "➕ 点击添加点位",
            );
        });
        ui.small("快捷操作：Shift+左键 随时添加点位 · 右键点位直接删除 · Ctrl+Z 撤销");

        ui.add_space(6.0);
        ui.label("新建点位类型");
        ui.horizontal_wrapped(|ui| {
            for kind in MarkerKind::ALL {
                let selected = self.place_kind == kind;
                let color = kind_color(kind, self.place_priority);
                let text = egui::RichText::new(kind.short_label_zh()).color(color);
                if ui.selectable_label(selected, text).clicked() {
                    self.place_kind = kind;
                }
            }
        });
        ui.checkbox(
            &mut self.place_priority,
            "标记为高价值/重点（如金收银机、军械库、密集出生点）",
        );

        ui.separator();

        // Selected marker inspector
        let active_id = self.config.active_map;
        if let Some(idx) = self.selected_marker_idx {
            let mut delete_requested = false;
            let mut modified = false;

            if let Some(map) = self.maps.get_mut(&active_id) {
                if let Some(marker) = map.markers.get_mut(idx) {
                    ui.label(format!("当前选中点位 (#{})", idx + 1));
                    ui.horizontal(|ui| {
                        ui.label("类型");
                        egui::ComboBox::from_id_salt("marker_kind_combo")
                            .selected_text(marker.kind.label_zh())
                            .show_ui(ui, |ui| {
                                for kind in MarkerKind::ALL {
                                    if ui
                                        .selectable_value(&mut marker.kind, kind, kind.label_zh())
                                        .changed()
                                    {
                                        modified = true;
                                    }
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        ui.label("标签");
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
                    if ui
                        .checkbox(&mut marker.priority, "重点高亮外圈")
                        .changed()
                    {
                        modified = true;
                    }
                    if ui.button("🗑 删除该点位").clicked() {
                        delete_requested = true;
                    }
                } else {
                    self.selected_marker_idx = None;
                }
            }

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
            ui.small("在地图上左键点击任意点位可查看/拖拽修改属性。");
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.undo_stack.is_empty(), egui::Button::new("↩ 撤销 (Ctrl+Z)"))
                .clicked()
            {
                self.perform_undo();
            }
            if ui.button("恢复当前地图默认点位").clicked() {
                match storage::reset_map_to_default(&self.base_dir, active_id) {
                    Ok(fresh) => {
                        self.maps.insert(active_id, fresh);
                        self.dirty_maps.insert(active_id, false);
                        self.selected_marker_idx = None;
                        self.set_toast(format!("已恢复 [{}] 默认点位", active_id.name_zh()));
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
        let galley = painter.layout_no_wrap(
            msg,
            FontId::proportional(13.0),
            Color32::from_rgb(252, 245, 224),
        );
        let pad = Vec2::new(14.0, 8.0);
        let size = galley.size() + pad * 2.0;
        let rect = Rect::from_center_size(
            Pos2::new(screen.center().x, screen.min.y + 34.0),
            size,
        );
        painter.rect_filled(
            rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(18, 16, 13, 232),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.2_f32, Color32::from_rgb(228, 184, 92)),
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
        // Handle clean 1-frame hidden capture (so fingerprints contain pure in-game map pixels)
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

        // Handle Ctrl+Z undo inside Editor Mode
        if self.editor_mode && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
            self.perform_undo();
        }

        let events = self.poll_keys(ctx);

        if events.exit_pressed {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if events.f1_pressed {
            self.switch_map(MapId::StillwaterBayou, "手动 F1");
        }
        if events.f2_pressed {
            self.switch_map(MapId::LawsonDelta, "手动 F2");
        }
        if events.f3_pressed {
            self.switch_map(MapId::DeSalle, "手动 F3");
        }
        if events.f4_pressed {
            self.switch_map(MapId::MammonsGulch, "手动 F4");
        }
        if events.f5_pressed {
            // Cycle quick preset: All -> Spawns+Cash -> Spawns Only -> All
            let f = &mut self.config.filters;
            if f.spawn && f.workbench && f.cash_register && f.watchtower && f.cache {
                f.workbench = false;
                f.watchtower = false;
                f.cache = false;
                self.set_toast("筛选切换: 仅出生点 + 收银机");
            } else if f.spawn && f.cash_register && !f.workbench {
                f.cash_register = false;
                self.set_toast("筛选切换: 仅玩家出生点");
            } else {
                f.spawn = true;
                f.workbench = true;
                f.cash_register = true;
                f.watchtower = true;
                f.cache = true;
                self.set_toast("筛选切换: 显示全部固定点位");
            }
            self.dirty_config = true;
        }
        if events.f6_pressed {
            let active_id = self.config.active_map;
            self.pending_clean_capture = Some((2, PendingCapture::LearnFingerprint(active_id)));
            ctx.request_repaint();
            return;
        }
        if events.f7_pressed {
            self.config.auto_detect.enabled = !self.config.auto_detect.enabled;
            self.dirty_config = true;
            self.set_toast(if self.config.auto_detect.enabled {
                "自动识别地图: 已开启"
            } else {
                "自动识别地图: 已关闭"
            });
        }
        if events.f8_pressed {
            self.editor_mode = !self.editor_mode;
            self.set_toast(if self.editor_mode {
                "已进入编辑/校准模式 (F8 返回穿透覆盖)"
            } else {
                "已返回游戏穿透覆盖模式 — 按住 Tab 显示标记"
            });
        }
        if events.f9_pressed {
            self.locked_visible = !self.locked_visible;
            self.set_toast(if self.locked_visible {
                "覆盖层已锁定常显 (F9 解锁)"
            } else {
                "覆盖层已恢复 Tab 触发"
            });
        }

        if events.tab_pressed {
            if self.config.trigger_mode == TriggerMode::ToggleTab {
                self.tab_toggled_visible = !self.tab_toggled_visible;
            }
            if self.config.auto_detect.enabled && self.has_any_fingerprints() {
                let cooldown_ok = self
                    .last_detect_at
                    .map(|t| t.elapsed() >= Duration::from_millis(self.config.auto_detect.cooldown_ms))
                    .unwrap_or(true);
                if cooldown_ok {
                    self.pending_detect_at =
                        Some(Instant::now() + Duration::from_millis(self.config.auto_detect.delay_ms));
                }
            }
        }
        if events.tab_released {
            self.pending_detect_at = None;
        }

        let overlay_active = self.editor_mode
            || self.locked_visible
            || match self.config.trigger_mode {
                TriggerMode::HoldTab => events.tab_down,
                TriggerMode::ToggleTab => self.tab_toggled_visible,
            };

        // Fire scheduled auto-detect after Tab fade-in delay
        if overlay_active && !self.editor_mode {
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

        // Transparent full-screen container
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |_ui| {});

        if overlay_active {
            let screen_rect = ctx.screen_rect();
            self.draw_map_canvas(ctx, screen_rect);
        }

        if self.editor_mode {
            self.draw_editor_panel(ctx);
        }

        self.draw_toast(ctx);

        // Keep CPU overhead near zero while idle, responsive when Tab is held or editing
        let interval = if self.editor_mode || overlay_active {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(25)
        };
        ctx.request_repaint_after(interval);
    }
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
    visuals.window_fill = Color32::from_rgba_unmultiplied(18, 16, 14, 238);
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(176, 141, 78));
    visuals.selection.bg_fill = Color32::from_rgb(142, 104, 44);
    ctx.set_visuals(visuals);
}

/// Probe local/system CJK font files so Chinese map names & UI labels render cleanly without missing-glyph boxes.
fn install_cjk_fonts(ctx: &egui::Context) {
    let candidates = [
        "assets/font.ttf",
        "assets/font.ttc",
        // Windows system Chinese fonts
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        // Linux system CJK fonts
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        // macOS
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
    log::warn!("No CJK system font found; Chinese labels may require placing a font at assets/font.ttf");
}
