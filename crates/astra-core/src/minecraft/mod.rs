//! Installing and launching Minecraft: Mojang metadata, downloads (hash-checked), the Java
//! runtime, mod loaders and the game process. Same folder layout as the official launcher in
//! `shared\` (versions, libraries, assets), so loader installers can write into it directly.

pub mod download;
pub mod java;
pub mod launch;
pub mod loader;
pub mod meta;

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Network(String),
    /// A download did not match its published hash.
    Integrity(String),
    Io(String),
    /// Version, loader or runtime does not exist (for this combination).
    NotFound(String),
    /// A loader installer failed.
    Install(String),
    /// Not signed in, or the session could not be renewed.
    Account(crate::auth::AuthError),
    /// The game ended with an error shortly after starting.
    Crashed {
        code: Option<i32>,
        log: PathBuf,
    },
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::Network(e.without_url().to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Account,
    Java,
    Loader,
    Game,
    Starting,
    Running,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub total: u64,
}

impl Progress {
    pub fn new(stage: Stage) -> Self {
        Self {
            stage,
            done: 0,
            total: 0,
        }
    }

    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.done as f32 / self.total as f32).min(1.0)
        }
    }
}

/// Lowercase hex SHA-1, the hash Mojang publishes for every file.
pub fn sha1_hex(bytes: &[u8]) -> String {
    hex(aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA1_FOR_LEGACY_USE_ONLY, bytes).as_ref())
}

pub fn sha512_hex(bytes: &[u8]) -> String {
    hex(aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA512, bytes).as_ref())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A path from remote metadata, joined under `base` only if it stays inside it.
pub fn safe_join(base: &std::path::Path, relative: &str) -> Option<PathBuf> {
    let rel = std::path::Path::new(relative);
    let ok = !relative.is_empty()
        && rel
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    ok.then(|| base.join(rel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_known_values() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert!(sha512_hex(b"abc").starts_with("ddaf35a193617aba"));
    }

    #[test]
    fn remote_paths_cannot_escape() {
        let base = std::path::Path::new("C:/x");
        assert!(safe_join(base, "a/b.jar").is_some());
        for bad in ["../a", "a/../../b", "C:/Windows/x", "/etc/x", ""] {
            assert!(safe_join(base, bad).is_none(), "{bad}");
        }
    }
}
