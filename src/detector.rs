use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};

use crate::model::{MapData, MapFingerprint, MapId};

/// Default grid dimension (16x16 = 256 cells, 768 RGB bytes) used for map fingerprints.
pub const DEFAULT_GRID_SIZE: usize = 16;

/// Raw RGB24 screen or image capture of the calibrated map region.
#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    /// Packed RGB bytes (length == width * height * 3).
    pub rgb: Vec<u8>,
}

/// Result of matching a screen capture against stored map fingerprints.
#[derive(Debug, Clone)]
pub struct DetectionResult {
    pub map_id: MapId,
    pub confidence: f32,
    pub margin: f32,
    pub matched_label: String,
}

/// Compute a compact downsampled RGB fingerprint from a captured region.
/// Trims a small outer margin (6%) so frame borders and HUD edge text do not bias matching.
pub fn compute_fingerprint(
    frame: &CapturedFrame,
    grid_size: usize,
    label: impl Into<String>,
) -> Option<MapFingerprint> {
    if grid_size == 0 || frame.width < 8 || frame.height < 8 {
        return None;
    }
    let expected_len = (frame.width as usize)
        .checked_mul(frame.height as usize)?
        .checked_mul(3)?;
    if frame.rgb.len() < expected_len {
        return None;
    }

    let margin_x = ((frame.width as f32) * 0.06) as u32;
    let margin_y = ((frame.height as f32) * 0.06) as u32;
    let x0 = margin_x.min(frame.width / 4);
    let y0 = margin_y.min(frame.height / 4);
    let roi_w = (frame.width - 2 * x0).max(1);
    let roi_h = (frame.height - 2 * y0).max(1);

    let mut rgb = Vec::with_capacity(grid_size * grid_size * 3);

    for gy in 0..grid_size {
        let sy_start = y0 + (gy as u32 * roi_h) / grid_size as u32;
        let sy_end = (y0 + ((gy as u32 + 1) * roi_h) / grid_size as u32).max(sy_start + 1);

        for gx in 0..grid_size {
            let sx_start = x0 + (gx as u32 * roi_w) / grid_size as u32;
            let sx_end = (x0 + ((gx as u32 + 1) * roi_w) / grid_size as u32).max(sx_start + 1);

            let mut sum_r: u64 = 0;
            let mut sum_g: u64 = 0;
            let mut sum_b: u64 = 0;
            let mut count: u64 = 0;

            // Step by 2 pixels when regions are large to keep capture-to-match latency < 2ms.
            let step_x = ((sx_end - sx_start) / 16).max(1);
            let step_y = ((sy_end - sy_start) / 16).max(1);

            let mut sy = sy_start;
            while sy < sy_end && sy < frame.height {
                let row_off = (sy as usize) * (frame.width as usize) * 3;
                let mut sx = sx_start;
                while sx < sx_end && sx < frame.width {
                    let idx = row_off + (sx as usize) * 3;
                    sum_r += frame.rgb[idx] as u64;
                    sum_g += frame.rgb[idx + 1] as u64;
                    sum_b += frame.rgb[idx + 2] as u64;
                    count += 1;
                    sx += step_x;
                }
                sy += step_y;
            }

            let denom = count.max(1);
            rgb.push((sum_r / denom) as u8);
            rgb.push((sum_g / denom) as u8);
            rgb.push((sum_b / denom) as u8);
        }
    }

    Some(MapFingerprint {
        label: label.into(),
        grid_size,
        rgb,
    })
}

/// Load a reference map image from disk and compute its fingerprint.
pub fn fingerprint_from_image_file(
    path: &Path,
    label: impl Into<String>,
) -> Result<MapFingerprint> {
    let img = image::open(path)
        .with_context(|| format!("Failed to open reference map image: {}", path.display()))?
        .to_rgb8();
    let frame = CapturedFrame {
        width: img.width(),
        height: img.height(),
        rgb: img.into_raw(),
    };
    compute_fingerprint(&frame, DEFAULT_GRID_SIZE, label)
        .context("Reference image was too small to compute a fingerprint")
}

/// Compute brightness/contrast-invariant similarity in [0.0, 1.0] using combined
/// luminance and RGB Normalized Cross-Correlation (NCC).
pub fn similarity_ncc(a: &MapFingerprint, b: &MapFingerprint) -> f32 {
    if a.grid_size == 0 || a.grid_size != b.grid_size {
        return 0.0;
    }
    let expected = a.grid_size * a.grid_size * 3;
    if a.rgb.len() != expected || b.rgb.len() != expected {
        return 0.0;
    }

    let rgb_score = vector_ncc(
        &a.rgb.iter().map(|&v| v as f32).collect::<Vec<_>>(),
        &b.rgb.iter().map(|&v| v as f32).collect::<Vec<_>>(),
    );

    let luma_a: Vec<f32> = a
        .rgb
        .chunks_exact(3)
        .map(|c| 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32)
        .collect();
    let luma_b: Vec<f32> = b
        .rgb
        .chunks_exact(3)
        .map(|c| 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32)
        .collect();
    let luma_score = vector_ncc(&luma_a, &luma_b);

    (0.65 * luma_score + 0.35 * rgb_score).clamp(0.0, 1.0)
}

fn vector_ncc(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let n = a.len() as f32;
    let mean_a = a.iter().sum::<f32>() / n;
    let mean_b = b.iter().sum::<f32>() / n;

    let mut num = 0.0f32;
    let mut den_a = 0.0f32;
    let mut den_b = 0.0f32;

    for (&va, &vb) in a.iter().zip(b.iter()) {
        let da = va - mean_a;
        let db = vb - mean_b;
        num += da * db;
        den_a += da * da;
        den_b += db * db;
    }

    let denom = (den_a * den_b).sqrt();
    if denom < 1e-5 {
        return 0.0;
    }
    (num / denom).clamp(0.0, 1.0)
}

/// Match a live captured fingerprint against all fingerprints across all loaded maps.
pub fn identify_map(
    sample: &MapFingerprint,
    maps: &HashMap<MapId, MapData>,
    min_confidence: f32,
) -> Option<DetectionResult> {
    let mut best_per_map: Vec<(MapId, f32, String)> = Vec::new();

    for (&map_id, map_data) in maps {
        let mut best_score = 0.0f32;
        let mut best_label = String::new();
        for fp in &map_data.fingerprints {
            let score = similarity_ncc(sample, fp);
            if score > best_score {
                best_score = score;
                best_label = fp.label.clone();
            }
        }
        if best_score > 0.0 {
            best_per_map.push((map_id, best_score, best_label));
        }
    }

    best_per_map.sort_by(|a, b| b.1.total_cmp(&a.1));

    let (top_id, top_score, top_label) = best_per_map.first()?.clone();
    let second_score = best_per_map.get(1).map(|x| x.1).unwrap_or(0.0);
    let margin = (top_score - second_score).max(0.0);

    if top_score >= min_confidence {
        Some(DetectionResult {
            map_id: top_id,
            confidence: top_score,
            margin,
            matched_label: top_label,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_frame(width: u32, height: u32, pattern: u8) -> CapturedFrame {
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                let (r, g, b) = match pattern {
                    0 => (
                        ((x * 255) / width) as u8,
                        ((y * 255) / height) as u8,
                        80,
                    ),
                    1 => (
                        (((width - x) * 255) / width) as u8,
                        60,
                        ((y * 255) / height) as u8,
                    ),
                    _ => (
                        if (x / 16 + y / 16) % 2 == 0 { 220 } else { 40 },
                        if (x / 16) % 2 == 0 { 180 } else { 60 },
                        100,
                    ),
                };
                rgb.extend_from_slice(&[r, g, b]);
            }
        }
        CapturedFrame { width, height, rgb }
    }

    #[test]
    fn test_ncc_invariant_to_brightness_shift() {
        let f1 = synthetic_frame(128, 128, 0);
        let mut f2 = f1.clone();
        for c in &mut f2.rgb {
            *c = ((*c as f32 * 0.7) + 25.0).clamp(0.0, 255.0) as u8;
        }
        let fp1 = compute_fingerprint(&f1, DEFAULT_GRID_SIZE, "a").unwrap();
        let fp2 = compute_fingerprint(&f2, DEFAULT_GRID_SIZE, "b").unwrap();
        let score = similarity_ncc(&fp1, &fp2);
        assert!(score > 0.98, "expected >0.98, got {score}");
    }

    #[test]
    fn test_identify_map_selects_correct_map() {
        let fp_bayou =
            compute_fingerprint(&synthetic_frame(128, 128, 0), DEFAULT_GRID_SIZE, "bayou")
                .unwrap();
        let fp_delta =
            compute_fingerprint(&synthetic_frame(128, 128, 1), DEFAULT_GRID_SIZE, "delta")
                .unwrap();

        let mut maps = HashMap::new();
        maps.insert(
            MapId::StillwaterBayou,
            MapData {
                id: MapId::StillwaterBayou,
                name: "Stillwater Bayou".into(),
                name_zh: "静水河口".into(),
                version: 2,
                data_version: "2.10".into(),
                compounds: vec![],
                markers: vec![],
                fingerprints: vec![fp_bayou.clone()],
            },
        );
        maps.insert(
            MapId::LawsonDelta,
            MapData {
                id: MapId::LawsonDelta,
                name: "Lawson Delta".into(),
                name_zh: "劳森三角洲".into(),
                version: 2,
                data_version: "2.10".into(),
                compounds: vec![],
                markers: vec![],
                fingerprints: vec![fp_delta],
            },
        );

        let res = identify_map(&fp_bayou, &maps, 0.8).expect("should detect bayou");
        assert_eq!(res.map_id, MapId::StillwaterBayou);
        assert!(res.confidence > 0.99);
    }
}
