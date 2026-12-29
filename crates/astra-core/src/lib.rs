//! Infrastructure for Astra Client that has nothing to do with the UI.
//! Everything here is usable and testable without a window.

pub mod astra_mods;
pub mod auth;
pub mod capes;
pub mod config;
pub mod fs;
pub mod http;
pub mod instance;
pub mod logging;
pub mod minecraft;
pub mod modrinth;
pub mod news;
pub mod paths;
pub mod presence;
pub mod skin;
pub mod skins;

pub use astra_clips as clips;
pub use config::Config;
pub use paths::Paths;

#[cfg(test)]
mod fuzz;

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    /// Fresh, empty per-test directory under the system temp dir.
    pub fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("astra-core-tests").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
