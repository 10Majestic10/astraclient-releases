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
    summary: "Hebt die 120-FPS-Grenze neuer Instanzen auf, drosselt das Spiel im Hintergrund, schaltet Telemetrie ab und sorgt für ruhigere Frametimes.",
    builds: &[
        Build {
            file: "astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar",
            bytes: include_bytes!(
                "../../../assets/mods/astra-fps-boost-1.0.0+mc1.21.7-1.21.11.jar"
            ),
            minecraft: ("1.21.7", "1.21.12"),
            // Generational ZGC: measured shorter frame-time spikes than G1 (Java 21 needs the flag).
            jvm_args: "-XX:+UseZGC -XX:+ZGenerational",
        },
        Build {
            file: "astra-fps-boost-1.0.0+mc26.1-26.3.jar",
            bytes: include_bytes!("../../../assets/mods/astra-fps-boost-1.0.0+mc26.1-26.3.jar"),
            minecraft: ("26.1", "26.4"),
            // Java 25: ZGC is generational by default.
            jvm_args: "-XX:+UseZGC",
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

pub const ALL: &[AstraMod] = &[FPS_BOOST, CAPES];

/// Announced, not yet available.
pub const COMING_SOON: &[(&str, &str)] = &[(
    "Astra Visuals",
    "Hochwertige Optik für Astra-Instanzen – kommt bald.",
)];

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
}

/// Adds every Astra mod that supports this instance to `mods/` and returns the JVM arguments
/// their profiles recommend (to be stored in the instance).
pub fn install(cfg: &InstanceConfig, game_dir: &Path) -> std::io::Result<Vec<&'static str>> {
    let mut jvm_args = Vec::new();
    for m in ALL {
        if let Some(b) = m.build_for(cfg) {
            crate::fs::write_atomic(&game_dir.join("mods").join(b.file), b.bytes)?;
            if !b.jvm_args.is_empty() {
                jvm_args.push(b.jvm_args);
            }
        }
    }
    Ok(jvm_args)
}

/// Installs what the Astra mods of this instance need from Modrinth (Cape Provider with Fabric
/// API), with the same plan as any Modrinth install: already installed projects are skipped.
/// Network trouble is reported, never fatal: the instance works without it.
pub async fn install_needs(inst: &crate::instance::Instance) -> Result<(), String> {
    use crate::instance::content::Kind;
    let needs: Vec<&str> = ALL
        .iter()
        .filter(|m| m.fits(&inst.config))
        .flat_map(|m| m.needs.iter().copied())
        .collect();
    let dir = inst.game_dir();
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

/// Adds the Astra mods to an instance and stores their JVM arguments in it.
/// Returns the instance as it is now on disk (mod count updated).
pub fn add_to(inst: &crate::instance::Instance) -> std::io::Result<crate::instance::Instance> {
    let mut inst = inst.clone();
    for arg in install(&inst.config, &inst.game_dir())? {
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
        assert_eq!(args, ["-XX:+UseZGC -XX:+ZGenerational"]);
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
    fn add_to_keeps_user_jvm_args_and_does_not_duplicate() {
        let dir = crate::tests::temp_dir("astra_mods_add");
        let mut c = cfg("26.3", Loader::Fabric);
        c.name = "A".into();
        c.jvm_args = "-Dfoo=1".into();
        let inst = crate::instance::create(&dir, c).unwrap();
        let once = add_to(&inst).unwrap();
        let twice = add_to(&once).unwrap();
        assert_eq!(twice.config.jvm_args, "-Dfoo=1 -XX:+UseZGC");
        // FPS Boost and Astra Capes, each once.
        assert_eq!(twice.mods, 2);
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
