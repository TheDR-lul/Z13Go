//! JSON profile load/save; per-game mapping.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MappingProfile {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub left_stick: StickMap,
    #[serde(default)]
    pub right_stick: StickMap,
    #[serde(default)]
    pub buttons: HashMap<String, String>,
    #[serde(default)]
    pub deadzone_left: f32,
    #[serde(default = "default_dz")]
    pub deadzone_right: f32,
    #[serde(default)]
    pub gyro_mouse_enabled: bool,
    #[serde(default)]
    pub trackpad_mode: String,
}

fn default_dz() -> f32 {
    0.15
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StickMap {
    pub axis_x: String,
    pub axis_y: String,
}

pub fn load_profile(path: &Path) -> Result<MappingProfile, std::io::Error> {
    let s = std::fs::read_to_string(path)?;
    let p: MappingProfile = serde_json::from_str(&s).map_err(|e| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
    })?;
    Ok(p)
}

pub fn save_profile(path: &Path, profile: &MappingProfile) -> Result<(), std::io::Error> {
    let s = serde_json::to_string_pretty(profile)?;
    std::fs::write(path, s)
}
