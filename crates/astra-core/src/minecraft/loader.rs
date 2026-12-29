//! Mod loaders. Fabric and Quilt publish ready launch profiles; Forge and NeoForge are installed
//! with their official installer (headless), which writes into the shared folder.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::download::{self, Download};
use super::{Error, Result, meta};
use crate::instance::Loader;

const FABRIC: &str = "https://meta.fabricmc.net/v2";
const QUILT: &str = "https://meta.quiltmc.org/v3";
const FORGE_PROMOS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const NEOFORGE_VERSIONS: &str =
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
/// Older Forge needs the legacy installer flow; not supported.
pub const FORGE_MIN: &str = "1.13";

/// Minecraft versions this loader supports (Vanilla: empty = all).
pub async fn supported(loader: Loader) -> Result<Vec<String>> {
    Ok(match loader {
        Loader::Vanilla => Vec::new(),
        Loader::Fabric | Loader::Quilt => {
            let base = if loader == Loader::Fabric {
                FABRIC
            } else {
                QUILT
            };
            let list: Vec<Value> = download::json(&format!("{base}/versions/game")).await?;
            list.iter()
                .filter_map(|v| v["version"].as_str().map(str::to_owned))
                .collect()
        }
        Loader::Forge => {
            let promos: Value = download::json(FORGE_PROMOS).await?;
            let mut out: Vec<String> = promos["promos"]
                .as_object()
                .map(|m| {
                    m.keys()
                        .filter_map(|k| k.rsplit_once('-').map(|(mc, _)| mc.to_owned()))
                        .filter(|mc| meta::at_least(mc, FORGE_MIN))
                        .collect()
                })
                .unwrap_or_default();
            out.sort();
            out.dedup();
            out
        }
        Loader::NeoForge => {
            let mut out: Vec<String> = neoforge_versions()
                .await?
                .iter()
                .filter_map(|v| neoforge_minecraft(v))
                .collect();
            out.sort();
            out.dedup();
            out
        }
    })
}

/// Loader versions for a Minecraft version, the recommended one first.
pub async fn versions(loader: Loader, minecraft: &str) -> Result<Vec<String>> {
    let list = match loader {
        Loader::Vanilla => Vec::new(),
        Loader::Fabric | Loader::Quilt => {
            let base = if loader == Loader::Fabric {
                FABRIC
            } else {
                QUILT
            };
            let list: Vec<Value> =
                download::json(&format!("{base}/versions/loader/{minecraft}")).await?;
            let mut versions: Vec<(bool, String)> = list
                .iter()
                .filter_map(|v| {
                    let version = v["loader"]["version"].as_str()?.to_owned();
                    let stable = v["loader"]["stable"]
                        .as_bool()
                        .unwrap_or(!version.contains("beta") && !version.contains("pre"));
                    Some((stable, version))
                })
                .collect();
            // Stable first, keeping the API's newest-first order within each group.
            versions.sort_by_key(|(stable, _)| !*stable);
            versions.into_iter().map(|(_, v)| v).collect()
        }
        Loader::Forge => {
            let promos: Value = download::json(FORGE_PROMOS).await?;
            let mut out = Vec::new();
            for kind in ["recommended", "latest"] {
                if let Some(v) = promos["promos"][format!("{minecraft}-{kind}")].as_str()
                    && !out.iter().any(|o| o == v)
                {
                    out.push(v.to_owned());
                }
            }
            out
        }
        Loader::NeoForge => {
            let mut matching: Vec<String> = neoforge_versions()
                .await?
                .into_iter()
                .filter(|v| neoforge_minecraft(v).as_deref() == Some(minecraft))
                .collect();
            matching.reverse();
            matching.sort_by_key(|v| v.contains("beta"));
            matching
        }
    };
    if loader != Loader::Vanilla && list.is_empty() {
        return Err(Error::NotFound(format!(
            "{} für Minecraft {minecraft}",
            loader.label()
        )));
    }
    Ok(list)
}

async fn neoforge_versions() -> Result<Vec<String>> {
    let v: Value = download::json(NEOFORGE_VERSIONS).await?;
    Ok(v["versions"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default())
}

/// NeoForge "21.1.77" → Minecraft "1.21.1", "21.0.5" → "1.21"; year versions "26.1.0.3" → "26.1".
/// shortcut: derived from NeoForge's numbering scheme, re-check if NeoForge changes it.
fn neoforge_minecraft(version: &str) -> Option<String> {
    let mut parts = version.split(['.', '-']);
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    if major >= 25 {
        let patch: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let fourth = parts.next().is_some_and(|p| p.parse::<u32>().is_ok());
        return Some(if fourth && patch > 0 {
            format!("{major}.{minor}.{patch}")
        } else {
            format!("{major}.{minor}")
        });
    }
    Some(if minor == 0 {
        format!("1.{major}")
    } else {
        format!("1.{major}.{minor}")
    })
}

/// Installs the loader profile if missing and returns its version id (for `meta::resolve`).
pub async fn install(
    loader: Loader,
    minecraft: &str,
    version: &str,
    shared: &Path,
    java: &Path,
) -> Result<String> {
    match loader {
        Loader::Vanilla => Ok(minecraft.to_owned()),
        Loader::Fabric | Loader::Quilt => {
            let (base, prefix) = if loader == Loader::Fabric {
                (FABRIC, "fabric-loader")
            } else {
                (QUILT, "quilt-loader")
            };
            let id = format!("{prefix}-{version}-{minecraft}");
            if meta::version_file(shared, &id).exists() {
                return Ok(id);
            }
            let url = format!("{base}/versions/loader/{minecraft}/{version}/profile/json");
            let profile: Value = download::json(&url).await?;
            let id = profile["id"].as_str().unwrap_or(&id).to_owned();
            if !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b))
            {
                return Err(Error::Integrity(format!("unexpected profile id {id}")));
            }
            let bytes = serde_json::to_vec(&profile).map_err(|e| Error::Io(e.to_string()))?;
            crate::fs::write_atomic(&meta::version_file(shared, &id), &bytes)?;
            Ok(id)
        }
        Loader::Forge | Loader::NeoForge => {
            let (url, name) = if loader == Loader::Forge {
                let full = format!("{minecraft}-{version}");
                (
                    format!("{FORGE_MAVEN}/{full}/forge-{full}-installer.jar"),
                    format!("forge-{full}-installer.jar"),
                )
            } else {
                (
                    format!("{NEOFORGE_MAVEN}/{version}/neoforge-{version}-installer.jar"),
                    format!("neoforge-{version}-installer.jar"),
                )
            };
            if !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b))
            {
                return Err(Error::NotFound(format!("{} {version}", loader.label())));
            }
            let installer = shared.join("installers").join(&name);
            // The installer is executed: check it against the Maven checksum, also when a copy
            // is already on disk (the folder is writable by any program of this user).
            let sha1 = download::text(&format!("{url}.sha1")).await?;
            let sha1 = sha1.trim().to_ascii_lowercase();
            if sha1.len() != 40 || !sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error::Integrity(format!("no checksum for {name}")));
            }
            if std::fs::read(&installer).is_ok_and(|b| super::sha1_hex(&b) != sha1) {
                std::fs::remove_file(&installer)?;
            }
            download::all(
                vec![Download {
                    url,
                    path: installer.clone(),
                    sha1: Some(sha1),
                    size: None,
                }],
                &|_, _| {},
            )
            .await?;
            let id = installer_version_id(&installer)?;
            if meta::version_file(shared, &id).exists() {
                return Ok(id);
            }
            run_installer(&installer, shared, java).await?;
            if meta::version_file(shared, &id).exists() {
                Ok(id)
            } else {
                Err(Error::Install(format!(
                    "{} installer finished without creating {id}",
                    loader.label()
                )))
            }
        }
    }
}

/// The version id the installer will create, from `version.json` inside it.
fn installer_version_id(installer: &Path) -> Result<String> {
    let file = std::fs::File::open(installer)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| Error::Install(e.to_string()))?;
    let mut text = String::new();
    zip.by_name("version.json")
        .map_err(|_| Error::Install("installer without version.json".into()))?
        .take(1024 * 1024)
        .read_to_string(&mut text)?;
    let v: Value = serde_json::from_str(&text).map_err(|e| Error::Install(e.to_string()))?;
    let id = v["id"]
        .as_str()
        .ok_or_else(|| Error::Install("version.json without id".into()))?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b))
    {
        return Err(Error::Install(format!("unexpected version id {id}")));
    }
    Ok(id.to_owned())
}

async fn run_installer(installer: &Path, shared: &Path, java: &Path) -> Result<()> {
    // The installer refuses to run without a launcher profile file in the target folder.
    let profiles = shared.join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, br#"{"profiles":{}}"#)?;
    }
    let log_path: PathBuf = installer.with_extension("log");
    let log = std::fs::File::create(&log_path)?;
    let mut cmd = tokio::process::Command::new(java);
    cmd.arg("-jar")
        .arg(installer)
        .arg("--installClient")
        .arg(shared)
        .current_dir(shared)
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    hide_console(&mut cmd);
    let status = cmd.status().await?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Install(format!(
            "installer exited with {status}, see {}",
            log_path.display()
        )))
    }
}

/// No console window for Java processes started by the launcher.
pub(crate) fn hide_console(cmd: &mut tokio::process::Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_versions_map_to_minecraft() {
        assert_eq!(neoforge_minecraft("21.1.77").as_deref(), Some("1.21.1"));
        assert_eq!(neoforge_minecraft("21.0.5-beta").as_deref(), Some("1.21"));
        assert_eq!(neoforge_minecraft("20.2.86").as_deref(), Some("1.20.2"));
        assert_eq!(neoforge_minecraft("26.1.0.3").as_deref(), Some("26.1"));
        assert_eq!(neoforge_minecraft("26.1.1.2").as_deref(), Some("26.1.1"));
        assert_eq!(neoforge_minecraft("x"), None);
    }

    #[test]
    fn installer_id_is_read_and_validated() {
        let dir = crate::tests::temp_dir("installer_id");
        let ok = dir.join("ok.jar");
        crate::instance::content::tests::write_zip(
            &ok,
            &[("version.json", br#"{"id":"1.20.1-forge-47.3.0"}"#)],
        );
        assert_eq!(installer_version_id(&ok).unwrap(), "1.20.1-forge-47.3.0");
        let bad = dir.join("bad.jar");
        crate::instance::content::tests::write_zip(
            &bad,
            &[("version.json", br#"{"id":"../../evil"}"#)],
        );
        assert!(installer_version_id(&bad).is_err());
    }
}
