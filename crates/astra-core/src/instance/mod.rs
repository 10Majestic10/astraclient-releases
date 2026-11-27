//! Minecraft instances: one folder per instance under `instances\`, each with `instance.toml`
//! and its own game directory (`minecraft\`: mods, saves, config, …). Game files that every
//! instance shares (versions, libraries, assets, Java) live in `shared\` instead.

mod config;
pub mod content;
pub mod import;

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use config::{InstanceConfig, Loader};

const FILE: &str = "instance.toml";

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    /// Folder name; stable while the display name can change.
    pub id: String,
    pub dir: PathBuf,
    pub config: InstanceConfig,
    /// Installed mods (enabled ones), counted when listing.
    pub mods: usize,
}

impl Instance {
    /// The `.minecraft` of this instance.
    pub fn game_dir(&self) -> PathBuf {
        self.dir.join("minecraft")
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// All instances, most recently played first. Folders with a broken `instance.toml` are skipped.
pub fn list(instances_dir: &Path) -> Vec<Instance> {
    let Ok(entries) = std::fs::read_dir(instances_dir) else {
        return Vec::new();
    };
    let mut list: Vec<Instance> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| match load(&e.path()) {
            Ok(i) => Some(i),
            Err(err) => {
                if e.path().join(FILE).exists() {
                    tracing::warn!("skipping instance {}: {err}", e.path().display());
                }
                None
            }
        })
        .collect();
    list.sort_by(|a, b| {
        b.config
            .last_played
            .cmp(&a.config.last_played)
            .then(b.config.created.cmp(&a.config.created))
    });
    list
}

pub fn load(dir: &Path) -> io::Result<Instance> {
    let text = std::fs::read_to_string(dir.join(FILE))?;
    let config: InstanceConfig = toml::from_str(&text).map_err(io::Error::other)?;
    let id = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_owned();
    let mut instance = Instance {
        id,
        dir: dir.to_owned(),
        config,
        mods: 0,
    };
    instance.mods = content::count(&instance.game_dir(), content::Kind::Mod);
    Ok(instance)
}

/// Creates the folder and `instance.toml`. The id is derived from the name and made unique.
pub fn create(instances_dir: &Path, mut config: InstanceConfig) -> io::Result<Instance> {
    let base = slug(&config.name);
    let mut id = base.clone();
    let mut n = 2;
    while instances_dir.join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    let dir = instances_dir.join(&id);
    std::fs::create_dir_all(dir.join("minecraft"))?;
    if config.created == 0 {
        config.created = now();
    }
    let instance = Instance {
        id,
        dir,
        config,
        mods: 0,
    };
    save(&instance)?;
    Ok(instance)
}

pub fn save(instance: &Instance) -> io::Result<()> {
    let text = toml::to_string(&instance.config).map_err(io::Error::other)?;
    crate::fs::write_atomic(&instance.dir.join(FILE), text.as_bytes())
}

/// Deletes the instance with all its worlds. The UI asks for confirmation first.
pub fn delete(instance: &Instance) -> io::Result<()> {
    std::fs::remove_dir_all(&instance.dir)
}

/// Folder-safe id: lowercase letters, digits and dashes.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let mapped = match c {
            'ä' => "a",
            'ö' => "o",
            'ü' => "u",
            'ß' => "ss",
            c if c.is_ascii_alphanumeric() => {
                out.push(c);
                continue;
            }
            _ => "-",
        };
        if mapped != "-" {
            out.push_str(mapped);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out: String = out.trim_end_matches('-').chars().take(40).collect();
    if out.is_empty() {
        "instanz".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(name: &str) -> InstanceConfig {
        InstanceConfig {
            name: name.into(),
            minecraft: "1.21.4".into(),
            loader: Loader::Fabric,
            ..Default::default()
        }
    }

    #[test]
    fn slugs_are_folder_safe() {
        assert_eq!(slug("Astra Survival"), "astra-survival");
        assert_eq!(slug("PvP 1.21"), "pvp-1-21");
        assert_eq!(slug("Größe!!"), "grosse");
        assert_eq!(slug("../.."), "instanz");
        assert_eq!(slug("   "), "instanz");
    }

    #[test]
    fn create_list_and_delete() {
        let dir = crate::tests::temp_dir("instance_create");
        let a = create(&dir, config("PvP 1.21")).unwrap();
        let b = create(&dir, config("PvP 1.21")).unwrap();
        assert_eq!((a.id.as_str(), b.id.as_str()), ("pvp-1-21", "pvp-1-21-2"));
        assert!(a.game_dir().is_dir());
        let listed = list(&dir);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].config.loader, Loader::Fabric);
        delete(&a).unwrap();
        assert_eq!(list(&dir).len(), 1);
    }

    #[test]
    fn old_files_with_missing_fields_still_load() {
        let dir = crate::tests::temp_dir("instance_old");
        std::fs::create_dir_all(dir.join("x")).unwrap();
        std::fs::write(
            dir.join("x").join(FILE),
            "name = \"Alt\"\nminecraft = \"1.8.9\"\n",
        )
        .unwrap();
        let i = load(&dir.join("x")).unwrap();
        assert_eq!(i.config.loader, Loader::Vanilla);
        assert_eq!(i.config.memory_mb, 4096);
    }
}
