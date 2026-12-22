use std::f32::consts::PI;

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::model::{Marker, MarkerKind};

/// Primary accent color for each marker category.
pub fn kind_color(kind: MarkerKind, priority: bool) -> Color32 {
    match (kind, priority) {
        (MarkerKind::Spawn, true) => Color32::from_rgb(255, 59, 48),
        (MarkerKind::Spawn, false) => Color32::from_rgb(235, 77, 75),
        (MarkerKind::Workbench, true) => Color32::from_rgb(56, 217, 255),
        (MarkerKind::Workbench, false) => Color32::from_rgb(56, 189, 248),
        (MarkerKind::CashRegister, true) => Color32::from_rgb(255, 215, 0),
        (MarkerKind::CashRegister, false) => Color32::from_rgb(245, 190, 45),
        (MarkerKind::Watchtower, true) => Color32::from_rgb(52, 232, 158),
        (MarkerKind::Watchtower, false) => Color32::from_rgb(46, 204, 113),
        (MarkerKind::Cache, true) => Color32::from_rgb(216, 115, 255),
        (MarkerKind::Cache, false) => Color32::from_rgb(179, 128, 255),
    }
}

fn with_alpha(color: Color32, opacity: f32) -> Color32 {
    let a = ((color.a() as f32) * opacity.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// Draw a distinctive, high-contrast Hunt: Showdown tactical vector icon.
/// Each marker type has both a unique color AND a unique geometric badge shape
/// so points remain readable over bright parchment or dark terrain.
pub fn draw_marker_icon(
    painter: &Painter,
    center: Pos2,
    kind: MarkerKind,
    radius: f32,
    opacity: f32,
    priority: bool,
    selected: bool,
) {
    let accent = with_alpha(kind_color(kind, priority), opacity);
    let dark_bg = with_alpha(Color32::from_rgba_unmultiplied(15, 13, 11, 225), opacity);
    let outline_white = with_alpha(Color32::from_rgba_unmultiplied(248, 244, 235, 240), opacity);
    let shadow = with_alpha(Color32::from_rgba_unmultiplied(0, 0, 0, 150), opacity);

    if selected {
        painter.circle_stroke(
            center,
            radius + 5.5,
            Stroke::new(2.2_f32, Color32::from_rgb(255, 255, 255)),
        );
        painter.circle_stroke(
            center,
            radius + 3.0,
            Stroke::new(1.5_f32, accent),
        );
    } else if priority {
        painter.circle_stroke(
            center,
            radius + 2.8,
            Stroke::new(1.4_f32, with_alpha(accent, 0.85)),
        );
    }

    match kind {
        MarkerKind::Spawn => {
            // Crimson circular target crosshair
            painter.circle_filled(center + Vec2::new(0.0, 1.2), radius + 1.5, shadow);
            painter.circle_filled(center, radius, dark_bg);
            painter.circle_stroke(center, radius, Stroke::new(2.0_f32, accent));

            let tick_in = radius * 0.42;
            let tick_out = radius * 0.92;
            let tick_stroke = Stroke::new(1.7_f32, outline_white);
            painter.line_segment(
                [center + Vec2::new(-tick_out, 0.0), center + Vec2::new(-tick_in, 0.0)],
                tick_stroke,
            );
            painter.line_segment(
                [center + Vec2::new(tick_in, 0.0), center + Vec2::new(tick_out, 0.0)],
                tick_stroke,
            );
            painter.line_segment(
                [center + Vec2::new(0.0, -tick_out), center + Vec2::new(0.0, -tick_in)],
                tick_stroke,
            );
            painter.line_segment(
                [center + Vec2::new(0.0, tick_in), center + Vec2::new(0.0, tick_out)],
                tick_stroke,
            );
            painter.circle_filled(center, radius * 0.24, accent);
        }

        MarkerKind::Workbench => {
            // Rounded square badge with crossed tool/blueprint glyph
            let half = radius * 0.92;
            let rect = Rect::from_center_size(center, Vec2::splat(half * 2.0));
            let shadow_rect = rect.translate(Vec2::new(0.0, 1.3));
            painter.rect_filled(shadow_rect, 3.5, shadow);
            painter.rect_filled(rect, 3.0, dark_bg);
            painter.rect_stroke(rect, 3.0, Stroke::new(1.9_f32, accent), egui::StrokeKind::Middle);

            // Stylized workbench anvil / wrench bars
            let s = radius * 0.46;
            let glyph_stroke = Stroke::new(1.8_f32, outline_white);
            painter.line_segment(
                [center + Vec2::new(-s, -s * 0.45), center + Vec2::new(s, -s * 0.45)],
                Stroke::new(2.2_f32, accent),
            );
            painter.line_segment(
                [center + Vec2::new(-s * 0.65, -s * 0.45), center + Vec2::new(-s * 0.65, s * 0.65)],
                glyph_stroke,
            );
            painter.line_segment(
                [center + Vec2::new(s * 0.65, -s * 0.45), center + Vec2::new(s * 0.65, s * 0.65)],
                glyph_stroke,
            );
            painter.line_segment(
                [center + Vec2::new(-s * 0.65, s * 0.15), center + Vec2::new(s * 0.65, s * 0.15)],
                Stroke::new(1.4_f32, outline_white),
            );
        }

        MarkerKind::CashRegister => {
            // Gold diamond badge with bold '$' symbol
            let d = radius * 1.12;
            let diamond = vec![
                center + Vec2::new(0.0, -d),
                center + Vec2::new(d, 0.0),
                center + Vec2::new(0.0, d),
                center + Vec2::new(-d, 0.0),
            ];
            let shadow_pts: Vec<Pos2> = diamond.iter().map(|&p| p + Vec2::new(0.0, 1.4)).collect();
            painter.add(Shape::convex_polygon(shadow_pts, shadow, Stroke::NONE));
            painter.add(Shape::convex_polygon(
                diamond,
                dark_bg,
                Stroke::new(2.0_f32, accent),
            ));
            painter.text(
                center + Vec2::new(0.0, 0.5),
                Align2::CENTER_CENTER,
                "$",
                FontId::proportional((radius * 1.25).max(9.0)),
                if priority { accent } else { outline_white },
            );
        }

        MarkerKind::Watchtower => {
            // Emerald upward triangle watchtower silhouette
            let h = radius * 1.15;
            let w = radius * 1.05;
            let tri = vec![
                center + Vec2::new(0.0, -h),
                center + Vec2::new(w, h * 0.78),
                center + Vec2::new(-w, h * 0.78),
            ];
            let shadow_tri: Vec<Pos2> = tri.iter().map(|&p| p + Vec2::new(0.0, 1.4)).collect();
            painter.add(Shape::convex_polygon(shadow_tri, shadow, Stroke::NONE));
            painter.add(Shape::convex_polygon(
                tri,
                dark_bg,
                Stroke::new(2.0_f32, accent),
            ));
            // Inner tower roof & lookout window
            let inner_s = radius * 0.36;
            painter.line_segment(
                [
                    center + Vec2::new(-inner_s, 0.0),
                    center + Vec2::new(inner_s, 0.0),
                ],
                Stroke::new(1.7_f32, outline_white),
            );
            painter.circle_filled(center + Vec2::new(0.0, -radius * 0.32), radius * 0.16, accent);
            painter.line_segment(
                [
                    center + Vec2::new(-inner_s * 0.65, 0.0),
                    center + Vec2::new(-inner_s * 0.85, radius * 0.52),
                ],
                Stroke::new(1.4_f32, outline_white),
            );
            painter.line_segment(
                [
                    center + Vec2::new(inner_s * 0.65, 0.0),
                    center + Vec2::new(inner_s * 0.85, radius * 0.52),
                ],
                Stroke::new(1.4_f32, outline_white),
            );
        }

        MarkerKind::Cache => {
            // Violet hexagon badge with supply cross / crate icon
            let hex_r = radius * 1.06;
            let hex: Vec<Pos2> = (0..6)
                .map(|i| {
                    let angle = (i as f32) * PI / 3.0 - PI / 6.0;
                    center + Vec2::new(hex_r * angle.cos(), hex_r * angle.sin())
                })
                .collect();
            let shadow_hex: Vec<Pos2> = hex.iter().map(|&p| p + Vec2::new(0.0, 1.4)).collect();
            painter.add(Shape::convex_polygon(shadow_hex, shadow, Stroke::NONE));
            painter.add(Shape::convex_polygon(
                hex,
                dark_bg,
                Stroke::new(2.0_f32, accent),
            ));
            // Inner supply cross
            let c = radius * 0.44;
            let cross_stroke = Stroke::new(2.1_f32, outline_white);
            painter.line_segment(
                [center + Vec2::new(-c, 0.0), center + Vec2::new(c, 0.0)],
                cross_stroke,
            );
            painter.line_segment(
                [center + Vec2::new(0.0, -c), center + Vec2::new(0.0, c)],
                cross_stroke,
            );
        }
    }
}

/// Draw a full marker with optional text pill beneath the icon.
pub fn draw_marker(
    painter: &Painter,
    pos: Pos2,
    marker: &Marker,
    scale: f32,
    opacity: f32,
    show_label: bool,
    selected: bool,
) {
    let base_radius = 9.0 * scale.clamp(0.5, 2.5);
    draw_marker_icon(
        painter,
        pos,
        marker.kind,
        base_radius,
        opacity,
        marker.priority,
        selected,
    );

    if show_label && !marker.label.is_empty() {
        let font = FontId::proportional((11.0 * scale.clamp(0.75, 1.6)).max(9.0));
        let galley = painter.layout_no_wrap(
            marker.label.clone(),
            font,
            with_alpha(Color32::from_rgb(248, 245, 236), opacity),
        );
        let pad = Vec2::new(4.5, 1.8);
        let label_center = pos + Vec2::new(0.0, base_radius + galley.size().y * 0.5 + 4.0);
        let bg_rect = Rect::from_center_size(label_center, galley.size() + pad * 2.0);
        painter.rect_filled(
            bg_rect,
            3.0,
            with_alpha(Color32::from_rgba_unmultiplied(12, 11, 10, 200), opacity),
        );
        painter.galley(bg_rect.min + pad, galley, Color32::WHITE);
    }
}
