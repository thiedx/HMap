use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};

use crate::model::{Marker, MarkerColorConfig, MarkerKind};

fn with_alpha(color: Color32, opacity: f32) -> Color32 {
    let a = ((color.a() as f32) * opacity.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// Choose a crisp contrasting ring color so both very dark dots (e.g. black Spawn dots)
/// and bright dots (e.g. gold Cash Registers) remain cleanly readable on parchment or dark UI.
fn ring_color_for(rgb: [u8; 3]) -> Color32 {
    let luma = 0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32;
    if luma < 75.0 {
        Color32::from_rgba_unmultiplied(245, 247, 250, 235)
    } else {
        Color32::from_rgba_unmultiplied(15, 18, 24, 215)
    }
}

/// Draw a clean solid-color circular dot (matching the unified dot style) with subtle shadow
/// and crisp contrast border.
pub fn draw_color_dot(
    painter: &Painter,
    center: Pos2,
    rgb: [u8; 3],
    radius: f32,
    opacity: f32,
    selected: bool,
) {
    let fill = with_alpha(Color32::from_rgb(rgb[0], rgb[1], rgb[2]), opacity);
    let ring = with_alpha(ring_color_for(rgb), opacity);
    let shadow = with_alpha(Color32::from_rgba_unmultiplied(0, 0, 0, 145), opacity);

    if selected {
        painter.circle_stroke(
            center,
            radius + 4.5,
            Stroke::new(2.0_f32, Color32::WHITE),
        );
        painter.circle_stroke(
            center,
            radius + 2.2,
            Stroke::new(1.5_f32, fill),
        );
    }

    // Soft drop shadow for readability over bright parchment
    painter.circle_filled(center + Vec2::new(0.0, 1.0), radius + 0.8, shadow);
    // Solid RGB dot
    painter.circle_filled(center, radius, fill);
    // Crisp outline ring
    let stroke_w = (radius * 0.22).clamp(1.1, 2.0);
    painter.circle_stroke(center, radius, Stroke::new(stroke_w, ring));
}

/// Draw a solid RGB dot for a marker on the map canvas, plus optional label pill.
pub fn draw_marker(
    painter: &Painter,
    pos: Pos2,
    marker: &Marker,
    colors: &MarkerColorConfig,
    dot_scale: f32,
    opacity: f32,
    show_label: bool,
    selected: bool,
) {
    let base_radius = 5.2 * dot_scale.clamp(0.4, 3.0);
    let rgb = colors.rgb(marker.kind);
    draw_color_dot(painter, pos, rgb, base_radius, opacity, selected);

    if show_label && !marker.label.is_empty() {
        let font = FontId::proportional((11.0 * dot_scale.clamp(0.8, 1.45)).max(9.5));
        let galley = painter.layout_no_wrap(
            marker.label.clone(),
            font,
            with_alpha(Color32::from_rgb(245, 247, 250), opacity),
        );
        let pad = Vec2::new(5.0, 2.0);
        let label_center = pos + Vec2::new(0.0, base_radius + galley.size().y * 0.5 + 4.0);
        let bg_rect = Rect::from_center_size(label_center, galley.size() + pad * 2.0);
        painter.rect_filled(
            bg_rect,
            3.0,
            with_alpha(Color32::from_rgba_unmultiplied(15, 19, 26, 215), opacity),
        );
        painter.galley(bg_rect.min + pad, galley, Color32::WHITE);
    }
}

/// Draw a preview color swatch dot for the UI control panel list.
pub fn draw_ui_swatch_dot(painter: &Painter, center: Pos2, rgb: [u8; 3], radius: f32) {
    let fill = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let luma = 0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32;
    let ring = if luma < 75.0 {
        Color32::from_rgb(235, 240, 248)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 85)
    };
    painter.circle_filled(center, radius, fill);
    painter.circle_stroke(center, radius, Stroke::new(1.4_f32, ring));
}

/// Helper to return a kind's current configured Color32.
pub fn kind_color(colors: &MarkerColorConfig, kind: MarkerKind) -> Color32 {
    colors.color32(kind)
}
