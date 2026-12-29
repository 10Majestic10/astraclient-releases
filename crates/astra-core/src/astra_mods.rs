//! Official Astra mods. They ship inside the launcher binary (built from `mods/`), so installing
//! one needs no download and there is nothing to tamper with on the way.
//! New mods: add a jar to `assets/mods/` and an entry to [`ALL`].

use std::path::Path;

use crate::instance::{InstanceConfig, Loader};
use crate::minecraft::meta::at_least;

pub struct Build {
    pub file: &'static str,
    bytes: &'static [u8],
    /// Inclusive lower, exclusive upper Minecraft version.
    minecraft: (&'static str, &'static str),
    /// Extra JVM arguments this build recommends (part of the mod's profile).
    pub jvm_args: &'static str,
}

pub struct AstraMod {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    builds: &'static [Build],
    /// Modrinth projects the mod needs at run time (installed with their own dependencies).
    pub needs: &'static [&'static str],
}

pub const FPS_BOOST: AstraMod = AstraMod {
    id: "astra_fps_boost",
    name: "Astra FPS Boost",
    summary: "Hebt die 120-FPS-Grenze neuer Instanzen auf, drosselt das Spiel im Hintergrund und schaltet Telemetrie ab.",
    builds: &[
        Build {
            file: "astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar",
            bytes: include_bytes!(
                "../../../assets/mods/astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar"
            ),
            minecraft: ("1.21.7", "1.21.12"),
            // No GC flags (0.10.1): ZGC was only measured with vanilla; with big modpacks and a
            // 4 GB heap its concurrent work costs FPS. The JVM default (G1) is what Mojang ships.
            jvm_args: "",
        },
        Build {
            file: "astra-fps-boost-1.0.0+mc26.1-26.3.jar",
            bytes: include_bytes!("../../../assets/mods/astra-fps-boost-1.0.0+mc26.1-26.3.jar"),
            minecraft: ("26.1", "26.4"),
            jvm_args: "",
        },
    ],
    needs: &[],
};

/// Shows Astra custom capes in game: registers the Astra cape service with the Fabric mod
/// Cape Provider (metadata only, no code). Everyone with both mods sees Astra capes.
pub const CAPES: AstraMod = AstraMod {
    id: "astra_capes",
    name: "Astra Capes",
    summary: "Zeigt Astra-Capes im Spiel – deine und die anderer Spieler mit Cape Provider.",
    builds: &[Build {
        file: "astra-capes-1.0.0.jar",
        bytes: include_bytes!("../../../assets/mods/astra-capes-1.0.0.jar"),
        // Cape Provider exists for 1.21 up to 26.3.
        minecraft: ("1.21", "26.4"),
        jvm_args: "",
    }],
    needs: &[CAPE_PROVIDER],
};

/// Modrinth project id of Cape Provider (slug `cape-provider`; Fabric, LGPL). The id, because
/// installed files are recognised by project id.
pub const CAPE_PROVIDER: &str = "orXAsira";

/// Visual effects, own crosshair, movable HUD and knife skins, with an in-game menu.
pub const VISUALS: AstraMod = AstraMod {
    id: "astra_visuals",
    name: "Astra Visuals",
    summary: "Polarlicht, Glühwürmchen, Lichtspur, 3D-Skins, Messer, Zoom, eigenes Fadenkreuz und HUD – Menü im Spiel.",
    builds: &[Build {
        file: "astra-visuals-1.1.0+mc1.21.11.jar",
        bytes: include_bytes!("../../../assets/mods/astra-visuals-1.1.0+mc1.21.11.jar"),
        minecraft: ("1.21.11", "1.21.12"),
        jvm_args: "",
    }],
    needs: &[FABRIC_API],
};

/// Modrinth project id of Fabric API.
pub const FABRIC_API: &str = "P7dR8mSH";

pub const ALL: &[AstraMod] = &[FPS_BOOST, CAPES, VISUALS];

impl AstraMod {
    /// The build for this instance; `None` if the mod does not support it.
    pub fn build_for(&self, cfg: &InstanceConfig) -> Option<&'static Build> {
        // Astra mods are Fabric mods; Quilt runs them too.
        if !matches!(cfg.loader, Loader::Fabric | Loader::Quilt) {
            return None;
        }
        self.builds.iter().find(|b| {
            at_least(&cfg.minecraft, b.minecraft.0) && !at_least(&cfg.minecraft, b.minecraft.1)
        })
    }

    /// Why the mod cannot be added to this instance, or `None`.
    pub fn unavailable_reason(&self, cfg: &InstanceConfig) -> Option<String> {
        if !matches!(cfg.loader, Loader::Fabric | Loader::Quilt) {
            return Some("Benötigt Fabric oder Quilt.".into());
        }
        let (from, to) = (
            self.builds.first().map_or("", |b| b.minecraft.0),
            self.builds.last().map_or("", |b| b.minecraft.1),
        );
        self.build_for(cfg)
            .is_none()
            .then(|| format!("Für Minecraft {from} bis {} verfügbar.", last_supported(to)))
    }
}

/// "26.4" (exclusive bound) is shown as "26.3".
fn last_supported(exclusive: &str) -> String {
    match exclusive.rsplit_once('.') {
        Some((head, minor)) => match minor.parse::<u32>() {
            Ok(n) if n > 0 => format!("{head}.{}", n - 1),
            _ => exclusive.to_owned(),
        },
        None => exclusive.to_owned(),
    }
}

impl AstraMod {
    /// Whether this instance gets the mod.
    pub fn fits(&self, cfg: &InstanceConfig) -> bool {
        self.build_for(cfg).is_some()
    }

    /// Whether one of its jars is in `mods/` (switched off counts too).
    pub fn installed(&self, game_dir: &Path) -> bool {
        let mods = game_dir.join("mods");
        self.builds.iter().any(|b| {
            mods.join(b.file).is_file() || mods.join(format!("{}.disabled", b.file)).is_file()
        })
    }
}

/// Adds every Astra mod that supports this instance to `mods/` and returns the JVM arguments
/// their profiles recommend (to be stored in the instance).
pub fn install(cfg: &InstanceConfig, game_dir: &Path) -> std::io::Result<Vec<&'static str>> {
    install_mods(ALL, cfg, game_dir)
}

fn install_mods(
    mods: &[AstraMod],
    cfg: &InstanceConfig,
    game_dir: &Path,
) -> std::io::Result<Vec<&'static str>> {
    let mut jvm_args = Vec::new();
    for m in mods {
        if let Some(b) = m.build_for(cfg) {
            remove_other_versions(&game_dir.join("mods"), b.file)?;
            crate::fs::write_atomic(&game_dir.join("mods").join(b.file), b.bytes)?;
            if !b.jvm_args.is_empty() {
                jvm_args.push(b.jvm_args);
            }
        }
    }
    Ok(jvm_args)
}

/// Removes other builds of the same mod (same name before the version, e.g. `astra-visuals-`),
/// switched off or not: Fabric refuses to start with one mod loaded twice.
fn remove_other_versions(mods: &Path, file: &str) -> std::io::Result<()> {
    let Some(prefix) = file
        .match_indices('-')
        .find(|(i, _)| file[i + 1..].starts_with(|c: char| c.is_ascii_digit()))
        .map(|(i, _)| &file[..=i])
    else {
        return Ok(());
    };
    let Ok(entries) = std::fs::read_dir(mods) else {
        return Ok(()); // no mods folder yet
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let jar = name.trim_end_matches(".disabled");
        if name.starts_with(prefix) && jar.ends_with(".jar") && jar != file {
            std::fs::remove_file(e.path())?;
        }
    }
    Ok(())
}

/// Installs what the Astra mods of this instance need from Modrinth (Cape Provider with Fabric
/// API), with the same plan as any Modrinth install: already installed projects are skipped.
/// Network trouble is reported, never fatal: the instance works without it.
pub async fn install_needs(inst: &crate::instance::Instance) -> Result<(), String> {
    use crate::instance::content::Kind;
    let dir = inst.game_dir();
    let needs: Vec<&str> = ALL
        .iter()
        .filter(|m| m.fits(&inst.config) && m.installed(&dir))
        .flat_map(|m| m.needs.iter().copied())
        .collect();
    for project in needs {
        let installed = crate::modrinth::installed(&dir, &[Kind::Mod]).await?;
        if installed.contains_key(project) {
            continue;
        }
        let plan = crate::modrinth::plan(project, Kind::Mod, &inst.config, &installed).await?;
        crate::modrinth::install(&plan, &dir, None, false, &|_, _| {}).await?;
    }
    Ok(())
}

/// JVM arguments that Astra Mods wrote into instances up to 0.10.0.
const OLD_JVM_ARGS: [&str; 2] = ["-XX:+UseZGC -XX:+ZGenerational", "-XX:+UseZGC"];

/// Cape Provider's first-run provider list, and Astra's: only Astra capes (plus Minecraft's own,
/// which Cape Provider always shows). Every extra provider means more downloads per player.
const CAPE_PROVIDER_DEFAULTS: [&str; 3] =
    ["minecraftcapes", "mod-cape-provider", "mod-astra_capes"];
/// Astra's own provider: the "astra" entry Astra writes to `remoteCustomProviders`. It reads the
/// cape service's animated route with Cape Provider's "sprite" resolver, so animated capes move
/// (static capes are a single frame there).
const ASTRA_CAPE_PROVIDERS: [&str; 1] = ["astra"];
/// Astra first, then the established services Cape Provider can read (Astra's "show capes of
/// other services" switch). Cape Provider asks them in this order and shows the first cape found.
const FOREIGN_CAPE_PROVIDERS: [&str; 5] = [
    "astra",
    "optifine",
    "minecraftcapes",
    "labymod",
    "cosmetica",
];
/// The same two lists as Astra 1.1 wrote them (static capes through the Astra Capes mod entry);
/// they are moved to the new ones, keeping the player's choice.
const OLD_ASTRA_CAPE_PROVIDERS: [&str; 1] = ["mod-astra_capes"];
const OLD_FOREIGN_CAPE_PROVIDERS: [&str; 5] = [
    "mod-astra_capes",
    "optifine",
    "minecraftcapes",
    "labymod",
    "cosmetica",
];

/// Astra's entry for Cape Provider's `remoteCustomProviders`. Also the line players without Astra
/// add to their `config/cape-provider/config.json` to see Astra capes (animated ones included).
pub fn cape_provider_remote_entry() -> serde_json::Value {
    serde_json::json!({
        "id": "astra",
        "name": "Astra Client",
        "uriTemplate": format!("{}/v1/animated/$id", crate::capes::API),
        "textureResolverId": "sprite",
        "rateLimitedReqPerSec": 20,
    })
}

fn is_astra_list(list: &[&str]) -> bool {
    [
        &ASTRA_CAPE_PROVIDERS[..],
        &FOREIGN_CAPE_PROVIDERS,
        &OLD_ASTRA_CAPE_PROVIDERS,
        &OLD_FOREIGN_CAPE_PROVIDERS,
    ]
    .contains(&list)
}

fn is_foreign_list(list: &[&str]) -> bool {
    list == FOREIGN_CAPE_PROVIDERS || list == OLD_FOREIGN_CAPE_PROVIDERS
}

/// Makes sure Cape Provider knows Astra's provider entry, then sets the provider list `choose`
/// picks from the current list and whether the file exists (`None`: leave the list alone).
/// A config that is not valid JSON is never touched. Returns whether the file changed.
fn edit_cape_config(
    game_dir: &Path,
    choose: impl FnOnce(&[&str], bool) -> Option<&'static [&'static str]>,
) -> std::io::Result<bool> {
    let file = cape_provider_config(game_dir);
    let mut config: serde_json::Value = match std::fs::read(&file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        },
        Err(_) => serde_json::json!({}),
    };
    let current: Vec<String> = provider_ids(&config)
        .into_iter()
        .map(String::from)
        .collect();
    let current: Vec<&str> = current.iter().map(String::as_str).collect();
    let mut changed = false;
    if let Some(wanted) = choose(&current, file.exists())
        && current != wanted
    {
        config["activeProviderIds"] = serde_json::json!(wanted);
        changed = true;
    }
    let entry = cape_provider_remote_entry();
    let mut remotes: Vec<serde_json::Value> = config["remoteCustomProviders"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !remotes.contains(&entry) {
        remotes.retain(|r| r["id"] != entry["id"]);
        remotes.push(entry);
        config["remoteCustomProviders"] = serde_json::Value::Array(remotes);
        changed = true;
    }
    if changed {
        let json = serde_json::to_vec_pretty(&config).map_err(std::io::Error::other)?;
        crate::fs::write_atomic(&file, &json)?;
    }
    Ok(changed)
}

/// Shows (or stops showing) the capes of other services in this instance. Only a provider list
/// that Astra manages (Cape Provider's first-run list or one of Astra's lists) is changed;
/// a list the player arranged in Cape Provider's menu stays as it is. Returns whether it changed.
pub fn set_foreign_capes(game_dir: &Path, on: bool) -> std::io::Result<bool> {
    edit_cape_config(game_dir, |current, exists| {
        let managed =
            !exists || same_set(current, &CAPE_PROVIDER_DEFAULTS) || is_astra_list(current);
        managed.then_some(if on {
            &FOREIGN_CAPE_PROVIDERS[..]
        } else {
            &ASTRA_CAPE_PROVIDERS[..]
        })
    })
}

/// Applies the "capes of other services" switch to an instance that has Astra Capes.
pub fn sync_foreign_capes(inst: &crate::instance::Instance, on: bool) -> std::io::Result<()> {
    let has_astra_capes = std::fs::read_dir(inst.game_dir().join("mods"))
        .map(|d| {
            d.flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("astra-capes"))
        })
        .unwrap_or(false);
    if has_astra_capes {
        set_foreign_capes(&inst.game_dir(), on)?;
    }
    Ok(())
}

fn cape_provider_config(game_dir: &Path) -> std::path::PathBuf {
    game_dir
        .join("config")
        .join("cape-provider")
        .join("config.json")
}

fn provider_ids(config: &serde_json::Value) -> Vec<&str> {
    config["activeProviderIds"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default()
}

fn same_set(a: &[&str], b: &[&str]) -> bool {
    a.len() == b.len() && b.iter().all(|x| a.contains(x))
}

/// Undoes defaults that earlier Astra versions set and that cost FPS, before the game starts.
/// Only values exactly as Astra wrote them are changed; anything the player edited stays.
/// Returns the instance as it is now on disk.
pub fn retire_old_defaults(
    inst: &crate::instance::Instance,
) -> std::io::Result<crate::instance::Instance> {
    let mut inst = inst.clone();
    let mods = inst.game_dir().join("mods");
    let astra_installed = |prefix: &str| {
        std::fs::read_dir(&mods)
            .map(|d| {
                d.flatten()
                    .any(|e| e.file_name().to_string_lossy().starts_with(prefix))
            })
            .unwrap_or(false)
    };
    if astra_installed("astra-fps-boost") && OLD_JVM_ARGS.contains(&inst.config.jvm_args.trim()) {
        tracing::info!(
            "{}: removing ZGC flags set by an older Astra version",
            inst.config.name
        );
        inst.config.jvm_args.clear();
        crate::instance::save(&inst)?;
    }
    if astra_installed("astra-capes") {
        limit_cape_providers(&inst.game_dir(), true)?;
    }
    refresh_installed(&inst.config, &inst.game_dir())?;
    Ok(inst)
}

/// Brings Astra mods that are installed and switched on up to the build this launcher ships
/// (new features reach existing instances). Mods the player switched off or removed stay so.
fn refresh_installed(cfg: &InstanceConfig, game_dir: &Path) -> std::io::Result<()> {
    let mods = game_dir.join("mods");
    let Ok(entries) = std::fs::read_dir(&mods) else {
        return Ok(());
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    for m in ALL {
        let Some(b) = m.build_for(cfg) else { continue };
        let prefix = b
            .file
            .split('-')
            .take_while(|p| !p.starts_with(|c: char| c.is_ascii_digit()))
            .collect::<Vec<_>>()
            .join("-")
            + "-";
        let active = names
            .iter()
            .any(|n| n.starts_with(&prefix) && n.ends_with(".jar"));
        let current = mods.join(b.file);
        let stale = !current.is_file() || std::fs::read(&current)? != b.bytes;
        if active && stale {
            tracing::info!("updating {} to {}", m.id, b.file);
            remove_other_versions(&mods, b.file)?;
            crate::fs::write_atomic(&current, b.bytes)?;
        }
    }
    Ok(())
}

/// Cape Provider asks only the Astra cape service. `only_defaults`: change an existing config
/// only while it still has Cape Provider's untouched first-run list.
fn limit_cape_providers(game_dir: &Path, only_defaults: bool) -> std::io::Result<()> {
    edit_cape_config(game_dir, |current, exists| {
        // One of Astra's lists (the player may have switched other services on): keep the
        // choice, moved to the current provider ids.
        if is_astra_list(current) {
            return Some(if is_foreign_list(current) {
                &FOREIGN_CAPE_PROVIDERS[..]
            } else {
                &ASTRA_CAPE_PROVIDERS[..]
            });
        }
        if exists && only_defaults && !same_set(current, &CAPE_PROVIDER_DEFAULTS) {
            return None;
        }
        Some(&ASTRA_CAPE_PROVIDERS[..])
    })
    .map(|_| ())
}

/// Adds the Astra mods to an instance and stores their JVM arguments in it.
/// Returns the instance as it is now on disk (mod count updated).
pub fn add_to(inst: &crate::instance::Instance) -> std::io::Result<crate::instance::Instance> {
    add(inst, ALL)
}

/// Adds only these Astra mods (e.g. one switched on later in the instance settings).
pub fn add(
    inst: &crate::instance::Instance,
    mods: &[AstraMod],
) -> std::io::Result<crate::instance::Instance> {
    let mut inst = inst.clone();
    if mods.iter().any(|m| m.id == CAPES.id) && CAPES.fits(&inst.config) {
        limit_cape_providers(&inst.game_dir(), false)?;
    }
    for arg in install_mods(mods, &inst.config, &inst.game_dir())? {
        if !inst.config.jvm_args.contains(arg) {
            inst.config.jvm_args = format!("{} {arg}", inst.config.jvm_args).trim().to_owned();
        }
    }
    crate::instance::save(&inst)?;
    crate::instance::load(&inst.dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_capes_switch_changes_only_lists_astra_manages() {
        let dir = std::env::temp_dir().join(format!("astra-foreign-capes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let read = || {
            let v: serde_json::Value =
                serde_json::from_slice(&std::fs::read(cape_provider_config(&dir)).unwrap())
                    .unwrap();
            v["activeProviderIds"].clone()
        };
        assert!(set_foreign_capes(&dir, true).unwrap());
        assert_eq!(read(), serde_json::json!(FOREIGN_CAPE_PROVIDERS));
        assert!(!set_foreign_capes(&dir, true).unwrap(), "already on");
        // Launch keeps the player's choice instead of resetting it to Astra only.
        limit_cape_providers(&dir, true).unwrap();
        limit_cape_providers(&dir, false).unwrap();
        assert_eq!(read(), serde_json::json!(FOREIGN_CAPE_PROVIDERS));
        assert!(set_foreign_capes(&dir, false).unwrap());
        assert_eq!(read(), serde_json::json!(ASTRA_CAPE_PROVIDERS));
        // A list arranged in Cape Provider's own menu is never touched; other keys survive.
        std::fs::write(
            cape_provider_config(&dir),
            r#"{"activeProviderIds":["optifine","astra"],"onlyLoadForSelf":true}"#,
        )
        .unwrap();
        set_foreign_capes(&dir, true).unwrap(); // only adds Astra's provider entry
        assert_eq!(read(), serde_json::json!(["optifine", "astra"]));
        assert!(
            !set_foreign_capes(&dir, true).unwrap(),
            "nothing left to change"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn remote_entry_reads_animated_capes_by_uuid() {
        let e = cape_provider_remote_entry();
        assert_eq!(e["id"], "astra");
        assert_eq!(e["textureResolverId"], "sprite");
        assert!(
            e["uriTemplate"]
                .as_str()
                .unwrap()
                .ends_with("/v1/animated/$id")
        );
    }

    #[test]
    fn lists_of_astra_1_1_move_to_the_animated_provider_keeping_the_choice() {
        let dir = std::env::temp_dir().join(format!("astra-cape-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(cape_provider_config(&dir).parent().unwrap()).unwrap();
        let read = || -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(cape_provider_config(&dir)).unwrap()).unwrap()
        };
        for (old, new) in [
            (&OLD_ASTRA_CAPE_PROVIDERS[..], &ASTRA_CAPE_PROVIDERS[..]),
            (&OLD_FOREIGN_CAPE_PROVIDERS[..], &FOREIGN_CAPE_PROVIDERS[..]),
        ] {
            let old = serde_json::json!({
                "activeProviderIds": old,
                "remoteCustomProviders": [{ "id": "mine", "uriTemplate": "https://x/$id" }],
            });
            std::fs::write(cape_provider_config(&dir), old.to_string()).unwrap();
            limit_cape_providers(&dir, true).unwrap();
            let v = read();
            assert_eq!(v["activeProviderIds"], serde_json::json!(new));
            let remotes = v["remoteCustomProviders"].as_array().unwrap();
            assert_eq!(remotes.len(), 2, "the player's own entry stays");
            assert!(remotes.contains(&cape_provider_remote_entry()));
            assert!(
                !edit_cape_config(&dir, |_, _| None).unwrap(),
                "not rewritten again"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn cfg(mc: &str, loader: Loader) -> InstanceConfig {
        InstanceConfig {
            minecraft: mc.into(),
            loader,
            ..Default::default()
        }
    }

    #[test]
    fn builds_cover_exactly_the_supported_versions() {
        let file = |mc: &str| {
            FPS_BOOST
                .build_for(&cfg(mc, Loader::Fabric))
                .map(|b| b.file)
        };
        assert!(file("1.21.7").unwrap().contains("1.21.7-1.21.11"));
        assert!(file("1.21.11").unwrap().contains("1.21.7-1.21.11"));
        assert!(file("26.1").unwrap().contains("26.1-26.3"));
        assert!(file("26.3").unwrap().contains("26.1-26.3"));
        for unsupported in ["1.21.6", "1.20.1", "26.4", "24w14a"] {
            assert!(file(unsupported).is_none(), "{unsupported}");
        }
        assert!(
            FPS_BOOST
                .build_for(&cfg("1.21.11", Loader::Quilt))
                .is_some()
        );
        assert!(
            FPS_BOOST
                .build_for(&cfg("1.21.11", Loader::NeoForge))
                .is_none()
        );
        assert!(
            FPS_BOOST
                .unavailable_reason(&cfg("1.21.11", Loader::Vanilla))
                .is_some()
        );
    }

    #[test]
    fn old_defaults_are_retired_but_player_settings_stay() {
        let dir = crate::tests::temp_dir("astra_mods_retire");
        let mut c = cfg("1.21.11", Loader::Fabric);
        c.name = "Old".into();
        c.jvm_args = "-XX:+UseZGC -XX:+ZGenerational".into();
        let inst = crate::instance::create(&dir, c).unwrap();
        let mods = inst.game_dir().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(
            mods.join("astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar"),
            b"x",
        )
        .unwrap();
        std::fs::write(mods.join("astra-capes-1.0.0.jar"), b"x").unwrap();
        let conf = inst.game_dir().join("config/cape-provider/config.json");
        std::fs::create_dir_all(conf.parent().unwrap()).unwrap();
        std::fs::write(
            &conf,
            r#"{"activeProviderIds":["minecraftcapes","mod-cape-provider","mod-astra_capes"],"useDefaultProvider":true}"#,
        )
        .unwrap();

        let done = retire_old_defaults(&inst).unwrap();
        assert_eq!(done.config.jvm_args, "");
        assert_eq!(
            crate::instance::load(&inst.dir).unwrap().config.jvm_args,
            ""
        );
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&conf).unwrap()).unwrap();
        assert_eq!(v["activeProviderIds"], serde_json::json!(["astra"]));
        assert_eq!(v["useDefaultProvider"], true, "other settings are kept");

        // The player's own choices are never touched.
        let mut mine = done.clone();
        mine.config.jvm_args = "-XX:+UseZGC -Xss4m".into();
        crate::instance::save(&mine).unwrap();
        std::fs::write(
            &conf,
            r#"{"activeProviderIds":["minecraftcapes","mod-astra_capes"]}"#,
        )
        .unwrap();
        let kept = retire_old_defaults(&mine).unwrap();
        assert_eq!(kept.config.jvm_args, "-XX:+UseZGC -Xss4m");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&conf).unwrap()).unwrap();
        assert_eq!(
            v["activeProviderIds"],
            serde_json::json!(["minecraftcapes", "mod-astra_capes"])
        );
    }

    #[test]
    fn capes_cover_cape_provider_versions_and_name_their_range() {
        assert!(CAPES.fits(&cfg("1.21", Loader::Fabric)));
        assert!(CAPES.fits(&cfg("1.21.4", Loader::Quilt)));
        assert!(CAPES.fits(&cfg("26.3", Loader::Fabric)));
        assert!(!CAPES.fits(&cfg("1.20.1", Loader::Fabric)));
        assert!(!CAPES.fits(&cfg("1.21.4", Loader::NeoForge)));
        assert_eq!(
            CAPES
                .unavailable_reason(&cfg("1.20.1", Loader::Fabric))
                .as_deref(),
            Some("Für Minecraft 1.21 bis 26.3 verfügbar.")
        );
        assert_eq!(
            FPS_BOOST
                .unavailable_reason(&cfg("1.20.1", Loader::Fabric))
                .as_deref(),
            Some("Für Minecraft 1.21.7 bis 26.3 verfügbar.")
        );
        assert_eq!(CAPES.needs, [CAPE_PROVIDER]);
        assert!(VISUALS.fits(&cfg("1.21.11", Loader::Fabric)));
        assert!(!VISUALS.fits(&cfg("1.21.10", Loader::Fabric)));
        assert_eq!(VISUALS.needs, [FABRIC_API]);
    }

    #[test]
    fn bundled_jars_are_real_fabric_mods() {
        for b in ALL.iter().flat_map(|m| m.builds) {
            let dir = crate::tests::temp_dir("astra_mods_jar");
            let path = dir.join(b.file);
            std::fs::write(&path, b.bytes).unwrap();
            assert!(
                crate::instance::content::is_mod_archive(&path),
                "{}",
                b.file
            );
        }
    }

    #[test]
    fn install_writes_the_matching_jar_and_returns_jvm_args() {
        let dir = crate::tests::temp_dir("astra_mods_install");
        let args = install(&cfg("1.21.11", Loader::Fabric), &dir).unwrap();
        assert!(args.is_empty(), "no GC flags since 0.10.1");
        assert!(
            dir.join("mods/astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar")
                .is_file()
        );
        assert!(
            install(&cfg("1.21.11", Loader::Forge), &dir.join("x"))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn install_replaces_older_versions_of_the_same_mod() {
        let dir = crate::tests::temp_dir("astra_mods_upgrade");
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        for old in [
            "astra-visuals-1.0.0+mc1.21.11.jar",
            "astra-visuals-0.9.0.jar.disabled",
        ] {
            std::fs::write(mods.join(old), b"old").unwrap();
        }
        std::fs::write(mods.join("astra-visualsx-1.0.jar"), b"other mod").unwrap();
        install(&cfg("1.21.11", Loader::Fabric), &dir).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&mods)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("astra-visuals"))
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "astra-visuals-1.1.0+mc1.21.11.jar",
                "astra-visualsx-1.0.jar"
            ]
        );
    }

    #[test]
    fn launch_updates_installed_astra_mods_but_not_switched_off_ones() {
        let dir = crate::tests::temp_dir("astra_mods_refresh");
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let c = cfg("1.21.11", Loader::Fabric);
        let visuals = VISUALS.build_for(&c).unwrap();
        let fps = FPS_BOOST.build_for(&c).unwrap();
        // Same file name, older content (an earlier launcher's build) and an older version name.
        std::fs::write(mods.join(visuals.file), b"old build").unwrap();
        std::fs::write(mods.join("astra-fps-boost-0.9.0.jar"), b"old").unwrap();
        // Switched off by the player: stays off and untouched.
        let capes = CAPES.build_for(&c).unwrap();
        let off = format!("{}.disabled", capes.file);
        std::fs::write(mods.join(&off), b"off").unwrap();
        refresh_installed(&c, &dir).unwrap();
        assert_eq!(
            std::fs::read(mods.join(visuals.file)).unwrap(),
            visuals.bytes
        );
        assert_eq!(std::fs::read(mods.join(fps.file)).unwrap(), fps.bytes);
        assert!(!mods.join("astra-fps-boost-0.9.0.jar").exists());
        assert_eq!(std::fs::read(mods.join(&off)).unwrap(), b"off");
        assert!(!mods.join(capes.file).exists());
        // Not installed at all: not added.
        let empty = crate::tests::temp_dir("astra_mods_refresh_none");
        std::fs::create_dir_all(empty.join("mods")).unwrap();
        refresh_installed(&c, &empty).unwrap();
        assert_eq!(std::fs::read_dir(empty.join("mods")).unwrap().count(), 0);
    }

    #[test]
    fn add_to_keeps_user_jvm_args_and_does_not_duplicate() {
        let dir = crate::tests::temp_dir("astra_mods_add");
        let mut c = cfg("26.3", Loader::Fabric);
        c.name = "A".into();
        c.jvm_args = "-Dfoo=1".into();
        let inst = crate::instance::create(&dir, c).unwrap();
        let once = add_to(&inst).unwrap();
        let twice = add_to(&once).unwrap();
        assert_eq!(twice.config.jvm_args, "-Dfoo=1");
        // FPS Boost and Astra Capes, each once.
        assert_eq!(twice.mods, 2);
    }

    #[test]
    fn one_mod_can_be_added_later() {
        let dir = crate::tests::temp_dir("astra_mods_later");
        let mut c = cfg("1.21.11", Loader::Fabric);
        c.name = "Later".into();
        let inst = crate::instance::create(&dir, c).unwrap();
        assert!(!FPS_BOOST.installed(&inst.game_dir()));
        let inst = add(&inst, std::slice::from_ref(&FPS_BOOST)).unwrap();
        assert!(FPS_BOOST.installed(&inst.game_dir()));
        assert!(!CAPES.installed(&inst.game_dir()), "only the chosen mod");
        assert_eq!(inst.mods, 1);
        let mods = inst.game_dir().join("mods");
        let jar = mods.join("astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar");
        std::fs::rename(
            &jar,
            mods.join("astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar.disabled"),
        )
        .unwrap();
        assert!(
            FPS_BOOST.installed(&inst.game_dir()),
            "switched off still counts"
        );
    }

    /// Real Modrinth: `cargo test -p astra-core astra_capes_live -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs network"]
    async fn astra_capes_live() {
        let dir = crate::tests::temp_dir("astra_capes_live");
        let mut c = cfg("1.21.11", Loader::Fabric);
        c.name = "Capes".into();
        let inst = add_to(&crate::instance::create(&dir, c).unwrap()).unwrap();
        install_needs(&inst).await.unwrap();
        // Second run: everything already there, nothing downloaded again.
        install_needs(&inst).await.unwrap();
        let mut files: Vec<String> = std::fs::read_dir(inst.game_dir().join("mods"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        println!("{files:?}");
        assert!(files.iter().any(|f| f.starts_with("cape-provider")));
        assert!(files.iter().any(|f| f.starts_with("fabric-api")));
        assert!(files.iter().any(|f| f == "astra-capes-1.0.0.jar"));
        assert_eq!(files.len(), 4);
    }
}
