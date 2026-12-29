//! What is installed in an instance: mods, resource packs, shader packs and datapacks.
//!
//! Metadata is read from the files themselves (fabric.mod.json, quilt.mod.json,
//! META-INF/(neoforge.)mods.toml, pack.mcmeta), so it also works for files the user copied in.
//! Disabling renames `x.jar` to `x.jar.disabled`, like other launchers do.

use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Mod,
    ResourcePack,
    Shader,
    /// Minecraft loads datapacks per world: `saves/<world>/datapacks`.
    Datapack,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Mod, Kind::ResourcePack, Kind::Shader, Kind::Datapack];

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::ResourcePack => "resourcepacks",
            Kind::Shader => "shaderpacks",
            Kind::Datapack => "datapacks",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Mod => "Mods",
            Kind::ResourcePack => "Resourcepacks",
            Kind::Shader => "Shader",
            Kind::Datapack => "Datapacks",
        }
    }

    /// Modrinth `project_type`.
    pub fn modrinth(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::ResourcePack => "resourcepack",
            Kind::Shader => "shader",
            Kind::Datapack => "datapack",
        }
    }

    /// Where new content of this kind goes (`world` only for datapacks).
    pub fn dir(self, game_dir: &Path, world: Option<&str>) -> PathBuf {
        match (self, world) {
            (Kind::Datapack, Some(w)) => game_dir.join("saves").join(w).join("datapacks"),
            _ => game_dir.join(self.folder()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub file_name: String,
    pub name: String,
    pub version: Option<String>,
    pub authors: Option<String>,
    pub description: Option<String>,
    pub enabled: bool,
    /// PNG bytes from inside the file (mod logo, pack.png).
    pub icon: Option<Vec<u8>>,
    /// World a datapack belongs to.
    pub world: Option<String>,
}

const DISABLED: &str = ".disabled";
/// Icons are a few KB; this rejects anything absurd inside untrusted archives.
const MAX_ICON: u64 = 512 * 1024;
const MAX_META: u64 = 256 * 1024;

/// Number of enabled mods (cheap: no archive is opened).
pub fn count(game_dir: &Path, kind: Kind) -> usize {
    std::fs::read_dir(game_dir.join(kind.folder()))
        .map(|d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".jar"))
                .count()
        })
        .unwrap_or(0)
}

/// Worlds of the instance (folder names in `saves`), for datapacks.
pub fn worlds(game_dir: &Path) -> Vec<String> {
    let mut worlds: Vec<String> = std::fs::read_dir(game_dir.join("saves"))
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    worlds.sort_by_key(|w| w.to_lowercase());
    worlds
}

pub fn scan(game_dir: &Path, kind: Kind) -> Vec<Item> {
    let mut items: Vec<Item> = if kind == Kind::Datapack {
        worlds(game_dir)
            .into_iter()
            .flat_map(|w| {
                let dir = kind.dir(game_dir, Some(&w));
                scan_dir(&dir, kind, Some(&w))
            })
            .collect()
    } else {
        scan_dir(&game_dir.join(kind.folder()), kind, None)
    };
    items.sort_by(|a, b| {
        a.world
            .cmp(&b.world)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    items
}

/// Only the paths of the installed items: no archive is opened (for hashing, Phase 10).
pub fn paths(game_dir: &Path, kind: Kind) -> Vec<PathBuf> {
    let dirs: Vec<PathBuf> = if kind == Kind::Datapack {
        worlds(game_dir)
            .iter()
            .map(|w| kind.dir(game_dir, Some(w)))
            .collect()
    } else {
        vec![game_dir.join(kind.folder())]
    };
    dirs.iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .filter(|p| wanted(p, kind))
        .collect()
}

/// A mod jar or a pack (zip or folder), enabled or `.disabled`.
fn wanted(path: &Path, kind: Kind) -> bool {
    let Some(file_name) = path.file_name().map(|n| n.to_string_lossy()) else {
        return false;
    };
    let base = file_name.trim_end_matches(DISABLED);
    let ext = Path::new(base)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    match kind {
        Kind::Mod => ext.as_deref() == Some("jar"),
        _ => path.is_dir() || ext.as_deref() == Some("zip"),
    }
}

fn scan_dir(dir: &Path, kind: Kind, world: Option<&str>) -> Vec<Item> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| read_item(&e.path(), kind, world))
        .collect()
}

pub(crate) fn read_item(path: &Path, kind: Kind, world: Option<&str>) -> Option<Item> {
    let file_name = path.file_name()?.to_string_lossy().into_owned();
    let enabled = !file_name.ends_with(DISABLED);
    let base = file_name.trim_end_matches(DISABLED);
    if !wanted(path, kind) {
        return None;
    }
    let mut item = Item {
        path: path.to_owned(),
        file_name: file_name.clone(),
        name: Path::new(base)
            .file_stem()
            .map_or(base.to_owned(), |s| s.to_string_lossy().into_owned()),
        version: None,
        authors: None,
        description: None,
        enabled,
        icon: None,
        world: world.map(str::to_owned),
    };
    let mut files = Files::open(path);
    match kind {
        Kind::Mod => read_mod(&mut files, &mut item),
        Kind::ResourcePack | Kind::Datapack => read_pack(&mut files, &mut item),
        Kind::Shader => {}
    }
    Some(item)
}

/// Reads small files from a zip/jar or a folder pack.
enum Files {
    Zip(zip::ZipArchive<std::fs::File>),
    Dir(PathBuf),
    None,
}

impl Files {
    fn open(path: &Path) -> Self {
        if path.is_dir() {
            return Files::Dir(path.to_owned());
        }
        std::fs::File::open(path)
            .ok()
            .and_then(|f| zip::ZipArchive::new(f).ok())
            .map_or(Files::None, Files::Zip)
    }

    fn read(&mut self, name: &str, limit: u64) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        match self {
            Files::Zip(z) => {
                let f = z.by_name(name).ok()?;
                if f.size() > limit {
                    return None;
                }
                f.take(limit).read_to_end(&mut out).ok()?;
            }
            Files::Dir(dir) => {
                // Only plain relative names; no `..` from metadata.
                if name.split('/').any(|p| p == ".." || p.is_empty()) {
                    return None;
                }
                let f = std::fs::File::open(dir.join(name)).ok()?;
                f.take(limit).read_to_end(&mut out).ok()?;
            }
            Files::None => return None,
        }
        Some(out)
    }

    fn text(&mut self, name: &str) -> Option<String> {
        String::from_utf8(self.read(name, MAX_META)?).ok()
    }
}

fn read_mod(files: &mut Files, item: &mut Item) {
    if let Some(json) = files
        .text("fabric.mod.json")
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        set(&mut item.name, json["name"].as_str());
        item.version = json["version"].as_str().map(str::to_owned);
        item.description = json["description"].as_str().map(str::to_owned);
        item.authors = join(json["authors"].as_array().map(|a| {
            a.iter()
                .filter_map(|p| p.as_str().or(p["name"].as_str()))
                .collect()
        }));
        let icon = json["icon"].as_str().or_else(|| {
            json["icon"]
                .as_object()
                .and_then(|m| m.values().next_back())
                .and_then(|v| v.as_str())
        });
        item.icon = icon.and_then(|i| files.read(i.trim_start_matches('/'), MAX_ICON));
        return;
    }
    if let Some(json) = files
        .text("quilt.mod.json")
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        let ql = &json["quilt_loader"];
        let meta = &ql["metadata"];
        set(&mut item.name, meta["name"].as_str());
        item.version = ql["version"].as_str().map(str::to_owned);
        item.description = meta["description"].as_str().map(str::to_owned);
        item.authors = join(
            meta["contributors"]
                .as_object()
                .map(|m| m.keys().map(String::as_str).collect()),
        );
        item.icon = meta["icon"]
            .as_str()
            .and_then(|i| files.read(i.trim_start_matches('/'), MAX_ICON));
        return;
    }
    let toml_text = files
        .text("META-INF/neoforge.mods.toml")
        .or_else(|| files.text("META-INF/mods.toml"));
    if let Some(value) = toml_text.and_then(|t| t.parse::<toml::Table>().ok())
        && let Some(m) = value
            .get("mods")
            .and_then(|m| m.as_array())
            .and_then(|a| a.first())
    {
        set(
            &mut item.name,
            m.get("displayName").and_then(|v| v.as_str()),
        );
        item.description = m
            .get("description")
            .and_then(|v| v.as_str())
            .map(|d| d.trim().to_owned());
        item.authors = m
            .get("authors")
            .or_else(|| value.get("authors"))
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        item.version = m.get("version").and_then(|v| v.as_str()).map(|v| {
            if v.contains("${file.jarVersion}") {
                manifest_version(files).unwrap_or_default()
            } else {
                v.to_owned()
            }
        });
        let logo = m
            .get("logoFile")
            .or_else(|| value.get("logoFile"))
            .and_then(|v| v.as_str());
        item.icon = logo.and_then(|l| files.read(l, MAX_ICON));
    }
}

fn manifest_version(files: &mut Files) -> Option<String> {
    files.text("META-INF/MANIFEST.MF")?.lines().find_map(|l| {
        l.strip_prefix("Implementation-Version:")
            .map(|v| v.trim().to_owned())
    })
}

fn read_pack(files: &mut Files, item: &mut Item) {
    if let Some(json) = files
        .text("pack.mcmeta")
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        let d = strip_formatting(&plain_text(&json["pack"]["description"]));
        item.description = (!d.is_empty()).then_some(d);
    }
    item.icon = files.read("pack.png", MAX_ICON);
}

/// Minecraft text component → plain text (strings, `text` fields, arrays, `extra`).
fn plain_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(a) => a.iter().map(plain_text).collect(),
        serde_json::Value::Object(o) => {
            let mut s = o
                .get("text")
                .and_then(|t| t.as_str())
                .unwrap_or_default()
                .to_owned();
            if let Some(extra) = o.get("extra") {
                s.push_str(&plain_text(extra));
            }
            s
        }
        _ => String::new(),
    }
}

/// Removes `§x` colour codes.
fn strip_formatting(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out.trim().to_owned()
}

fn set(target: &mut String, value: Option<&str>) {
    if let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) {
        *target = v.to_owned();
    }
}

fn join(names: Option<Vec<&str>>) -> Option<String> {
    names.filter(|n| !n.is_empty()).map(|n| n.join(", "))
}

/// A jar a mod loader would recognise (validates downloads before they replace a mod).
pub fn is_mod_archive(path: &Path) -> bool {
    let mut files = Files::open(path);
    [
        "fabric.mod.json",
        "quilt.mod.json",
        "META-INF/mods.toml",
        "META-INF/neoforge.mods.toml",
    ]
    .iter()
    .any(|name| files.read(name, MAX_META).is_some())
}

pub fn set_enabled(item: &Item, enabled: bool) -> std::io::Result<()> {
    if item.enabled == enabled {
        return Ok(());
    }
    let name = item.path.to_string_lossy();
    let target = if enabled {
        PathBuf::from(name.trim_end_matches(DISABLED))
    } else {
        PathBuf::from(format!("{name}{DISABLED}"))
    };
    std::fs::rename(&item.path, target)
}

pub fn remove(item: &Item) -> std::io::Result<()> {
    if item.path.is_dir() {
        std::fs::remove_dir_all(&item.path)
    } else {
        std::fs::remove_file(&item.path)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    pub fn write_zip(path: &Path, files: &[(&str, &[u8])]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in files {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn reads_fabric_forge_and_pack_metadata() {
        let game = crate::tests::temp_dir("content_scan");
        write_zip(
            &game.join("mods/sodium.jar"),
            &[
                (
                    "fabric.mod.json",
                    br#"{"name":"Sodium","version":"0.6.0","authors":["jellysquid3",{"name":"IMS"}],"icon":"assets/sodium/icon.png"}"#,
                ),
                ("assets/sodium/icon.png", b"PNG"),
            ],
        );
        write_zip(
            &game.join("mods/jei.jar.disabled"),
            &[
                (
                    "META-INF/mods.toml",
                    b"[[mods]]\nmodId=\"jei\"\ndisplayName=\"Just Enough Items\"\nversion=\"${file.jarVersion}\"\n",
                ),
                ("META-INF/MANIFEST.MF", b"Implementation-Version: 19.0.1\n"),
            ],
        );
        write_zip(
            &game.join("resourcepacks/faithful.zip"),
            &[(
                "pack.mcmeta",
                "{\"pack\":{\"description\":[{\"text\":\"§6Faithful\"},\" 32x\"]}}".as_bytes(),
            )],
        );
        std::fs::write(game.join("mods/readme.txt"), b"no").unwrap();

        let mods = scan(&game, Kind::Mod);
        assert_eq!(mods.len(), 2);
        let jei = &mods[0];
        assert_eq!(
            (jei.name.as_str(), jei.version.as_deref(), jei.enabled),
            ("Just Enough Items", Some("19.0.1"), false)
        );
        assert!(is_mod_archive(&game.join("mods/sodium.jar")));
        let sodium = &mods[1];
        assert_eq!(sodium.authors.as_deref(), Some("jellysquid3, IMS"));
        assert_eq!(sodium.icon.as_deref(), Some(&b"PNG"[..]));
        assert_eq!(count(&game, Kind::Mod), 1);

        let packs = scan(&game, Kind::ResourcePack);
        assert_eq!(packs[0].description.as_deref(), Some("Faithful 32x"));
    }

    #[test]
    fn toggling_and_removing() {
        let game = crate::tests::temp_dir("content_toggle");
        write_zip(&game.join("mods/a.jar"), &[]);
        let item = scan(&game, Kind::Mod).remove(0);
        set_enabled(&item, false).unwrap();
        let item = scan(&game, Kind::Mod).remove(0);
        assert!(!item.enabled && item.file_name == "a.jar.disabled");
        set_enabled(&item, true).unwrap();
        let item = scan(&game, Kind::Mod).remove(0);
        assert!(item.enabled);
        assert!(!is_mod_archive(&item.path), "no metadata inside");
        remove(&item).unwrap();
        assert!(scan(&game, Kind::Mod).is_empty());
    }

    #[test]
    fn datapacks_are_listed_per_world() {
        let game = crate::tests::temp_dir("content_datapacks");
        write_zip(&game.join("saves/Welt A/datapacks/terralith.zip"), &[]);
        std::fs::create_dir_all(game.join("saves/Welt B")).unwrap();
        assert_eq!(worlds(&game), ["Welt A", "Welt B"]);
        let packs = scan(&game, Kind::Datapack);
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].world.as_deref(), Some("Welt A"));
    }
}
