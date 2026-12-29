use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// User settings stored as `config.toml`. Never contains secrets (tokens go to DPAPI, Phase 7).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub window: WindowConfig,
    /// Instance the Start page plays (last opened or played on Profile).
    pub last_instance: Option<String>,
    /// Capes page switch: Cape Provider also shows capes of OptiFine, MinecraftCapes, LabyMod
    /// and Cosmetica (applied to the instance when it starts).
    pub foreign_capes: bool,
    /// Capes the player marked with the star on the Capes page.
    pub favorite_capes: Vec<String>,
    /// Capes page switch turned off: other Astra players do not see the Astra badge at this
    /// player's name (no presence is announced while the game runs).
    pub hide_presence: bool,
    /// Astra Clips (instant replay); off until the player switches it on.
    pub clips: astra_clips::ClipSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 800.0,
        }
    }
}

impl WindowConfig {
    /// Smallest size at which sidebar, stage and news column still fit side by side.
    pub const MIN_WIDTH: f32 = 1040.0;
    pub const MIN_HEIGHT: f32 = 640.0;

    /// Guards against a tiny or absurd window from a hand-edited or broken file.
    fn sanitized(self) -> Self {
        let ok = |v: f32, min: f32| v.is_finite() && (min..=10_000.0).contains(&v);
        if ok(self.width, Self::MIN_WIDTH) && ok(self.height, Self::MIN_HEIGHT) {
            self
        } else {
            Self::default()
        }
    }
}

impl Config {
    /// Missing file → defaults. Unreadable file → moved to `config.toml.bak`, defaults used.
    /// Startup must never fail because of settings.
    pub fn load(path: &Path) -> Self {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                tracing::warn!("cannot read {}: {e}", path.display());
                return Self::default();
            }
        };
        match toml::from_str::<Self>(&text) {
            Ok(mut c) => {
                c.window = c.window.sanitized();
                c
            }
            Err(e) => {
                tracing::warn!(
                    "invalid {}, keeping a backup and using defaults: {e}",
                    path.display()
                );
                let _ = std::fs::rename(path, path.with_extension("toml.bak"));
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        crate::fs::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults() {
        let dir = crate::tests::temp_dir("config_missing");
        assert_eq!(Config::load(&dir.join("config.toml")), Config::default());
    }

    #[test]
    fn roundtrip() {
        let dir = crate::tests::temp_dir("config_roundtrip");
        let path = dir.join("config.toml");
        let c = Config {
            window: WindowConfig {
                width: 1600.0,
                height: 900.0,
            },
            last_instance: Some("survival".into()),
            foreign_capes: true,
            favorite_capes: vec!["galaxie".into()],
            hide_presence: true,
            clips: astra_clips::ClipSettings {
                enabled: true,
                seconds: 45,
                folder: Some("D:/Clips".into()),
                ..Default::default()
            },
        };
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path), c);
    }

    #[test]
    fn corrupt_file_is_backed_up_and_defaults_used() {
        let dir = crate::tests::temp_dir("config_corrupt");
        let path = dir.join("config.toml");
        std::fs::write(&path, "window = [[[ nope").unwrap();
        assert_eq!(Config::load(&path), Config::default());
        assert!(path.with_extension("toml.bak").exists());
    }

    #[test]
    fn partial_file_keeps_other_defaults() {
        let dir = crate::tests::temp_dir("config_partial");
        let path = dir.join("config.toml");
        std::fs::write(&path, "[window]\nwidth = 1500.0\n").unwrap();
        assert_eq!(
            Config::load(&path).window,
            WindowConfig {
                width: 1500.0,
                height: 800.0
            }
        );
    }

    #[test]
    fn absurd_window_size_falls_back() {
        let dir = crate::tests::temp_dir("config_absurd");
        let path = dir.join("config.toml");
        std::fs::write(&path, "[window]\nwidth = 3.0\nheight = 1e9\n").unwrap();
        assert_eq!(Config::load(&path).window, WindowConfig::default());
    }
}
