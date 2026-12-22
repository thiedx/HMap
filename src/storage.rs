use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::{AppConfig, MapData, MapId, MarkerKind};

const DEFAULT_STILLWATER_JSON: &str = include_str!("../data/maps/stillwater_bayou.json");
const DEFAULT_LAWSON_JSON: &str = include_str!("../data/maps/lawson_delta.json");
const DEFAULT_DESALLE_JSON: &str = include_str!("../data/maps/desalle.json");
const DEFAULT_MAMMONS_JSON: &str = include_str!("../data/maps/mammons_gulch.json");

/// Embedded dataset schema version. When disk map JSONs have a lower version (e.g. old v1 skeleton),
/// they are automatically refreshed to the latest embedded Hunt 2.10 dataset (preserving user fingerprints).
pub const CURRENT_MAP_DATA_VERSION: u32 = 2;

/// Resolve the application root directory containing `config.json` and `data/`.
pub fn resolve_base_dir() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("data").join("maps").exists() || cwd.join("config.json").exists() {
            return cwd;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn config_path(base_dir: &Path) -> PathBuf {
    base_dir.join("config.json")
}

pub fn map_file_path(base_dir: &Path, map_id: MapId) -> PathBuf {
    base_dir
        .join("data")
        .join("maps")
        .join(format!("{}.json", map_id.slug()))
}

pub fn embedded_default_map_json(map_id: MapId) -> &'static str {
    match map_id {
        MapId::StillwaterBayou => DEFAULT_STILLWATER_JSON,
        MapId::LawsonDelta => DEFAULT_LAWSON_JSON,
        MapId::DeSalle => DEFAULT_DESALLE_JSON,
        MapId::MammonsGulch => DEFAULT_MAMMONS_JSON,
    }
}

/// Ensure `config.json`, `data/maps/*.json`, and `data/backgrounds/` exist on disk.
/// Automatically upgrades older v1 template map files to the latest Hunt 2.10 dataset.
pub fn ensure_default_files(base_dir: &Path) -> Result<()> {
    let maps_dir = base_dir.join("data").join("maps");
    let bg_dir = base_dir.join("data").join("backgrounds");
    fs::create_dir_all(&maps_dir)
        .with_context(|| format!("Failed to create maps directory: {}", maps_dir.display()))?;
    fs::create_dir_all(&bg_dir)
        .with_context(|| format!("Failed to create backgrounds directory: {}", bg_dir.display()))?;

    let cfg_path = config_path(base_dir);
    if !cfg_path.exists() {
        save_config(base_dir, &AppConfig::default())?;
    }

    for map_id in MapId::ALL {
        let path = map_file_path(base_dir, map_id);
        if !path.exists() {
            fs::write(&path, embedded_default_map_json(map_id))
                .with_context(|| format!("Failed to seed default map file: {}", path.display()))?;
        } else if let Ok(existing_text) = fs::read_to_string(&path) {
            if let Ok(existing) = serde_json::from_str::<MapData>(&existing_text) {
                if existing.version < CURRENT_MAP_DATA_VERSION {
                    if let Ok(mut fresh) =
                        serde_json::from_str::<MapData>(embedded_default_map_json(map_id))
                    {
                        for fp in existing.fingerprints {
                            fresh.fingerprints.push(fp);
                        }
                        let _ = save_map(base_dir, &fresh);
                    }
                }
            }
        }
    }

    Ok(())
}

pub fn load_config(base_dir: &Path) -> AppConfig {
    let path = config_path(base_dir);
    match fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<AppConfig>(&text) {
            Ok(mut cfg) => {
                cfg.map_rect.clamp();
                cfg.dot_scale = cfg.dot_scale.clamp(0.4, 3.0);
                cfg.opacity = cfg.opacity.clamp(0.15, 1.0);
                cfg
            }
            Err(err) => {
                log::warn!("Invalid config.json ({err}); falling back to defaults");
                AppConfig::default()
            }
        },
        Err(_) => AppConfig::default(),
    }
}

pub fn save_config(base_dir: &Path, config: &AppConfig) -> Result<()> {
    let path = config_path(base_dir);
    let json = serde_json::to_string_pretty(config).context("Failed to serialize config")?;
    fs::write(&path, json).with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(())
}

pub fn load_map(base_dir: &Path, map_id: MapId) -> Result<MapData> {
    let path = map_file_path(base_dir, map_id);
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => embedded_default_map_json(map_id).to_string(),
    };
    let mut data: MapData = serde_json::from_str(&text)
        .with_context(|| format!("Failed to parse map JSON: {}", path.display()))?;
    for (idx, m) in data.markers.iter_mut().enumerate() {
        if m.id.trim().is_empty() {
            m.id = format!("{}_{:04}", map_id.slug(), idx + 1);
        }
        m.x = m.x.clamp(0.0, 1.0);
        m.y = m.y.clamp(0.0, 1.0);
    }
    Ok(data)
}

pub fn load_all_maps(base_dir: &Path) -> HashMap<MapId, MapData> {
    let mut maps = HashMap::new();
    for map_id in MapId::ALL {
        match load_map(base_dir, map_id) {
            Ok(m) => {
                maps.insert(map_id, m);
            }
            Err(err) => {
                log::error!("Failed to load map {:?}: {err}; using embedded fallback", map_id);
                if let Ok(fallback) =
                    serde_json::from_str::<MapData>(embedded_default_map_json(map_id))
                {
                    maps.insert(map_id, fallback);
                }
            }
        }
    }
    maps
}

pub fn save_map(base_dir: &Path, map: &MapData) -> Result<()> {
    let path = map_file_path(base_dir, map.id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(map).context("Failed to serialize map data")?;
    fs::write(&path, json).with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(())
}

/// Reset a map JSON back to the embedded latest Hunt 2.10 baseline dataset.
pub fn reset_map_to_default(base_dir: &Path, map_id: MapId) -> Result<MapData> {
    let raw = embedded_default_map_json(map_id);
    let data: MapData = serde_json::from_str(raw)?;
    save_map(base_dir, &data)?;
    Ok(data)
}

/// Search `data/backgrounds/` for a user-supplied map background image (`<slug>.png/jpg/webp`).
pub fn find_background_image(base_dir: &Path, custom_dir: &str, map_id: MapId) -> Option<PathBuf> {
    let dir = {
        let p = PathBuf::from(custom_dir);
        if p.is_absolute() {
            p
        } else {
            base_dir.join(p)
        }
    };
    let slug = map_id.slug();
    for ext in ["png", "webp", "jpg", "jpeg"] {
        let candidate = dir.join(format!("{slug}.{ext}"));
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

/// Generate a fresh unique marker ID for newly added points in the visual editor.
pub fn next_marker_id(map: &MapData, kind: MarkerKind) -> String {
    let prefix = match kind {
        MarkerKind::Spawn => "sp",
        MarkerKind::Armory => "ar",
        MarkerKind::HuntingTower => "ht",
        MarkerKind::Watchtower => "wt",
        MarkerKind::Workbench => "wb",
        MarkerKind::WildTarget => "bt",
        MarkerKind::Beetle => "be",
        MarkerKind::EasterEgg => "ee",
        MarkerKind::MeleeWeapon => "mw",
        MarkerKind::CashRegister => "cr",
        MarkerKind::ChristmasBox => "xb",
    };
    let mut seq = map.markers.len() + 1;
    loop {
        let candidate = format!("{}_{}_{:04}", map.id.slug(), prefix, seq);
        if !map.markers.iter().any(|m| m.id == candidate) {
            return candidate;
        }
        seq += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedded_default_maps_are_valid_json() {
        for map_id in MapId::ALL {
            let raw = embedded_default_map_json(map_id);
            let parsed: MapData = serde_json::from_str(raw)
                .unwrap_or_else(|e| panic!("Map {:?} default JSON invalid: {e}", map_id));
            assert_eq!(parsed.id, map_id);
            assert_eq!(
                parsed.compounds.len(),
                16,
                "Hunt map {:?} must have 16 compounds",
                map_id
            );
            assert!(
                parsed.markers.iter().any(|m| m.kind == MarkerKind::ChristmasBox),
                "Hunt 2.10 map {:?} must include Christmas box spots",
                map_id
            );
            assert!(
                parsed.markers.iter().any(|m| m.kind == MarkerKind::Armory),
                "Hunt 2.10 map {:?} must include Armories",
                map_id
            );
            assert!(
                parsed.markers.iter().any(|m| m.kind == MarkerKind::HuntingTower),
                "Hunt 2.10 map {:?} must include Hunting Towers",
                map_id
            );
            assert!(
                parsed.markers.iter().any(|m| m.kind == MarkerKind::Watchtower),
                "Hunt 2.10 map {:?} must include Watchtowers",
                map_id
            );
            assert!(
                parsed.markers.iter().any(|m| m.kind == MarkerKind::Workbench),
                "Hunt 2.10 map {:?} must include Workbenches",
                map_id
            );
            assert!(
                parsed.markers.iter().any(|m| m.kind == MarkerKind::CashRegister),
                "Hunt 2.10 map {:?} must include Cash Registers",
                map_id
            );
            assert!(
                !parsed.fingerprints.is_empty(),
                "Hunt map {:?} should include precomputed map fingerprint",
                map_id
            );
            for m in &parsed.markers {
                assert!((0.0..=1.0).contains(&m.x));
                assert!((0.0..=1.0).contains(&m.y));
            }
        }
    }
}
