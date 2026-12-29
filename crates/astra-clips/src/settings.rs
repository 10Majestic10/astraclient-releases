//! What the player can set on the Clips page. Stored in the launcher config.

use serde::{Deserialize, Serialize};

/// Clip length limits: below 5 s a clip is pointless; above 120 s the buffer would need
/// hundreds of MB of RAM at high quality.
pub const MIN_SECONDS: u32 = 5;
pub const MAX_SECONDS: u32 = 120;
pub const LENGTHS: [u32; 8] = [5, 10, 15, 30, 45, 60, 90, 120];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipSettings {
    /// Off by default: the screen is only recorded after the player switches it on.
    pub enabled: bool,
    pub hotkey: Hotkey,
    pub seconds: u32,
    pub quality: Quality,
    pub fps: u32,
    pub resolution: Resolution,
    /// Game sound (only the game process – never the microphone or other programs).
    pub audio: bool,
    /// `None`: Videos\Astra Client\Clips.
    pub folder: Option<std::path::PathBuf>,
}

impl Default for ClipSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            hotkey: Hotkey::F8,
            seconds: 30,
            quality: Quality::Medium,
            fps: 60,
            resolution: Resolution::P1080,
            audio: true,
            folder: None,
        }
    }
}

impl ClipSettings {
    /// Values from an edited or old config file brought into range.
    pub fn sanitized(&self) -> Self {
        let mut s = self.clone();
        s.seconds = s.seconds.clamp(MIN_SECONDS, MAX_SECONDS);
        s.fps = if s.fps >= 45 { 60 } else { 30 };
        s
    }

    pub fn folder(&self) -> std::path::PathBuf {
        self.folder
            .clone()
            .unwrap_or_else(crate::library::default_folder)
    }

    /// Bitrate for an encoder size (bits per pixel and frame by quality).
    pub fn bitrate(&self, width: u32, height: u32) -> u32 {
        let bpp = match self.quality {
            Quality::Low => 0.05,
            Quality::Medium => 0.08,
            Quality::High => 0.12,
        };
        ((f64::from(width) * f64::from(height) * f64::from(self.fps) * bpp) as u32)
            .clamp(1_500_000, 40_000_000)
    }

    /// Rough RAM use of the buffer at 1080p, for the settings hint.
    pub fn buffer_mb(&self) -> u32 {
        let video = u64::from(self.bitrate(1920, 1080)) * u64::from(self.seconds) / 8;
        let audio = if self.audio {
            192_000 * u64::from(self.seconds)
        } else {
            0
        };
        ((video + audio) / 1_000_000) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];
}

impl std::fmt::Display for Quality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Quality::Low => "Sparsam",
            Quality::Medium => "Ausgewogen",
            Quality::High => "Hoch",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resolution {
    /// The game window's own size.
    Native,
    P1080,
    P720,
}

impl Resolution {
    pub const ALL: [Resolution; 3] = [Resolution::Native, Resolution::P1080, Resolution::P720];

    pub fn height(self) -> Option<u32> {
        match self {
            Resolution::Native => None,
            Resolution::P1080 => Some(1080),
            Resolution::P720 => Some(720),
        }
    }
}

impl std::fmt::Display for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Resolution::Native => "Fenstergröße",
            Resolution::P1080 => "Bis 1080p",
            Resolution::P720 => "Bis 720p",
        })
    }
}

/// Keys that can save a clip. Only keys Minecraft does not use by default and that cannot be
/// typed into chat (letters would save a clip while chatting); F1–F3, F5 and F11 are the
/// game's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hotkey {
    F4,
    F6,
    F7,
    F8,
    F9,
    F10,
    F12,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Pause,
}

impl Hotkey {
    pub const ALL: [Hotkey; 13] = [
        Hotkey::F4,
        Hotkey::F6,
        Hotkey::F7,
        Hotkey::F8,
        Hotkey::F9,
        Hotkey::F10,
        Hotkey::F12,
        Hotkey::Insert,
        Hotkey::Home,
        Hotkey::End,
        Hotkey::PageUp,
        Hotkey::PageDown,
        Hotkey::Pause,
    ];

    /// Windows virtual-key code.
    pub fn vk(self) -> u16 {
        match self {
            Hotkey::F4 => 0x73,
            Hotkey::F6 => 0x75,
            Hotkey::F7 => 0x76,
            Hotkey::F8 => 0x77,
            Hotkey::F9 => 0x78,
            Hotkey::F10 => 0x79,
            Hotkey::F12 => 0x7B,
            Hotkey::Insert => 0x2D,
            Hotkey::Home => 0x24,
            Hotkey::End => 0x23,
            Hotkey::PageUp => 0x21,
            Hotkey::PageDown => 0x22,
            Hotkey::Pause => 0x13,
        }
    }

    /// The key's name in Minecraft's `options.txt` (to find conflicting key bindings).
    pub fn minecraft(self) -> &'static str {
        match self {
            Hotkey::F4 => "key.keyboard.f4",
            Hotkey::F6 => "key.keyboard.f6",
            Hotkey::F7 => "key.keyboard.f7",
            Hotkey::F8 => "key.keyboard.f8",
            Hotkey::F9 => "key.keyboard.f9",
            Hotkey::F10 => "key.keyboard.f10",
            Hotkey::F12 => "key.keyboard.f12",
            Hotkey::Insert => "key.keyboard.insert",
            Hotkey::Home => "key.keyboard.home",
            Hotkey::End => "key.keyboard.end",
            Hotkey::PageUp => "key.keyboard.page.up",
            Hotkey::PageDown => "key.keyboard.page.down",
            Hotkey::Pause => "key.keyboard.pause",
        }
    }
}

impl std::fmt::Display for Hotkey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Hotkey::F4 => "F4",
            Hotkey::F6 => "F6",
            Hotkey::F7 => "F7",
            Hotkey::F8 => "F8",
            Hotkey::F9 => "F9",
            Hotkey::F10 => "F10",
            Hotkey::F12 => "F12",
            Hotkey::Insert => "Einfg",
            Hotkey::Home => "Pos1",
            Hotkey::End => "Ende",
            Hotkey::PageUp => "Bild ↑",
            Hotkey::PageDown => "Bild ↓",
            Hotkey::Pause => "Pause",
        })
    }
}

/// Key bindings in a Minecraft `options.txt` that use `key` (e.g. `key.smoothCamera`).
pub fn conflicts(options_txt: &str, key: Hotkey) -> Vec<String> {
    options_txt
        .lines()
        .filter_map(|l| l.strip_prefix("key_")?.split_once(':'))
        .filter(|(_, v)| v.trim() == key.minecraft())
        .map(|(k, _)| k.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_bounded() {
        let s = ClipSettings {
            seconds: 100_000,
            fps: 240,
            ..Default::default()
        }
        .sanitized();
        assert_eq!((s.seconds, s.fps), (MAX_SECONDS, 60));
        assert_eq!(
            ClipSettings {
                seconds: 0,
                fps: 1,
                ..Default::default()
            }
            .sanitized()
            .seconds,
            MIN_SECONDS
        );
        // Worst case stays a few hundred MB.
        let max = ClipSettings {
            seconds: MAX_SECONDS,
            quality: Quality::High,
            ..Default::default()
        };
        assert!(max.buffer_mb() < 300, "{}", max.buffer_mb());
        assert!(ClipSettings::default().buffer_mb() < 60);
    }

    #[test]
    fn finds_conflicting_minecraft_bindings() {
        let opts = "key_key.smoothCamera:key.keyboard.f8\nkey_key.astra_visuals.zoom:key.keyboard.c\nfov:0.0\nkey_key.jump:key.keyboard.space";
        assert_eq!(conflicts(opts, Hotkey::F8), ["key.smoothCamera"]);
        assert!(conflicts(opts, Hotkey::F9).is_empty());
    }

    #[test]
    fn old_config_without_clips_reads_defaults() {
        let s: ClipSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, ClipSettings::default());
        assert!(!s.enabled);
    }
}
