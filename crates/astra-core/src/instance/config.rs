//! `instance.toml`: everything that defines one instance. Every field has a default, so files
//! from older versions keep loading when new settings are added.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    #[default]
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
}

impl Loader {
    pub const ALL: [Loader; 5] = [
        Loader::Vanilla,
        Loader::Fabric,
        Loader::Forge,
        Loader::NeoForge,
        Loader::Quilt,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Loader::Vanilla => "Vanilla",
            Loader::Fabric => "Fabric",
            Loader::Forge => "Forge",
            Loader::NeoForge => "NeoForge",
            Loader::Quilt => "Quilt",
        }
    }

    /// Loader name as Modrinth uses it; `None` for Vanilla (no mods).
    pub fn modrinth(self) -> Option<&'static str> {
        match self {
            Loader::Vanilla => None,
            Loader::Fabric => Some("fabric"),
            Loader::Forge => Some("forge"),
            Loader::NeoForge => Some("neoforge"),
            Loader::Quilt => Some("quilt"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstanceConfig {
    pub name: String,
    /// Minecraft version id, e.g. "1.21.4".
    pub minecraft: String,
    pub loader: Loader,
    /// `None`: newest stable loader version, chosen when the instance is prepared.
    pub loader_version: Option<String>,
    /// `None`: the Java runtime Mojang recommends for this version (downloaded automatically).
    pub java_path: Option<PathBuf>,
    pub memory_mb: u32,
    /// Extra JVM arguments, separated by spaces.
    pub jvm_args: String,
    /// Extra game arguments, separated by spaces (e.g. `--quickPlaySingleplayer Welt`).
    pub game_args: String,
    pub window_width: Option<u32>,
    pub window_height: Option<u32>,
    pub fullscreen: bool,
    /// Unix seconds.
    pub created: u64,
    pub last_played: Option<u64>,
    pub play_seconds: u64,
}

impl Default for InstanceConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            minecraft: String::new(),
            loader: Loader::Vanilla,
            loader_version: None,
            java_path: None,
            memory_mb: 4096,
            jvm_args: String::new(),
            game_args: String::new(),
            window_width: None,
            window_height: None,
            fullscreen: false,
            created: 0,
            last_played: None,
            play_seconds: 0,
        }
    }
}
