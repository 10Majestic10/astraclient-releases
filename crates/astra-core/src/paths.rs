use std::io;
use std::path::PathBuf;

/// Where Astra keeps its data.
///
/// Data lives in `%LOCALAPPDATA%\AstraClient`. The program itself must be installed or unpacked
/// into a *different* folder, because deleting or uninstalling the program folder must never
/// take the user's instances and worlds with it.
#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn from_env() -> io::Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA is not set"))?;
        Ok(Self {
            root: PathBuf::from(base).join("AstraClient"),
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// Re-downloadable data (skins, later news). Safe to delete at any time.
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }
}
