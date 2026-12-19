use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const RANDOM_ANIMAL: &str = "random";
pub const DEFAULT_SOUND: &str = "chime";
pub const SOUNDS: [&str; 4] = ["chime", "sparkle", "pixel", "mute"];
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

pub const ANIMALS: [&str; 12] = [
    "BabyDragon",
    "Bat",
    "Bear",
    "Bee",
    "Dolphin",
    "Dragon",
    "Dragonfly",
    "Elephant",
    "Giraffe",
    "Lion",
    "Panda",
    "WhiteBat",
];

const MIN_INTERVAL_MINUTES: u32 = 1;
const MAX_INTERVAL_MINUTES: u32 = 120;
const MIN_BREAK_SECONDS: u32 = 5;
const MAX_BREAK_SECONDS: u32 = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub animal: String,
    pub interval_minutes: u32,
    pub break_seconds: u32,
    pub autostart: bool,
    pub sound: String,
    pub schema_version: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            animal: RANDOM_ANIMAL.to_owned(),
            interval_minutes: 20,
            break_seconds: 20,
            autostart: false,
            sound: DEFAULT_SOUND.to_owned(),
            schema_version: CURRENT_SCHEMA_VERSION,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Option<Self> {
        let data = fs::read(path).ok()?;
        let mut settings: Self = serde_json::from_slice(&data).ok()?;
        settings.sanitize();
        Some(settings)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let data = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, data)?;
        fs::rename(&tmp, path)
    }

    pub fn sanitize(&mut self) {
        if self.animal != RANDOM_ANIMAL && !ANIMALS.contains(&self.animal.as_str()) {
            self.animal = RANDOM_ANIMAL.to_owned();
        }
        self.interval_minutes = self
            .interval_minutes
            .clamp(MIN_INTERVAL_MINUTES, MAX_INTERVAL_MINUTES);
        self.break_seconds = self
            .break_seconds
            .clamp(MIN_BREAK_SECONDS, MAX_BREAK_SECONDS);
        if !SOUNDS.contains(&self.sound.as_str()) {
            self.sound = DEFAULT_SOUND.to_owned();
        }
        self.schema_version = CURRENT_SCHEMA_VERSION;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "pausepaws-settings-{name}-{}.json",
            std::process::id()
        ))
    }

    #[test]
    fn defaults_match_plan() {
        let settings = Settings::default();
        assert_eq!(settings.animal, RANDOM_ANIMAL);
        assert_eq!(settings.interval_minutes, 20);
        assert_eq!(settings.break_seconds, 20);
        assert!(!settings.autostart);
        assert_eq!(settings.sound, DEFAULT_SOUND);
        assert_eq!(settings.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn missing_file_yields_none() {
        assert_eq!(Settings::load(&temp_path("missing")), None);
    }

    #[test]
    fn round_trips_through_disk() {
        let path = temp_path("roundtrip");
        let settings = Settings {
            animal: "Panda".to_owned(),
            interval_minutes: 45,
            break_seconds: 30,
            autostart: true,
            sound: "pixel".to_owned(),
            ..Settings::default()
        };

        settings.save(&path).expect("save settings");
        let loaded = Settings::load(&path).expect("load settings");
        assert_eq!(loaded, settings);

        fs::remove_file(&path).expect("remove temp settings");
    }

    #[test]
    fn sanitizes_invalid_values() {
        let mut settings = Settings {
            animal: "Unicorn".to_owned(),
            interval_minutes: 0,
            break_seconds: 999,
            sound: "airhorn".to_owned(),
            schema_version: 0,
            ..Settings::default()
        };

        settings.sanitize();

        assert_eq!(settings.animal, RANDOM_ANIMAL);
        assert_eq!(settings.interval_minutes, MIN_INTERVAL_MINUTES);
        assert_eq!(settings.break_seconds, MAX_BREAK_SECONDS);
        assert_eq!(settings.sound, DEFAULT_SOUND);
        assert_eq!(settings.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn old_settings_without_sound_use_default() {
        let json = br#"{"animal":"Panda","interval_minutes":20,"break_seconds":20,"autostart":false,"schema_version":1}"#;
        let settings: Settings = serde_json::from_slice(json).expect("parse old settings");
        assert_eq!(settings.sound, DEFAULT_SOUND);
    }
}
