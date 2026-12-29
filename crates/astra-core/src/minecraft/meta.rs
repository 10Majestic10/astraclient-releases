//! Mojang version metadata: the version list, version JSONs (with loader profiles that inherit
//! from them), library rules and launch arguments.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::download::{self, Download};
use super::{Error, Result};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const LIBRARIES: &str = "https://libraries.minecraft.net/";
const RESOURCES: &str = "https://resources.download.minecraft.net/";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    /// "release", "snapshot", "old_beta", "old_alpha".
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Manifest {
    pub versions: Vec<VersionEntry>,
}

/// The version list, newest first. Falls back to the cached copy when offline.
pub async fn manifest(shared: &Path) -> Result<Manifest> {
    let cache = shared.join("versions").join("version_manifest_v2.json");
    match crate::http::client().get(MANIFEST).send().await {
        Ok(r) if r.status().is_success() => {
            let bytes = r.bytes().await?;
            let manifest: Manifest =
                serde_json::from_slice(&bytes).map_err(|e| Error::Network(e.to_string()))?;
            if let Err(e) = crate::fs::write_atomic(&cache, &bytes) {
                tracing::warn!("could not cache version list: {e}");
            }
            Ok(manifest)
        }
        other => {
            let cached = std::fs::read(&cache)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok());
            cached.ok_or_else(|| match other {
                Err(e) => Error::from(e),
                Ok(r) => Error::Network(format!("version list: HTTP {}", r.status())),
            })
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    pub inherits_from: Option<String>,
    pub main_class: Option<String>,
    pub minecraft_arguments: Option<String>,
    pub arguments: Option<Arguments>,
    pub asset_index: Option<AssetIndexRef>,
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    pub java_version: Option<JavaVersion>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub logging: Option<Logging>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Arg>,
    #[serde(default)]
    pub jvm: Vec<Arg>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Arg {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: OneOrMany },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VersionDownloads {
    pub client: Option<Artifact>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Artifact {
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    /// Maven repository (Fabric/Quilt profiles).
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub natives: Option<HashMap<String, String>>,
    pub rules: Option<Vec<Rule>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LogFile,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LogFile {
    pub id: String,
    pub sha1: String,
    pub size: Option<u64>,
    pub url: String,
}

impl VersionJson {
    /// The Java runtime Mojang recommends; very old versions name none.
    pub fn java_component(&self) -> &str {
        self.java_version
            .as_ref()
            .map_or("jre-legacy", |j| j.component.as_str())
    }
}

pub fn version_file(shared: &Path, id: &str) -> PathBuf {
    shared.join("versions").join(id).join(format!("{id}.json"))
}

/// Reads a version JSON, downloading it from Mojang if it is a vanilla version not yet present,
/// and merges every parent it inherits from.
pub async fn resolve(shared: &Path, id: &str) -> Result<VersionJson> {
    let mut chain = vec![load(shared, id).await?];
    while let Some(parent) = chain.last().and_then(|v| v.inherits_from.clone()) {
        if chain.len() > 4 {
            return Err(Error::NotFound(format!("inheritance loop at {parent}")));
        }
        chain.push(load(shared, &parent).await?);
    }
    let mut merged = chain.pop().expect("chain has at least one version");
    while let Some(child) = chain.pop() {
        merged = merge(child, merged);
    }
    Ok(merged)
}

async fn load(shared: &Path, id: &str) -> Result<VersionJson> {
    let file = version_file(shared, id);
    if let Ok(bytes) = std::fs::read(&file)
        && let Ok(v) = serde_json::from_slice::<VersionJson>(&bytes)
    {
        return Ok(v);
    }
    let entry = manifest(shared)
        .await?
        .versions
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| Error::NotFound(format!("Minecraft {id}")))?;
    download::fetch(&Download {
        url: entry.url,
        path: file.clone(),
        sha1: Some(entry.sha1),
        size: None,
    })
    .await?;
    let bytes = std::fs::read(&file)?;
    serde_json::from_slice(&bytes).map_err(|e| Error::Io(format!("{id}.json: {e}")))
}

/// Loader profile on top of its parent: the child's libraries first (they win duplicates),
/// arguments appended, everything else inherited when missing.
fn merge(child: VersionJson, parent: VersionJson) -> VersionJson {
    let arguments = match (parent.arguments, child.arguments) {
        (Some(mut p), Some(c)) => {
            p.game.extend(c.game);
            p.jvm.extend(c.jvm);
            Some(p)
        }
        (p, c) => c.or(p),
    };
    let mut libraries = child.libraries;
    libraries.extend(parent.libraries);
    VersionJson {
        id: child.id,
        inherits_from: None,
        main_class: child.main_class.or(parent.main_class),
        minecraft_arguments: child.minecraft_arguments.or(parent.minecraft_arguments),
        arguments,
        asset_index: child.asset_index.or(parent.asset_index),
        downloads: child.downloads.or(parent.downloads),
        libraries,
        java_version: child.java_version.or(parent.java_version),
        kind: child.kind.or(parent.kind),
        logging: child.logging.or(parent.logging),
    }
}

/// Launcher features rules can ask for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Features {
    pub custom_resolution: bool,
}

/// Mojang's rule logic: the last matching rule decides; no rules = allowed.
pub fn allowed(rules: &[Rule], features: Features) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allow = false;
    for rule in rules {
        let os_ok = rule.os.as_ref().is_none_or(|os| {
            os.name.as_deref().is_none_or(|n| n == "windows")
                && os
                    .arch
                    .as_deref()
                    .is_none_or(|a| a != "x86" || cfg!(target_pointer_width = "32"))
        });
        let features_ok = rule.features.as_ref().is_none_or(|f| {
            f.iter().all(|(k, v)| {
                let on = k == "has_custom_resolution" && features.custom_resolution;
                on == *v
            })
        });
        if os_ok && features_ok {
            allow = rule.action == "allow";
        }
    }
    allow
}

/// `group:artifact:version[:classifier][@ext]` → relative Maven path.
pub fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let parts: Vec<&str> = coords.split(':').collect();
    let (group, artifact, version) = (parts.first()?, parts.get(1)?, parts.get(2)?);
    let file = match parts.get(3) {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Some(format!(
        "{}/{artifact}/{version}/{file}",
        group.replace('.', "/")
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct LibFile {
    pub path: PathBuf,
    /// `None`: installed by a loader installer, nothing to download.
    pub download: Option<Download>,
    pub classpath: bool,
    /// Old-style natives jar whose DLLs are extracted before start.
    pub natives: bool,
}

/// Libraries for this machine, duplicates removed (first one wins).
pub fn libraries(v: &VersionJson, libraries_dir: &Path) -> Vec<LibFile> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for lib in &v.libraries {
        if !allowed(
            lib.rules.as_deref().unwrap_or_default(),
            Features::default(),
        ) {
            continue;
        }
        let mut parts = lib.name.split('@').next().unwrap_or("").split(':');
        let (group, artifact, classifier) = (parts.next(), parts.next(), parts.nth(1));
        if classifier.is_some_and(|c| c.contains("natives-windows") && !native_for_this_arch(c)) {
            continue;
        }
        let key = format!("{group:?}:{artifact:?}:{classifier:?}");
        if let Some(classifier) = lib.natives.as_ref().and_then(|n| n.get("windows")) {
            let classifier = classifier.replace("${arch}", "64");
            if let Some(a) = lib
                .downloads
                .as_ref()
                .and_then(|d| d.classifiers.as_ref())
                .and_then(|c| c.get(&classifier))
                && seen.insert(format!("{key}:{classifier}"))
            {
                out.push(lib_file(a, &lib.name, libraries_dir, false, true));
            }
        }
        if !seen.insert(key) {
            continue;
        }
        if let Some(a) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            out.push(lib_file(a, &lib.name, libraries_dir, true, false));
        } else if lib.natives.is_none()
            && let Some(rel) = maven_path(&lib.name)
        {
            let base = lib.url.as_deref().unwrap_or(LIBRARIES);
            let base = base.trim_end_matches('/');
            out.push(LibFile {
                path: under(libraries_dir, &rel),
                download: Some(Download {
                    url: format!("{base}/{rel}"),
                    path: under(libraries_dir, &rel),
                    sha1: lib.sha1.clone(),
                    size: lib.size,
                }),
                classpath: true,
                natives: false,
            });
        }
    }
    out
}

/// `dir` + a `/`-separated relative path, with native separators: tools that compare classpath
/// entries by text (Fabric's system-library detection) must see the same spelling as the JVM.
/// Parts that could leave `dir` (`..`, drive letters, backslashes) are dropped: version JSON
/// comes from the network and from loader installers.
fn under(dir: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .filter(|p| !p.is_empty() && *p != "." && *p != ".." && !p.contains(['\\', ':']))
        .fold(dir.to_owned(), |p, c| p.join(c))
}

fn native_for_this_arch(classifier: &str) -> bool {
    let arm = classifier.contains("arm64");
    let x86 = classifier.ends_with("-x86");
    if cfg!(target_arch = "aarch64") {
        arm
    } else {
        !arm && !x86
    }
}

fn lib_file(a: &Artifact, name: &str, dir: &Path, classpath: bool, natives: bool) -> LibFile {
    let rel = a
        .path
        .clone()
        .or_else(|| maven_path(name))
        .unwrap_or_default();
    let path = under(dir, &rel);
    LibFile {
        download: (!a.url.is_empty()).then(|| Download {
            url: a.url.clone(),
            path: path.clone(),
            sha1: a.sha1.clone(),
            size: a.size,
        }),
        path,
        classpath,
        natives,
    }
}

#[derive(Debug, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Downloads the asset index and returns it with the object downloads it lists.
pub async fn assets(shared: &Path, index: &AssetIndexRef) -> Result<(AssetIndex, Vec<Download>)> {
    let assets = shared.join("assets");
    let file = assets.join("indexes").join(format!("{}.json", index.id));
    download::all(
        vec![Download {
            url: index.url.clone(),
            path: file.clone(),
            sha1: Some(index.sha1.clone()),
            size: index.size,
        }],
        &|_, _| {},
    )
    .await?;
    let parsed: AssetIndex = serde_json::from_slice(&std::fs::read(&file)?)
        .map_err(|e| Error::Io(format!("asset index: {e}")))?;
    let downloads = parsed
        .objects
        .values()
        .filter(|o| o.hash.len() > 2 && o.hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|o| {
            let sub = format!("{}/{}", &o.hash[..2], o.hash);
            Download {
                url: format!("{RESOURCES}{sub}"),
                path: assets.join("objects").join(&sub),
                sha1: Some(o.hash.clone()),
                size: Some(o.size),
            }
        })
        .collect();
    Ok((parsed, downloads))
}

/// Arguments after rule evaluation: (jvm, game). Very old versions only have a game string.
pub fn arguments(v: &VersionJson, features: Features) -> (Vec<String>, Vec<String>) {
    let collect = |args: &[Arg]| -> Vec<String> {
        args.iter()
            .flat_map(|a| match a {
                Arg::Plain(s) => vec![s.clone()],
                Arg::Ruled { rules, value } if allowed(rules, features) => match value {
                    OneOrMany::One(s) => vec![s.clone()],
                    OneOrMany::Many(v) => v.clone(),
                },
                Arg::Ruled { .. } => vec![],
            })
            .collect()
    };
    let (mut jvm, mut game) = match &v.arguments {
        Some(a) => (collect(&a.jvm), collect(&a.game)),
        None => (Vec::new(), Vec::new()),
    };
    if jvm.is_empty() {
        jvm = [
            "-Djava.library.path=${natives_directory}",
            "-cp",
            "${classpath}",
        ]
        .map(String::from)
        .to_vec();
    }
    if let Some(legacy) = &v.minecraft_arguments {
        game = legacy.split_whitespace().map(String::from).collect();
    }
    (jvm, game)
}

/// Replaces `${key}` placeholders.
pub fn substitute(arg: &str, values: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(arg.len());
    let mut rest = arg;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        match rest[start..].find('}') {
            Some(end) => {
                let key = &rest[start + 2..start + end];
                match values.get(key) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&rest[start..=start + end]),
                }
                rest = &rest[start + end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Compares release ids like "1.20.1" ≥ "1.13" (also year ids like "26.1"). Non-numeric → false.
pub fn at_least(version: &str, min: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u32>> { v.split('.').map(|p| p.parse().ok()).collect() };
    match (parse(version), parse(min)) {
        (Some(a), Some(b)) => a >= b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_paths_never_leave_the_libraries_folder() {
        let dir = Path::new("C:/libs");
        assert_eq!(under(dir, "org/../../x.jar"), dir.join("org").join("x.jar"));
        assert_eq!(
            under(dir, r"a/..\..\b/C:/c.jar"),
            dir.join("a").join("c.jar")
        );
    }

    fn json(s: &str) -> VersionJson {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn rules_follow_mojang_logic() {
        let windows_only: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","os":{"name":"windows"}}]"#).unwrap();
        let not_osx: Vec<Rule> = serde_json::from_str(
            r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#,
        )
        .unwrap();
        let linux_only: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","os":{"name":"linux"}}]"#).unwrap();
        let demo: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#)
                .unwrap();
        let f = Features::default();
        assert!(allowed(&windows_only, f) && allowed(&not_osx, f) && allowed(&[], f));
        assert!(!allowed(&linux_only, f) && !allowed(&demo, f));
    }

    #[test]
    fn maven_paths() {
        assert_eq!(
            maven_path("net.fabricmc:fabric-loader:0.16.9").unwrap(),
            "net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
        );
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
        );
        assert_eq!(
            maven_path("de.oceanlabs.mcp:mcp_config:1.20.1@zip").unwrap(),
            "de/oceanlabs/mcp/mcp_config/1.20.1/mcp_config-1.20.1.zip"
        );
    }

    #[test]
    fn loader_profile_merges_onto_vanilla() {
        let vanilla = json(
            r#"{"id":"1.21.4","mainClass":"net.minecraft.client.main.Main","type":"release",
            "arguments":{"game":["--username","${auth_player_name}",{"rules":[{"action":"allow","features":{"has_custom_resolution":true}}],"value":["--width","${resolution_width}"]}],"jvm":["-cp","${classpath}"]},
            "assetIndex":{"id":"19","sha1":"x","url":"u"},"javaVersion":{"component":"java-runtime-delta","majorVersion":21},
            "libraries":[{"name":"org.ow2.asm:asm:9.6","downloads":{"artifact":{"path":"org/ow2/asm/asm/9.6/asm-9.6.jar","url":"https://a/asm-9.6.jar","sha1":"1","size":1}}},
                         {"name":"org.lwjgl:lwjgl:3.3.3:natives-windows","downloads":{"artifact":{"path":"n.jar","url":"https://a/n.jar"}},"rules":[{"action":"allow","os":{"name":"windows"}}]},
                         {"name":"org.lwjgl:lwjgl:3.3.3:natives-windows-arm64","downloads":{"artifact":{"path":"arm.jar","url":"https://a/arm.jar"}}},
                         {"name":"ca.weblite:java-objc-bridge:1.1","downloads":{"artifact":{"path":"o.jar","url":"https://a/o.jar"}},"rules":[{"action":"allow","os":{"name":"osx"}}]}]}"#,
        );
        let fabric = json(
            r#"{"id":"fabric-loader-0.16.9-1.21.4","inheritsFrom":"1.21.4","mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments":{"game":[],"jvm":["-DFabricMcEmu= net.minecraft.client.main.Main "]},
            "libraries":[{"name":"org.ow2.asm:asm:9.7.1","url":"https://maven.fabricmc.net/","sha1":"abc"}]}"#,
        );
        let v = merge(fabric, vanilla);
        assert_eq!(
            v.main_class.as_deref(),
            Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
        );
        assert_eq!(v.java_component(), "java-runtime-delta");

        let libs = libraries(&v, Path::new("L"));
        let urls: Vec<&str> = libs
            .iter()
            .filter_map(|l| l.download.as_ref().map(|d| d.url.as_str()))
            .collect();
        // Fabric's newer asm wins, mac/arm libraries are dropped.
        assert_eq!(
            urls,
            [
                "https://maven.fabricmc.net/org/ow2/asm/asm/9.7.1/asm-9.7.1.jar",
                "https://a/n.jar"
            ]
        );

        let (jvm, game) = arguments(&v, Features::default());
        assert_eq!(
            jvm,
            [
                "-cp",
                "${classpath}",
                "-DFabricMcEmu= net.minecraft.client.main.Main "
            ]
        );
        assert_eq!(game, ["--username", "${auth_player_name}"]);
        let (_, game) = arguments(
            &v,
            Features {
                custom_resolution: true,
            },
        );
        assert_eq!(game.len(), 4);
    }

    #[test]
    fn legacy_versions_get_default_jvm_args_and_natives() {
        let v = json(
            r#"{"id":"1.8.9","minecraftArguments":"--username ${auth_player_name} --session ${auth_session}",
            "libraries":[{"name":"org.lwjgl.lwjgl:lwjgl-platform:2.9.4","natives":{"windows":"natives-windows-${arch}"},
              "downloads":{"classifiers":{"natives-windows-64":{"path":"p64.jar","url":"https://a/p64.jar"}}}}]}"#,
        );
        let (jvm, game) = arguments(&v, Features::default());
        assert_eq!(jvm[0], "-Djava.library.path=${natives_directory}");
        assert_eq!(game.len(), 4);
        let libs = libraries(&v, Path::new("L"));
        assert_eq!(libs.len(), 1);
        assert!(libs[0].natives && !libs[0].classpath);
    }

    #[test]
    fn library_paths_use_native_separators() {
        let p = under(
            Path::new("L"),
            "net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar",
        );
        assert_eq!(p.components().count(), 6);
        assert!(
            !p.to_string_lossy()
                .contains(if cfg!(windows) { '/' } else { '\\' })
        );
    }

    #[test]
    fn placeholders() {
        let values = HashMap::from([("a", "1".to_string()), ("b", "two".to_string())]);
        assert_eq!(substitute("x${a}y${b}${c}", &values), "x1ytwo${c}");
        assert_eq!(substitute("${a", &values), "${a");
    }

    #[test]
    fn version_comparison() {
        assert!(at_least("1.20.1", "1.13") && at_least("1.13", "1.13") && at_least("26.1", "1.13"));
        assert!(!at_least("1.12.2", "1.13") && !at_least("24w14a", "1.13"));
    }
}

#[cfg(test)]
mod live {
    /// `ASTRA_VERSION=fabric-loader-0.20.1-26.3 cargo test -p astra-core classpath_live -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "reads the real shared folder"]
    async fn classpath_live() {
        let shared = crate::Paths::from_env().unwrap().shared_dir();
        let v = super::resolve(&shared, &std::env::var("ASTRA_VERSION").unwrap())
            .await
            .unwrap();
        for l in super::libraries(&v, &shared.join("libraries")) {
            println!(
                "{} {}",
                if l.classpath { "cp " } else { "nat" },
                l.path.display()
            );
        }
    }
}
