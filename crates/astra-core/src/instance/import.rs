//! "Aus Datei erstellen": Modrinth modpacks (.mrpack), Prism Launcher / MultiMC exports (.zip)
//! and CurseForge modpacks (.zip, without mod downloads: that needs a CurseForge API key).
//!
//! Archives are untrusted: every path is checked to stay inside the instance, sizes are capped,
//! mrpack downloads must come from the hosts the format allows and match their hashes.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Instance, InstanceConfig, Loader};
use crate::minecraft::download::{self, Download};
use crate::minecraft::safe_join;

const MAX_UNPACKED: u64 = 8 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 200_000;
/// Download hosts the .mrpack format permits.
const MRPACK_HOSTS: [&str; 4] = [
    "cdn.modrinth.com",
    "github.com",
    "raw.githubusercontent.com",
    "gitlab.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Mrpack,
    Prism,
    CurseForge,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Format::Mrpack => "Modrinth-Modpack",
            Format::Prism => "Prism-/MultiMC-Instanz",
            Format::CurseForge => "CurseForge-Modpack",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    pub mods: usize,
    pub resourcepacks: usize,
    pub shaders: usize,
    pub configs: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub path: PathBuf,
    pub format: Format,
    pub name: String,
    pub minecraft: String,
    pub loader: Loader,
    pub loader_version: Option<String>,
    pub counts: Counts,
    /// Shown before importing, e.g. CurseForge mods that cannot be downloaded.
    pub warnings: Vec<String>,
    /// Prism: folder inside the archive that holds the game directory.
    game_prefix: String,
    /// mrpack/CurseForge: overrides folders to unpack, in order.
    overrides: Vec<String>,
    downloads: Vec<Download>,
}

/// Reads the archive and says what an import would create. Errors are user-facing (German).
pub fn inspect(path: &Path) -> Result<Preview, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("Die Datei kann nicht geöffnet werden ({e})."))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|_| "Die Datei ist kein gültiges Archiv (.mrpack oder .zip).".to_string())?;
    if zip.len() > MAX_ENTRIES {
        return Err("Das Archiv enthält zu viele Dateien.".into());
    }
    // Entries with undecodable names are skipped, not trusted.
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .collect();
    let fallback_name = path.file_stem().map_or("Importierte Instanz".into(), |s| {
        s.to_string_lossy().into_owned()
    });

    if names.iter().any(|n| n == "modrinth.index.json") {
        let index: Value = read_json(&mut zip, "modrinth.index.json")?;
        return mrpack(path, &index, &names, fallback_name);
    }
    if names.iter().any(|n| n == "manifest.json") {
        let manifest: Value = read_json(&mut zip, "manifest.json")?;
        if manifest.get("minecraft").is_some() {
            return curseforge(path, &manifest, &names, fallback_name);
        }
    }
    if let Some(pack) = names
        .iter()
        .find(|n| n.ends_with("mmc-pack.json") && n.matches('/').count() <= 1)
    {
        let prefix = pack.trim_end_matches("mmc-pack.json").to_owned();
        let pack_json: Value = read_json(&mut zip, &pack.clone())?;
        let cfg = read_text(&mut zip, &format!("{prefix}instance.cfg")).unwrap_or_default();
        return prism(path, &pack_json, &cfg, &prefix, &names, fallback_name);
    }
    Err("Unbekanntes Format. Unterstützt werden Modrinth-Modpacks (.mrpack) sowie Prism-, MultiMC- und CurseForge-Exporte (.zip).".into())
}

fn mrpack(
    path: &Path,
    index: &Value,
    names: &[String],
    fallback: String,
) -> Result<Preview, String> {
    if index["game"].as_str() != Some("minecraft") {
        return Err("Das Modpack ist nicht für Minecraft.".into());
    }
    let deps = &index["dependencies"];
    let minecraft = deps["minecraft"]
        .as_str()
        .ok_or("Das Modpack nennt keine Minecraft-Version.")?
        .to_owned();
    let (loader, loader_version) = [
        ("fabric-loader", Loader::Fabric),
        ("quilt-loader", Loader::Quilt),
        ("neoforge", Loader::NeoForge),
        ("forge", Loader::Forge),
    ]
    .into_iter()
    .find_map(|(key, l)| deps[key].as_str().map(|v| (l, Some(v.to_owned()))))
    .unwrap_or((Loader::Vanilla, None));

    let mut counts = Counts::default();
    let mut downloads = Vec::new();
    let mut warnings = Vec::new();
    for f in index["files"].as_array().into_iter().flatten() {
        if f["env"]["client"].as_str() == Some("unsupported") {
            continue;
        }
        let rel = f["path"].as_str().unwrap_or_default();
        // Paths are relative to the game folder; resolved under it at import time.
        if safe_join(Path::new("x"), rel).is_none() {
            return Err(format!(
                "Das Modpack enthält einen unzulässigen Pfad: {rel}"
            ));
        }
        let url = f["downloads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|u| u.as_str())
            .find(|u| allowed_host(u));
        let Some(url) = url else {
            warnings.push(format!(
                "{rel} hat keine erlaubte Download-Quelle und wird übersprungen."
            ));
            continue;
        };
        count(&mut counts, rel);
        downloads.push(Download {
            url: url.to_owned(),
            path: PathBuf::from(rel),
            sha1: f["hashes"]["sha1"].as_str().map(str::to_owned),
            size: f["fileSize"].as_u64(),
        });
    }
    for prefix in ["overrides/", "client-overrides/"] {
        for n in names.iter().filter_map(|n| n.strip_prefix(prefix)) {
            count(&mut counts, n);
        }
    }
    Ok(Preview {
        path: path.to_owned(),
        format: Format::Mrpack,
        name: index["name"].as_str().map_or(fallback, str::to_owned),
        minecraft,
        loader,
        loader_version,
        counts,
        warnings,
        game_prefix: String::new(),
        overrides: vec!["overrides/".into(), "client-overrides/".into()],
        downloads,
    })
}

fn curseforge(
    path: &Path,
    manifest: &Value,
    names: &[String],
    fallback: String,
) -> Result<Preview, String> {
    let minecraft = manifest["minecraft"]["version"]
        .as_str()
        .ok_or("Das Modpack nennt keine Minecraft-Version.")?
        .to_owned();
    let loaders = manifest["minecraft"]["modLoaders"].as_array();
    let primary = loaders.and_then(|l| {
        l.iter()
            .find(|m| m["primary"].as_bool() == Some(true))
            .or(l.first())
    });
    let (loader, loader_version) = primary
        .and_then(|m| m["id"].as_str())
        .and_then(|id| id.split_once('-'))
        .map(|(kind, v)| {
            let l = match kind {
                "fabric" => Loader::Fabric,
                "quilt" => Loader::Quilt,
                "neoforge" => Loader::NeoForge,
                "forge" => Loader::Forge,
                _ => Loader::Vanilla,
            };
            (l, (l != Loader::Vanilla).then(|| v.to_owned()))
        })
        .unwrap_or((Loader::Vanilla, None));
    let overrides = format!(
        "{}/",
        manifest["overrides"]
            .as_str()
            .unwrap_or("overrides")
            .trim_end_matches('/')
    );
    let mut counts = Counts::default();
    for n in names
        .iter()
        .filter_map(|n| n.strip_prefix(overrides.as_str()))
    {
        count(&mut counts, n);
    }
    let missing = manifest["files"].as_array().map_or(0, Vec::len);
    let mut warnings = Vec::new();
    if missing > 0 {
        warnings.push(format!(
            "{missing} Mods liegen nur auf CurseForge und können noch nicht automatisch geladen werden. Konfigurationen, Resourcepacks und mitgelieferte Dateien werden übernommen."
        ));
    }
    Ok(Preview {
        path: path.to_owned(),
        format: Format::CurseForge,
        name: manifest["name"].as_str().map_or(fallback, str::to_owned),
        minecraft,
        loader,
        loader_version,
        counts,
        warnings,
        game_prefix: String::new(),
        overrides: vec![overrides],
        downloads: Vec::new(),
    })
}

fn prism(
    path: &Path,
    pack: &Value,
    cfg: &str,
    prefix: &str,
    names: &[String],
    fallback: String,
) -> Result<Preview, String> {
    let components = pack["components"]
        .as_array()
        .ok_or("mmc-pack.json ist unvollständig.")?;
    let version_of = |uid: &str| {
        components
            .iter()
            .find(|c| c["uid"].as_str() == Some(uid))
            .and_then(|c| c["version"].as_str())
            .map(str::to_owned)
    };
    let minecraft =
        version_of("net.minecraft").ok_or("Die Instanz nennt keine Minecraft-Version.")?;
    let (loader, loader_version) = [
        ("net.fabricmc.fabric-loader", Loader::Fabric),
        ("org.quiltmc.quilt-loader", Loader::Quilt),
        ("net.neoforged", Loader::NeoForge),
        ("net.minecraftforge", Loader::Forge),
    ]
    .into_iter()
    .find_map(|(uid, l)| version_of(uid).map(|v| (l, Some(v))))
    .unwrap_or((Loader::Vanilla, None));
    let game_prefix = [".minecraft/", "minecraft/"]
        .iter()
        .map(|g| format!("{prefix}{g}"))
        .find(|g| names.iter().any(|n| n.starts_with(g.as_str())))
        .unwrap_or_else(|| format!("{prefix}.minecraft/"));
    let mut counts = Counts::default();
    for n in names
        .iter()
        .filter_map(|n| n.strip_prefix(game_prefix.as_str()))
    {
        count(&mut counts, n);
    }
    let name = cfg
        .lines()
        .find_map(|l| l.strip_prefix("name="))
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map_or(fallback, str::to_owned);
    Ok(Preview {
        path: path.to_owned(),
        format: Format::Prism,
        name,
        minecraft,
        loader,
        loader_version,
        counts,
        warnings: Vec::new(),
        game_prefix,
        overrides: Vec::new(),
        downloads: Vec::new(),
    })
}

fn count(c: &mut Counts, rel: &str) {
    let ext_ok = |n: &str| n.ends_with(".jar") || n.ends_with(".zip");
    if let Some(n) = rel.strip_prefix("mods/") {
        c.mods += usize::from(!n.contains('/') && n.ends_with(".jar"));
    } else if let Some(n) = rel.strip_prefix("resourcepacks/") {
        c.resourcepacks += usize::from(!n.contains('/') && ext_ok(n));
    } else if let Some(n) = rel.strip_prefix("shaderpacks/") {
        c.shaders += usize::from(!n.contains('/') && ext_ok(n));
    } else if rel.starts_with("config/") {
        c.configs = true;
    }
}

fn allowed_host(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https" && u.host_str().is_some_and(|h| MRPACK_HOSTS.contains(&h))
    })
}

fn read_text(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut s = String::new();
    zip.by_name(name)
        .ok()?
        .take(8 * 1024 * 1024)
        .read_to_string(&mut s)
        .ok()?;
    Some(s)
}

fn read_json(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Value, String> {
    let text = read_text(zip, name).ok_or_else(|| format!("{name} kann nicht gelesen werden."))?;
    serde_json::from_str(&text).map_err(|_| format!("{name} ist beschädigt."))
}

/// Creates the instance and fills it. On failure the half-created instance is removed again.
pub async fn apply(
    preview: &Preview,
    instances_dir: &Path,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<Instance, String> {
    let config = InstanceConfig {
        name: preview.name.chars().take(40).collect(),
        minecraft: preview.minecraft.clone(),
        loader: preview.loader,
        loader_version: preview.loader_version.clone(),
        ..Default::default()
    };
    let dir = instances_dir.to_owned();
    let instance = tokio::task::spawn_blocking(move || super::create(&dir, config))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Die Instanz konnte nicht angelegt werden ({e})."))?;
    match fill(preview, &instance, progress).await {
        Ok(()) => Ok(super::load(&instance.dir).unwrap_or(instance)),
        Err(e) => {
            let _ = super::delete(&instance);
            Err(e)
        }
    }
}

async fn fill(
    preview: &Preview,
    instance: &Instance,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<(), String> {
    let game = instance.game_dir();
    let downloads: Vec<Download> = preview
        .downloads
        .iter()
        .filter_map(|d| {
            Some(Download {
                path: safe_join(&game, &d.path.to_string_lossy().replace('\\', "/"))?,
                ..d.clone()
            })
        })
        .collect();
    download::all(downloads, progress)
        .await
        .map_err(|e| format!("Dateien des Modpacks konnten nicht geladen werden ({e:?})."))?;

    let (archive, prefixes) = match preview.format {
        Format::Prism => (preview.path.clone(), vec![preview.game_prefix.clone()]),
        _ => (preview.path.clone(), preview.overrides.clone()),
    };
    tokio::task::spawn_blocking(move || unpack(&archive, &prefixes, &game))
        .await
        .map_err(|e| e.to_string())?
}

/// Extracts everything below each prefix into `target`, later prefixes overwriting earlier ones.
pub(crate) fn unpack(archive: &Path, prefixes: &[String], target: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut written = 0u64;
    for prefix in prefixes {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let Some(rel) = entry
                .name()
                .map_err(|e| e.to_string())?
                .strip_prefix(prefix.as_str())
                .map(str::to_owned)
            else {
                continue;
            };
            if entry.is_dir() || rel.is_empty() {
                continue;
            }
            let dest = safe_join(target, &rel)
                .ok_or_else(|| format!("Unzulässiger Pfad im Archiv: {rel}"))?;
            written += entry.size();
            if written > MAX_UNPACKED {
                return Err("Das Archiv ist zu groß.".into());
            }
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry.by_ref().take(MAX_UNPACKED), &mut out)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::content::tests::write_zip;

    #[test]
    fn mrpack_is_read_and_checked() {
        let dir = crate::tests::temp_dir("import_mrpack");
        let pack = dir.join("pack.mrpack");
        write_zip(
            &pack,
            &[
                (
                    "modrinth.index.json",
                    br#"{"formatVersion":1,"game":"minecraft","name":"Astra Pack","versionId":"1",
                    "dependencies":{"minecraft":"1.21.1","fabric-loader":"0.16.5"},
                    "files":[
                      {"path":"mods/sodium.jar","hashes":{"sha1":"a"},"downloads":["https://cdn.modrinth.com/x/sodium.jar"],"fileSize":3},
                      {"path":"mods/server-only.jar","hashes":{"sha1":"b"},"env":{"client":"unsupported"},"downloads":["https://cdn.modrinth.com/x/s.jar"]},
                      {"path":"mods/evil.jar","hashes":{"sha1":"c"},"downloads":["https://evil.example/e.jar"]}
                    ]}"#,
                ),
                ("overrides/config/sodium.json", b"{}"),
                ("overrides/resourcepacks/faithful.zip", b"zip"),
            ],
        );
        let p = inspect(&pack).unwrap();
        assert_eq!(
            (p.format, p.name.as_str(), p.minecraft.as_str()),
            (Format::Mrpack, "Astra Pack", "1.21.1")
        );
        assert_eq!(
            (p.loader, p.loader_version.as_deref()),
            (Loader::Fabric, Some("0.16.5"))
        );
        assert_eq!(
            p.counts,
            Counts {
                mods: 1,
                resourcepacks: 1,
                shaders: 0,
                configs: true
            }
        );
        assert_eq!(p.downloads.len(), 1);
        assert_eq!(p.warnings.len(), 1, "evil host is reported, not downloaded");
    }

    #[test]
    fn mrpack_with_escaping_path_is_rejected() {
        let dir = crate::tests::temp_dir("import_mrpack_evil");
        let pack = dir.join("evil.mrpack");
        write_zip(
            &pack,
            &[(
                "modrinth.index.json",
                br#"{"game":"minecraft","dependencies":{"minecraft":"1.21.1"},
                "files":[{"path":"../../Windows/evil.dll","hashes":{"sha1":"a"},"downloads":["https://cdn.modrinth.com/e"]}]}"#,
            )],
        );
        assert!(inspect(&pack).unwrap_err().contains("unzulässigen Pfad"));
    }

    #[tokio::test]
    async fn prism_export_imports_its_game_folder() {
        let dir = crate::tests::temp_dir("import_prism");
        let zip = dir.join("prism.zip");
        write_zip(
            &zip,
            &[
                ("Survival/instance.cfg", b"InstanceType=OneSix\nname=Mein Survival\n"),
                (
                    "Survival/mmc-pack.json",
                    br#"{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.minecraftforge","version":"47.3.0"}]}"#,
                ),
                ("Survival/.minecraft/mods/jei.jar", b"jar"),
                ("Survival/.minecraft/saves/Welt/level.dat", b"dat"),
            ],
        );
        let p = inspect(&zip).unwrap();
        assert_eq!(
            (p.format, p.name.as_str()),
            (Format::Prism, "Mein Survival")
        );
        assert_eq!(
            (p.loader, p.loader_version.as_deref()),
            (Loader::Forge, Some("47.3.0"))
        );
        assert_eq!(p.counts.mods, 1);

        let instances = dir.join("instances");
        let inst = apply(&p, &instances, &|_, _| {}).await.unwrap();
        assert!(inst.game_dir().join("mods/jei.jar").is_file());
        assert!(inst.game_dir().join("saves/Welt/level.dat").is_file());
        assert_eq!(inst.config.loader, Loader::Forge);
    }

    #[test]
    fn curseforge_is_recognised_with_a_warning() {
        let dir = crate::tests::temp_dir("import_cf");
        let zip = dir.join("cf.zip");
        write_zip(
            &zip,
            &[
                (
                    "manifest.json",
                    br#"{"minecraft":{"version":"1.20.1","modLoaders":[{"id":"forge-47.2.0","primary":true}]},"name":"ATM","files":[{"projectID":1,"fileID":2}],"overrides":"overrides"}"#,
                ),
                ("overrides/config/a.toml", b""),
            ],
        );
        let p = inspect(&zip).unwrap();
        assert_eq!((p.format, p.loader), (Format::CurseForge, Loader::Forge));
        assert_eq!(p.warnings.len(), 1);
        assert!(p.counts.configs);
    }

    #[test]
    fn unknown_archives_get_a_clear_error() {
        let dir = crate::tests::temp_dir("import_unknown");
        let zip = dir.join("x.zip");
        write_zip(&zip, &[("readme.txt", b"hi")]);
        assert!(inspect(&zip).unwrap_err().contains("Unbekanntes Format"));
        std::fs::write(dir.join("y.zip"), b"not a zip").unwrap();
        assert!(inspect(&dir.join("y.zip")).is_err());
    }
}
