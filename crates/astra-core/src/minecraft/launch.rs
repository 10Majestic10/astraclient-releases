//! Prepares everything an instance needs (Java, loader, libraries, assets) and runs the game.
//! Runs entirely in the background; progress is reported through a callback.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::download::{self, Download};
use super::meta::{self, Features};
use super::{Error, Progress, Result, Stage, java, loader};
use crate::Paths;
use crate::instance::{self, Instance, Loader};

/// The signed-in player (from `auth::Session`).
#[derive(Clone)]
pub struct Account {
    pub name: String,
    pub uuid: String,
    pub token: String,
}

/// A game that exits with an error this soon after starting counts as a failed start.
const EARLY_EXIT_SECS: u64 = 30;

/// Installs what is missing, starts the game and waits until it is closed.
/// Returns the seconds played (also recorded in the instance).
pub async fn run(
    paths: &Paths,
    instance: &Instance,
    account: &Account,
    report: &(dyn Fn(Progress) + Send + Sync),
) -> Result<u64> {
    let shared = paths.shared_dir();
    // Older Astra defaults that cost FPS are undone before the arguments are built.
    let retired = crate::astra_mods::retire_old_defaults(instance);
    let instance = match &retired {
        Ok(fresh) => fresh,
        Err(e) => {
            tracing::warn!("could not update old defaults: {e}");
            instance
        }
    };
    let settings = crate::config::Config::load(&paths.config_file());
    if let Err(e) = crate::astra_mods::sync_foreign_capes(instance, settings.foreign_capes) {
        tracing::warn!("could not apply the cape services switch: {e}");
    }
    let cfg = &instance.config;
    report(Progress::new(Stage::Game));
    let vanilla = meta::resolve(&shared, &cfg.minecraft).await?;
    let java = match &cfg.java_path {
        Some(path) if path.is_file() => path.clone(),
        Some(path) => {
            return Err(Error::NotFound(format!("Java {}", path.display())));
        }
        None => {
            java::ensure(&shared, vanilla.java_component(), &|done, total| {
                report(Progress {
                    stage: Stage::Java,
                    done,
                    total,
                });
            })
            .await?
        }
    };

    let id = match cfg.loader {
        Loader::Vanilla => cfg.minecraft.clone(),
        kind => {
            report(Progress::new(Stage::Loader));
            let version = match &cfg.loader_version {
                Some(v) => v.clone(),
                None => loader::versions(kind, &cfg.minecraft).await?.remove(0),
            };
            loader::install(kind, &cfg.minecraft, &version, &shared, &java).await?
        }
    };
    let v = meta::resolve(&shared, &id).await?;

    let libraries_dir = shared.join("libraries");
    let libraries = meta::libraries(&v, &libraries_dir);
    let mut downloads: Vec<Download> = libraries
        .iter()
        .filter_map(|l| l.download.clone())
        .collect();
    let jar = client_jar_name(cfg.loader, &cfg.minecraft, &id);
    let client_jar = shared
        .join("versions")
        .join(&jar)
        .join(format!("{jar}.jar"));
    if let Some(c) = v.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        downloads.push(Download {
            url: c.url.clone(),
            path: client_jar.clone(),
            sha1: c.sha1.clone(),
            size: c.size,
        });
    }
    let index = v
        .asset_index
        .clone()
        .ok_or_else(|| Error::NotFound(format!("asset index for {id}")))?;
    let (assets, objects) = meta::assets(&shared, &index).await?;
    downloads.extend(objects);
    // Mojang's log4j configuration, which also closes Log4Shell on 1.7–1.18.
    let log_config = v
        .logging
        .as_ref()
        .and_then(|l| l.client.as_ref())
        .and_then(|c| {
            let path = super::safe_join(&shared.join("assets").join("log_configs"), &c.file.id)?;
            downloads.push(Download {
                url: c.file.url.clone(),
                path: path.clone(),
                sha1: Some(c.file.sha1.clone()),
                size: c.file.size,
            });
            Some(c.argument.replace("${path}", &path.to_string_lossy()))
        });
    download::all(downloads, &|done, total| {
        report(Progress {
            stage: Stage::Game,
            done,
            total,
        });
    })
    .await?;
    if let Some(missing) = libraries.iter().find(|l| !l.path.is_file()) {
        return Err(Error::Install(format!(
            "library missing: {}",
            missing.path.display()
        )));
    }

    report(Progress::new(Stage::Starting));
    let game_dir = instance.game_dir();
    std::fs::create_dir_all(&game_dir)?;
    let natives_dir = instance.dir.join("natives");
    let natives: Vec<PathBuf> = libraries
        .iter()
        .filter(|l| l.natives)
        .map(|l| l.path.clone())
        .collect();
    let assets_root = shared.join("assets");
    let game_assets = if assets.is_virtual {
        assets_root.join("virtual").join(&index.id)
    } else if assets.map_to_resources {
        game_dir.join("resources")
    } else {
        assets_root.clone()
    };
    {
        let (natives_dir, game_assets, assets_root) = (
            natives_dir.clone(),
            game_assets.clone(),
            assets_root.clone(),
        );
        let copy_assets = assets.is_virtual || assets.map_to_resources;
        tokio::task::spawn_blocking(move || -> std::io::Result<()> {
            extract_natives(&natives, &natives_dir)?;
            if copy_assets {
                copy_legacy_assets(&assets, &assets_root, &game_assets)?;
            }
            Ok(())
        })
        .await
        .map_err(|e| Error::Io(e.to_string()))??;
    }

    let mut classpath: Vec<String> = libraries
        .iter()
        .filter(|l| l.classpath)
        .map(|l| real_path(&l.path))
        .collect();
    classpath.push(real_path(&client_jar));
    let features = Features {
        custom_resolution: cfg.window_width.is_some() && cfg.window_height.is_some(),
    };
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let values: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", account.name.clone()),
        ("auth_uuid", account.uuid.clone()),
        ("auth_access_token", account.token.clone()),
        (
            "auth_session",
            format!("token:{}:{}", account.token, account.uuid),
        ),
        ("auth_xuid", String::new()),
        ("clientid", String::new()),
        ("user_type", "msa".into()),
        ("user_properties", "{}".into()),
        ("version_name", id.clone()),
        (
            "version_type",
            v.kind.clone().unwrap_or_else(|| "release".into()),
        ),
        ("game_directory", s(&game_dir)),
        ("assets_root", s(&assets_root)),
        ("game_assets", s(&game_assets)),
        ("assets_index_name", index.id.clone()),
        ("natives_directory", s(&natives_dir)),
        // Same spelling as the classpath: NeoForge matches its module path against it.
        ("library_directory", real_path(&libraries_dir)),
        ("classpath", classpath.join(";")),
        ("classpath_separator", ";".into()),
        ("launcher_name", "astra-client".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        (
            "resolution_width",
            cfg.window_width.unwrap_or(854).to_string(),
        ),
        (
            "resolution_height",
            cfg.window_height.unwrap_or(480).to_string(),
        ),
    ]);
    let (jvm, game) = meta::arguments(&v, features);
    let main_class = v
        .main_class
        .clone()
        .ok_or_else(|| Error::NotFound(format!("main class for {id}")))?;
    let mut args = vec![format!("-Xmx{}M", cfg.memory_mb.max(512))];
    // Astra Clips: the game learns where to hear about saved clips (Astra Visuals shows them).
    #[cfg(windows)]
    let clips_notifier = settings
        .clips
        .enabled
        .then(astra_clips::notify::Notifier::start)
        .and_then(|n| {
            n.map_err(|e| tracing::warn!("clips: no in-game notices: {e}"))
                .ok()
        });
    #[cfg(windows)]
    if let Some(n) = &clips_notifier {
        args.push(format!("-Dastra.clips.port={}", n.port()));
    }
    args.extend(log_config);
    args.extend(cfg.jvm_args.split_whitespace().map(str::to_owned));
    args.extend(jvm.iter().map(|a| meta::substitute(a, &values)));
    args.push(main_class);
    args.extend(game.iter().map(|a| meta::substitute(a, &values)));
    if v.arguments.is_none() && features.custom_resolution {
        args.extend([
            "--width".into(),
            values["resolution_width"].clone(),
            "--height".into(),
            values["resolution_height"].clone(),
        ]);
    }
    args.extend(cfg.game_args.split_whitespace().map(str::to_owned));
    if cfg.fullscreen {
        args.push("--fullscreen".into());
    }

    let logs = instance.dir.join("logs");
    std::fs::create_dir_all(&logs)?;
    let log_path = logs.join("launcher.log");
    let log = std::fs::File::create(&log_path)?;
    let mut cmd = tokio::process::Command::new(&java);
    cmd.args(&args)
        .current_dir(&game_dir)
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    loader::hide_console(&mut cmd);
    tracing::info!("starting {} ({id})", cfg.name);
    let started = Instant::now();
    let mut child = cmd.spawn()?;
    report(Progress::new(Stage::Running));
    // Other Astra players see the Astra badge at this name while the game runs.
    let presence = (!settings.hide_presence)
        .then(|| crate::presence::Presence::start(account.token.clone(), account.uuid.clone()));
    #[cfg(windows)]
    let clips = clips_notifier.zip(child.id()).map(|(notifier, pid)| {
        let source = astra_clips::recorder::Source {
            instance: cfg.name.clone(),
            minecraft: cfg.minecraft.clone(),
            loader: cfg.loader.label().into(),
        };
        astra_clips::recorder::Recorder::start(
            pid,
            settings.clips.clone(),
            source,
            clip_notice(notifier, settings.clips.hotkey),
        )
    });
    let status = child.wait().await;
    drop(presence);
    #[cfg(windows)]
    drop(clips);
    let status = status?;
    let played = started.elapsed().as_secs();
    tracing::info!("{} exited with {status} after {played} s", cfg.name);

    // Reload first: settings may have been changed while the game ran.
    if let Ok(mut fresh) = instance::load(&instance.dir) {
        fresh.config.last_played = Some(instance::now());
        fresh.config.play_seconds += played;
        if let Err(e) = instance::save(&fresh) {
            tracing::warn!("could not record play time: {e}");
        }
    }
    if !status.success() && played < EARLY_EXIT_SECS {
        return Err(Error::Crashed {
            code: status.code(),
            log: log_path,
        });
    }
    Ok(played)
}

/// Passes clip events to the game; without Astra Visuals in the game a system sound confirms.
#[cfg(windows)]
fn clip_notice(
    notifier: astra_clips::notify::Notifier,
    hotkey: astra_clips::Hotkey,
) -> impl Fn(astra_clips::recorder::Event) + Send + Sync + 'static {
    use astra_clips::recorder::Event;
    move |event| {
        let line = match &event {
            Event::Ready { seconds, .. } => format!("ready\t{seconds}\t{hotkey}"),
            Event::Saving => "saving".into(),
            Event::Saved { seconds, .. } => {
                let [.., h, m, _] = astra_clips::win::local_time();
                format!("saved\t{seconds}\t{h:02}:{m:02}")
            }
            Event::Failed(why) => format!("failed\t{why}"),
        };
        let shown = notifier.send(&line);
        if !shown && matches!(event, Event::Saved { .. } | Event::Failed(_)) {
            astra_clips::win::beep();
        }
    }
}

/// The path as the file system really stores it. Fabric compares classpath entries with the
/// real location of its own classes; where Windows redirects folders (packaged apps virtualise
/// `%LOCALAPPDATA%`), the two spellings differ and Fabric would load itself twice.
fn real_path(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let text = resolved.to_string_lossy();
    // Java does not understand the `\\?\` prefix canonicalize adds on Windows.
    text.strip_prefix(r"\\?\")
        .filter(|rest| !rest.starts_with("UNC"))
        .unwrap_or(&text)
        .to_owned()
}

/// Folder/file name of the vanilla client jar. Forge/NeoForge find (and hide) it by
/// `${version_name}.jar`; Fabric on unobfuscated 26.x loads it as is and must not see a jar named
/// `fabric-loader-*`, so every other loader keeps the vanilla name.
fn client_jar_name(loader: Loader, minecraft: &str, id: &str) -> String {
    match loader {
        Loader::Forge | Loader::NeoForge => id.to_owned(),
        _ => minecraft.to_owned(),
    }
}

/// DLLs from old-style natives jars, flat into a fresh folder.
fn extract_natives(jars: &[PathBuf], dir: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    for jar in jars {
        let mut zip =
            zip::ZipArchive::new(std::fs::File::open(jar)?).map_err(std::io::Error::other)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(std::io::Error::other)?;
            let Ok(name) = entry.name().map(|n| n.into_owned()) else {
                continue;
            };
            if name.starts_with("META-INF") || !name.ends_with(".dll") {
                continue;
            }
            let Some(file) = Path::new(&name).file_name() else {
                continue;
            };
            let mut bytes = Vec::new();
            entry
                .by_ref()
                .take(64 * 1024 * 1024)
                .read_to_end(&mut bytes)?;
            std::fs::write(dir.join(file), bytes)?;
        }
    }
    Ok(())
}

/// Versions before 1.7.3 read assets by name instead of hash.
fn copy_legacy_assets(index: &meta::AssetIndex, root: &Path, target: &Path) -> std::io::Result<()> {
    for (name, object) in &index.objects {
        let Some(dest) = super::safe_join(target, name) else {
            continue;
        };
        if dest.exists() || object.hash.len() < 2 {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let source = root
            .join("objects")
            .join(&object.hash[..2])
            .join(&object.hash);
        std::fs::copy(source, dest)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::InstanceConfig;

    #[test]
    fn real_paths_have_no_verbatim_prefix() {
        let dir = crate::tests::temp_dir("real_path");
        let file = dir.join("a.jar");
        std::fs::write(&file, b"x").unwrap();
        let real = real_path(&file);
        assert!(!real.starts_with(r"\\?\"), "{real}");
        assert!(std::path::Path::new(&real).is_file());
        // Missing files keep their path (the launcher reports them separately).
        assert!(real_path(&dir.join("missing.jar")).ends_with("missing.jar"));
    }

    #[test]
    fn client_jar_names_per_loader() {
        assert_eq!(
            client_jar_name(Loader::NeoForge, "1.21.1", "neoforge-21.1.267"),
            "neoforge-21.1.267"
        );
        assert_eq!(
            client_jar_name(Loader::Forge, "1.20.1", "1.20.1-forge-47.3.0"),
            "1.20.1-forge-47.3.0"
        );
        assert_eq!(
            client_jar_name(Loader::Fabric, "26.3", "fabric-loader-0.20.1-26.3"),
            "26.3"
        );
        assert_eq!(
            client_jar_name(Loader::Vanilla, "1.21.11", "1.21.11"),
            "1.21.11"
        );
    }

    /// Manual smoke test against the real servers (~1 GB download on first run):
    /// `cargo test -p astra-core launch_smoke -- --ignored --nocapture`.
    /// Uses the real shared folder, a temporary instance and an offline account; the game must
    /// reach the running state, then it is closed.
    #[tokio::test]
    #[ignore = "downloads Minecraft; run manually"]
    async fn launch_smoke() {
        let paths = crate::Paths::from_env().unwrap();
        let loader = match std::env::var("ASTRA_SMOKE_LOADER").as_deref() {
            Ok("fabric") => Loader::Fabric,
            Ok("neoforge") => Loader::NeoForge,
            _ => Loader::Vanilla,
        };
        let minecraft = std::env::var("ASTRA_SMOKE_MC").unwrap_or_else(|_| "1.21.4".into());
        let loader_version = match loader {
            Loader::Vanilla => None,
            l => Some(loader::versions(l, &minecraft).await.unwrap().remove(0)),
        };
        let dir = crate::tests::temp_dir("launch_smoke");
        let inst = crate::instance::create(
            &dir,
            InstanceConfig {
                name: "Smoke".into(),
                minecraft,
                loader,
                loader_version,
                ..Default::default()
            },
        )
        .unwrap();
        let account = Account {
            name: "Smoke".into(),
            uuid: "00000000000000000000000000000000".into(),
            token: "0".into(),
        };
        let reached = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = reached.clone();
        let report = move |p: Progress| {
            if p.stage == Stage::Running {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            if p.total == 0 || p.done == p.total {
                println!("{:?} {}/{}", p.stage, p.done, p.total);
            }
        };
        let task = {
            let inst = inst.clone();
            tokio::spawn(async move { run(&paths, &inst, &account, &report).await })
        };
        // Watch the game for 45 s after it started; a crash in that time fails the test.
        let mut running_for = 0;
        for _ in 0..900 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if task.is_finished() {
                break;
            }
            if reached.load(std::sync::atomic::Ordering::SeqCst) {
                running_for += 1;
                if running_for >= 45 {
                    break;
                }
            }
        }
        let finished = task.is_finished();
        if finished {
            println!("result: {:?}", task.await);
        } else {
            println!("game still running after 45 s (close it manually)");
        }
        let log = std::fs::read_to_string(inst.dir.join("logs/launcher.log")).unwrap_or_default();
        let tail: Vec<&str> = log.lines().rev().take(25).collect();
        println!("--- log tail ---");
        for line in tail.iter().rev() {
            println!("{line}");
        }
        assert!(!finished, "game exited early");
        assert!(
            reached.load(std::sync::atomic::Ordering::SeqCst),
            "game never started"
        );
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    use crate::instance::InstanceConfig;

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let target = to.join(e.file_name());
            if e.path().is_dir() {
                copy_dir(&e.path(), &target);
            } else if e.file_name() != "session.lock" {
                std::fs::copy(e.path(), &target).unwrap();
            }
        }
    }

    /// A/B frame-time measurement for Astra FPS Boost (manual, opens a game window):
    /// `ASTRA_BENCH_NAME=a ASTRA_BENCH_MOD=<jar> ASTRA_BENCH_WORLD=<save dir>
    ///  [ASTRA_BENCH_DISABLE=1] [ASTRA_BENCH_OPTIONS="maxFps:260"] [ASTRA_BENCH_JVM=…]
    ///  cargo test -p astra-core fps_benchmark -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "launches Minecraft; run manually"]
    async fn fps_benchmark() {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let paths = crate::Paths::from_env().unwrap();
        let dir = crate::tests::temp_dir(&format!("bench_{}", env("ASTRA_BENCH_NAME")));
        let mut jvm = format!("-Dastra.benchmark.seconds=45 {}", env("ASTRA_BENCH_JVM"));
        if !env("ASTRA_BENCH_DISABLE").is_empty() {
            jvm.push_str(" -Dastra.fpsboost.disable=true");
        }
        let inst = crate::instance::create(
            &dir,
            InstanceConfig {
                name: "Bench".into(),
                minecraft: env("ASTRA_MC"),
                loader: Loader::Fabric,
                loader_version: Some("0.20.1".into()),
                jvm_args: jvm,
                game_args: "--quickPlaySingleplayer AstraBench".into(),
                window_width: Some(1280),
                window_height: Some(720),
                ..Default::default()
            },
        )
        .unwrap();
        let game = inst.game_dir();
        std::fs::create_dir_all(game.join("mods")).unwrap();
        let jar = PathBuf::from(env("ASTRA_BENCH_MOD"));
        std::fs::copy(&jar, game.join("mods").join(jar.file_name().unwrap())).unwrap();
        copy_dir(
            Path::new(&env("ASTRA_BENCH_WORLD")),
            &game.join("saves/AstraBench"),
        );
        if !env("ASTRA_BENCH_OPTIONS").is_empty() {
            std::fs::write(
                game.join("options.txt"),
                env("ASTRA_BENCH_OPTIONS").replace(';', "\n"),
            )
            .unwrap();
        }
        let account = Account {
            name: "Bench".into(),
            uuid: "00000000000000000000000000000000".into(),
            token: "0".into(),
        };
        let limit = env("ASTRA_BENCH_TIMEOUT").parse().unwrap_or(600);
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(limit),
            run(&paths, &inst, &account, &|_| {}),
        )
        .await;
        println!("run: {result:?}");
        let log = std::fs::read_to_string(game.join("logs/latest.log")).unwrap_or_default();
        for line in log.lines().filter(|l| {
            l.contains("Astra FPS Boost")
                || l.contains("astra_fps_boost")
                || l.contains("Mixin apply")
                || l.contains("InvalidInjection")
        }) {
            println!("log: {line}");
        }
        let out = std::fs::read_to_string(game.join("astra-benchmark.json")).unwrap_or_default();
        println!("RESULT {} {}", env("ASTRA_BENCH_NAME"), out.trim());
        let options = std::fs::read_to_string(game.join("options.txt")).unwrap_or_default();
        println!(
            "options: {}",
            options
                .lines()
                .filter(|l| l.starts_with("maxFps") || l.starts_with("enableVsync"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert!(!out.is_empty(), "no benchmark result");
    }

    /// Frame times of a copy of a real instance (mods, config, options, one world), for A/B runs
    /// of JVM flags and mods. The original instance is never touched:
    /// `ASTRA_BENCH_NAME=a ASTRA_BENCH_FROM=<instance dir> ASTRA_BENCH_WORLD_NAME="New World"
    ///  [ASTRA_BENCH_JVM="-XX:+UseZGC"] [ASTRA_BENCH_REMOVE=cape-provider,astra-capes]
    ///  cargo test --release -p astra-core fps_benchmark_instance -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "launches Minecraft; run manually"]
    async fn fps_benchmark_instance() {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let paths = crate::Paths::from_env().unwrap();
        let from = crate::instance::load(Path::new(&env("ASTRA_BENCH_FROM"))).unwrap();
        let world = env("ASTRA_BENCH_WORLD_NAME");
        let dir = crate::tests::temp_dir(&format!("bench_inst_{}", env("ASTRA_BENCH_NAME")));
        let mut cfg = from.config.clone();
        cfg.name = "Bench".into();
        cfg.jvm_args = format!("-Dastra.benchmark.seconds=45 {}", env("ASTRA_BENCH_JVM"));
        // Game arguments are split at spaces: the copy gets a name without any.
        cfg.game_args = "--quickPlaySingleplayer AstraBench".into();
        cfg.window_width = Some(1280);
        cfg.window_height = Some(720);
        cfg.fullscreen = false;
        let inst = crate::instance::create(&dir, cfg).unwrap();
        let (src, game) = (from.game_dir(), inst.game_dir());
        for sub in ["mods", "config", "resourcepacks", "shaderpacks"] {
            if src.join(sub).is_dir() {
                copy_dir(&src.join(sub), &game.join(sub));
            }
        }
        std::fs::copy(src.join("options.txt"), game.join("options.txt")).unwrap();
        copy_dir(
            &src.join("saves").join(&world),
            &game.join("saves/AstraBench"),
        );
        for prefix in env("ASTRA_BENCH_REMOVE")
            .split(',')
            .filter(|p| !p.is_empty())
        {
            for e in std::fs::read_dir(game.join("mods")).unwrap().flatten() {
                if e.file_name().to_string_lossy().starts_with(prefix) {
                    std::fs::remove_file(e.path()).unwrap();
                }
            }
        }
        let account = Account {
            name: "Bench".into(),
            uuid: "00000000000000000000000000000000".into(),
            token: "0".into(),
        };
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(600),
            run(&paths, &inst, &account, &|_| {}),
        )
        .await;
        println!("run: {result:?}");
        let out = std::fs::read_to_string(game.join("astra-benchmark.json")).unwrap_or_default();
        println!("RESULT {} {}", env("ASTRA_BENCH_NAME"), out.trim());
        assert!(
            !out.is_empty(),
            "no benchmark result (see {})",
            game.join("logs").display()
        );
    }
}
