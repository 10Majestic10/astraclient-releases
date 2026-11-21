use std::io;
use std::path::PathBuf;

/// Where Astra keeps its data.
///
/// Data lives in `%LOCALAPPDATA%\AstraClient`. The Velopack install must use a *different*
/// folder (packId `Astra` → `%LOCALAPPDATA%\Astra`), because uninstalling deletes the install
/// folder and must never take the user's instances and worlds with it.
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
}
