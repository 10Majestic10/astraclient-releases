//! Modrinth (api.modrinth.com/v2): search, compatible versions, required dependencies,
//! installation and recognising what is already installed (by file hash).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use crate::instance::content::Kind;
use crate::instance::{InstanceConfig, Loader};
use crate::minecraft::download::{self, Download};

const API: &str = "https://api.modrinth.com/v2";
const PAGE: usize = 20;
const SEARCH_CACHE: Duration = Duration::from_secs(5 * 60);
/// Shaders need Iris (Fabric, Quilt, NeoForge).
pub const IRIS: &str = "iris";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Relevance,
    Downloads,
    Updated,
    Newest,
}

impl Sort {
    pub const ALL: [Sort; 4] = [
        Sort::Relevance,
        Sort::Downloads,
        Sort::Updated,
        Sort::Newest,
    ];

    fn index(self) -> &'static str {
        match self {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Updated => "updated",
            Sort::Newest => "newest",
        }
    }
}

impl std::fmt::Display for Sort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Sort::Relevance => "Relevanz",
            Sort::Downloads => "Downloads",
            Sort::Updated => "Zuletzt aktualisiert",
            Sort::Newest => "Neueste",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub kind: Kind,
    pub text: String,
    /// Only content for this Minecraft version.
    pub minecraft: Option<String>,
    /// Only content for this loader (mods) / for Iris (shaders).
    pub loader: Option<Loader>,
    pub sort: Sort,
    pub offset: usize,
    /// Modrinth category (e.g. "optimization"); only for the global Mods page.
    pub category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub downloads: u64,
    pub icon_url: Option<String>,
    #[serde(default)]
    pub follows: u64,
    /// Minecraft versions with at least one file (Modrinth sorts them oldest first).
    #[serde(default)]
    pub versions: Vec<String>,
    /// Categories and loaders.
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub date_modified: String,
}

impl Hit {
    /// The mod loaders among the categories, in Modrinth's spelling.
    pub fn loaders(&self) -> Vec<&str> {
        self.categories
            .iter()
            .map(String::as_str)
            .filter(|c| MOD_LOADERS.contains(c))
            .collect()
    }

    /// Why this mod cannot go into the instance, if it cannot.
    pub fn incompatibility(&self, cfg: &InstanceConfig) -> Option<String> {
        if cfg.loader == Loader::Vanilla {
            return Some("Vanilla-Instanzen haben keinen Modloader.".into());
        }
        let fits = mod_loaders(cfg.loader);
        if !self.loaders().iter().any(|l| fits.contains(l)) {
            return Some(format!("Nicht für {} verfügbar.", cfg.loader.label()));
        }
        if !self.versions.contains(&cfg.minecraft) {
            return Some(format!("Nicht für Minecraft {} verfügbar.", cfg.minecraft));
        }
        None
    }
}

/// Loaders Astra can run mods for, in Modrinth's spelling.
const MOD_LOADERS: [&str; 4] = ["fabric", "quilt", "forge", "neoforge"];

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub hits: Vec<Hit>,
    pub total: usize,
}

/// Loader names Modrinth uses for this kind of content in this instance.
fn loaders(kind: Kind, loader: Option<Loader>) -> Vec<&'static str> {
    match kind {
        Kind::Mod => loader.and_then(Loader::modrinth).into_iter().collect(),
        Kind::Shader => match loader {
            Some(Loader::Vanilla) | None => vec![],
            Some(_) => vec![IRIS],
        },
        Kind::ResourcePack => vec!["minecraft"],
        Kind::Datapack => vec!["datapack"],
    }
}

/// Search facets: project type plus the instance's version and loader where they apply.
pub fn facets(q: &Query) -> String {
    let mut groups = vec![vec![format!("project_type:{}", q.kind.modrinth())]];
    if let Some(v) = &q.minecraft {
        groups.push(vec![format!("versions:{v}")]);
    }
    if matches!(q.kind, Kind::Mod | Kind::Shader) {
        let l = loaders(q.kind, q.loader);
        if !l.is_empty() {
            groups.push(l.iter().map(|l| format!("categories:{l}")).collect());
        }
    }
    if let Some(c) = &q.category {
        groups.push(vec![format!("categories:{c}")]);
    }
    serde_json::to_string(&groups).expect("strings serialize")
}

pub async fn search(q: &Query) -> Result<Page, String> {
    static CACHE: Mutex<Vec<(String, Instant, Page)>> = Mutex::new(Vec::new());
    let url = reqwest::Url::parse_with_params(
        &format!("{API}/search"),
        [
            ("query", q.text.trim()),
            ("facets", &facets(q)),
            ("index", q.sort.index()),
            ("offset", &q.offset.to_string()),
            ("limit", &PAGE.to_string()),
        ],
    )
    .map_err(|e| e.to_string())?
    .to_string();
    if let Some((_, _, page)) = CACHE.lock().ok().and_then(|c| {
        c.iter()
            .find(|(u, t, _)| *u == url && t.elapsed() < SEARCH_CACHE)
            .cloned()
    }) {
        return Ok(page);
    }
    #[derive(Deserialize)]
    struct Raw {
        hits: Vec<Hit>,
        total_hits: usize,
    }
    let raw: Raw = download::json(&url).await.map_err(|e| format!("{e:?}"))?;
    let page = Page {
        hits: raw.hits,
        total: raw.total_hits,
    };
    if let Ok(mut c) = CACHE.lock() {
        c.retain(|(_, t, _)| t.elapsed() < SEARCH_CACHE);
        c.truncate(50);
        c.push((url, Instant::now(), page.clone()));
    }
    Ok(page)
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    /// RFC 3339; compares correctly as text.
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

impl Version {
    fn primary_file(&self) -> Option<&VersionFile> {
        self.files.iter().find(|f| f.primary).or(self.files.first())
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub hashes: HashMap<String, String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Dependency {
    pub project_id: Option<String>,
    /// Set when exactly this version is required.
    pub version_id: Option<String>,
    pub dependency_type: String,
}

/// Loader names that count as compatible for mods of this instance (Quilt also runs Fabric mods).
pub fn mod_loaders(loader: Loader) -> Vec<&'static str> {
    match loader {
        Loader::Quilt => vec!["quilt", "fabric"],
        l => l.modrinth().into_iter().collect(),
    }
}

/// Mod categories Modrinth offers as filters (not loaders, not environments), sorted by name.
pub async fn categories() -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Tag {
        name: String,
        project_type: String,
        header: String,
    }
    let tags: Vec<Tag> = download::json(&format!("{API}/tag/category"))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let mut out: Vec<String> = tags
        .into_iter()
        .filter(|t| t.project_type == "mod" && t.header == "categories")
        .map(|t| t.name)
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// Release versions of Minecraft known to Modrinth, newest first.
pub async fn game_versions() -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Tag {
        version: String,
        version_type: String,
    }
    let tags: Vec<Tag> = download::json(&format!("{API}/tag/game_version"))
        .await
        .map_err(|e| format!("{e:?}"))?;
    Ok(tags
        .into_iter()
        .filter(|t| t.version_type == "release")
        .map(|t| t.version)
        .collect())
}

/// Newest compatible version, preferring releases over betas.
async fn best_version(
    project: &str,
    kind: Kind,
    cfg: &InstanceConfig,
) -> Result<Option<Version>, String> {
    let loaders = match kind {
        Kind::Mod => mod_loaders(cfg.loader),
        k => loaders(k, Some(cfg.loader)),
    };
    let mut params = vec![(
        "game_versions",
        serde_json::to_string(&[&cfg.minecraft]).expect("serializes"),
    )];
    if !loaders.is_empty() {
        params.push((
            "loaders",
            serde_json::to_string(&loaders).expect("serializes"),
        ));
    }
    let url = reqwest::Url::parse_with_params(&format!("{API}/project/{project}/version"), params)
        .map_err(|e| e.to_string())?;
    let versions: Vec<Version> = download::json(url.as_str())
        .await
        .map_err(|e| format!("{e:?}"))?;
    Ok(versions
        .iter()
        .find(|v| v.version_type == "release")
        .or(versions.first())
        .cloned())
}

async fn version(id: &str) -> Result<Version, String> {
    if !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(format!("unexpected version id {id}"));
    }
    download::json(&format!("{API}/version/{id}"))
        .await
        .map_err(|e| format!("{e:?}"))
}

/// A Modrinth version that is installed in the instance (recognised by its file hash).
#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub version: Version,
    pub path: PathBuf,
    pub sha1: String,
}

/// What the instance contains right now (these kinds), by Modrinth project id.
/// Read when it is needed, so a decision never rests on a stale list.
pub async fn installed(
    game_dir: &Path,
    kinds: &[Kind],
) -> Result<HashMap<String, Installed>, String> {
    let (dir, kinds) = (game_dir.to_owned(), kinds.to_vec());
    let hashes: HashMap<String, PathBuf> = tokio::task::spawn_blocking(move || {
        kinds.iter().flat_map(|k| local_hashes(&dir, *k)).collect()
    })
    .await
    .map_err(|e| e.to_string())?;
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let keys: Vec<&String> = hashes.keys().collect();
    let response: HashMap<String, Version> = post(
        "version_files",
        serde_json::json!({ "hashes": keys, "algorithm": "sha1" }),
    )
    .await?;
    Ok(response
        .into_iter()
        .filter_map(|(sha1, version)| {
            let path = hashes.get(&sha1)?.clone();
            Some((
                version.project_id.clone(),
                Installed {
                    version,
                    path,
                    sha1,
                },
            ))
        })
        .collect())
}

async fn post<T: serde::de::DeserializeOwned>(endpoint: &str, body: Value) -> Result<T, String> {
    crate::http::client()
        .post(format!("{API}/{endpoint}"))
        .json(&body)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.without_url().to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, PartialEq)]
enum DepStatus {
    Satisfied,
    Missing,
    /// Installed, but not the version this dependency needs.
    Mismatch(String),
}

fn dependency_status(
    dep: &Dependency,
    installed: Option<&Installed>,
    cfg: &InstanceConfig,
) -> DepStatus {
    let Some(i) = installed else {
        return DepStatus::Missing;
    };
    let v = &i.version;
    if let Some(required) = &dep.version_id
        && required != &v.id
    {
        return DepStatus::Mismatch(format!(
            "Installiert ist {}, benötigt wird eine bestimmte andere Version.",
            v.version_number
        ));
    }
    let loaders = mod_loaders(cfg.loader);
    let fits_mc = v.game_versions.contains(&cfg.minecraft);
    let fits_loader = loaders.is_empty() || v.loaders.iter().any(|l| loaders.contains(&l.as_str()));
    if fits_mc && fits_loader {
        DepStatus::Satisfied
    } else {
        DepStatus::Mismatch(format!(
            "Installiert ist {}, die nicht für Minecraft {} mit {} gedacht ist.",
            v.version_number,
            cfg.minecraft,
            cfg.loader.label()
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub project_id: String,
    pub version: String,
    pub file: VersionFile,
    /// Required by another planned file (shown as "wird mitinstalliert").
    pub dependency: bool,
    pub kind: Kind,
}

/// An installed dependency that does not fit and could be replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub installed: Installed,
    pub replacement: Planned,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// New files.
    pub files: Vec<Planned>,
    /// Required dependencies with no compatible version.
    pub missing: Vec<String>,
    /// Required dependencies that are already installed and fit (file names).
    pub satisfied: Vec<String>,
    pub conflicts: Vec<Conflict>,
}

impl Plan {
    /// Only the selected file, nothing to decide: install without asking.
    pub fn is_simple(&self) -> bool {
        self.files.len() <= 1 && self.missing.is_empty() && self.conflicts.is_empty()
    }
}

fn planned(v: &Version, dependency: bool, kind: Kind) -> Option<Planned> {
    Some(Planned {
        project_id: v.project_id.clone(),
        version: v.version_number.clone(),
        file: v.primary_file()?.clone(),
        dependency,
        kind,
    })
}

/// The version that should replace an unfitting installed dependency.
async fn replacement(
    project: &str,
    dep: &Dependency,
    cfg: &InstanceConfig,
) -> Result<Option<Version>, String> {
    match &dep.version_id {
        Some(id) => version(id).await.map(Some),
        None => best_version(project, Kind::Mod, cfg).await,
    }
}

/// What installing `project` means for this instance: the newest compatible file plus its
/// required dependencies (recursively). Dependencies already installed in a fitting version are
/// not installed again; installed ones that do not fit become conflicts to decide on.
/// `Err` = nothing compatible.
pub async fn plan(
    project: &str,
    kind: Kind,
    cfg: &InstanceConfig,
    installed: &HashMap<String, Installed>,
) -> Result<Plan, String> {
    let mut plan = Plan::default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: Vec<(String, Option<String>, Kind, bool)> =
        vec![(project.to_owned(), None, kind, false)];
    while let Some((project, version_id, kind, dependency)) = queue.pop() {
        if plan.files.len() > 40 || !seen.insert(project.clone()) {
            continue;
        }
        let found = match &version_id {
            Some(id) => Some(version(id).await?),
            None => best_version(&project, kind, cfg).await?,
        };
        let Some(version) = found else {
            if dependency {
                plan.missing.push(project);
                continue;
            }
            return Err(format!(
                "Keine Version für Minecraft {}{} verfügbar.",
                cfg.minecraft,
                if kind == Kind::Mod && cfg.loader != Loader::Vanilla {
                    format!(" mit {}", cfg.loader.label())
                } else {
                    String::new()
                }
            ));
        };
        seen.insert(version.project_id.clone());
        for dep in version
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "required")
        {
            let Some(p) = &dep.project_id else {
                continue;
            };
            if seen.contains(p) {
                continue;
            }
            match (
                dependency_status(dep, installed.get(p), cfg),
                installed.get(p),
            ) {
                (DepStatus::Satisfied, Some(i)) => {
                    seen.insert(p.clone());
                    plan.satisfied.push(file_name(&i.path));
                }
                (DepStatus::Mismatch(reason), Some(i)) => {
                    seen.insert(p.clone());
                    // shortcut: a replacement's own new dependencies are not resolved (rare); resolve recursively if reports come in.
                    match replacement(p, dep, cfg)
                        .await?
                        .and_then(|r| planned(&r, true, Kind::Mod))
                    {
                        Some(r) => plan.conflicts.push(Conflict {
                            installed: i.clone(),
                            replacement: r,
                            reason,
                        }),
                        None => plan.missing.push(p.clone()),
                    }
                }
                // Dependencies of shaders/packs are mods (e.g. Iris).
                _ => queue.push((p.clone(), dep.version_id.clone(), Kind::Mod, true)),
            }
        }
        if let Some(p) = planned(&version, dependency, kind) {
            plan.files.push(p);
        }
    }
    Ok(plan)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn checked_download(p: &Planned, path: PathBuf) -> Result<Download, String> {
    let name = &p.file.filename;
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(format!("Ungültiger Dateiname: {name}"));
    }
    let host_ok = reqwest::Url::parse(&p.file.url)
        .is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("cdn.modrinth.com"));
    if !host_ok {
        return Err(format!("Unerwartete Download-Quelle für {name}"));
    }
    let sha1 = p
        .file
        .hashes
        .get("sha1")
        .cloned()
        .ok_or_else(|| format!("{name} hat keine Prüfsumme."))?;
    Ok(Download {
        url: p.file.url.clone(),
        path,
        sha1: Some(sha1),
        size: p.file.size,
    })
}

/// Downloads the planned files into the instance (hash-checked). With `replace`, conflicting
/// installed files are swapped for their replacement; otherwise they are left alone.
pub async fn install(
    plan: &Plan,
    game_dir: &Path,
    world: Option<&str>,
    replace: bool,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<(), String> {
    let mut downloads = Vec::new();
    for p in &plan.files {
        downloads.push(checked_download(
            p,
            p.kind.dir(game_dir, world).join(&p.file.filename),
        )?);
    }
    download::all(downloads, progress)
        .await
        .map_err(|e| format!("Download fehlgeschlagen ({e:?})."))?;
    if replace {
        for c in &plan.conflicts {
            swap(&c.installed.path, &c.replacement).await?;
        }
    }
    Ok(())
}

/// Replaces an installed file by a new version. The new file is downloaded and checked next to
/// the old one first, so a failed download never leaves the instance without the mod.
async fn swap(old: &Path, new: &Planned) -> Result<(), String> {
    let dir = old.parent().ok_or("Ungültiger Pfad.")?.to_owned();
    // A disabled mod stays disabled.
    let disabled = old.to_string_lossy().ends_with(".disabled");
    let target = dir.join(if disabled {
        format!("{}.disabled", new.file.filename)
    } else {
        new.file.filename.clone()
    });
    let staging = dir.join(format!("{}.astra-new", new.file.filename));
    download::fetch(&checked_download(new, staging.clone())?)
        .await
        .map_err(|e| format!("Download fehlgeschlagen ({e:?})."))?;
    let check = staging.clone();
    let valid =
        tokio::task::spawn_blocking(move || crate::instance::content::is_mod_archive(&check))
            .await
            .unwrap_or(false);
    if new.kind == Kind::Mod && !valid {
        let _ = std::fs::remove_file(&staging);
        return Err(format!(
            "{} ist keine gültige Mod-Datei.",
            new.file.filename
        ));
    }
    std::fs::rename(&staging, &target).map_err(|e| e.to_string())?;
    if old != target {
        std::fs::remove_file(old)
            .map_err(|e| format!("Die alte Version konnte nicht entfernt werden ({e})."))?;
    }
    Ok(())
}

/// A newer compatible version of an installed mod.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub installed: Installed,
    pub latest: Version,
}

/// Mods with a newer version for exactly this Minecraft version and loader.
pub async fn updates(game_dir: &Path, cfg: &InstanceConfig) -> Result<Vec<Update>, String> {
    if cfg.loader == Loader::Vanilla {
        return Ok(Vec::new());
    }
    let installed = installed(game_dir, &[Kind::Mod]).await?;
    if installed.is_empty() {
        return Ok(Vec::new());
    }
    let by_hash: HashMap<&str, &Installed> =
        installed.values().map(|i| (i.sha1.as_str(), i)).collect();
    let latest: HashMap<String, Version> = post(
        "version_files/update",
        serde_json::json!({
            "hashes": by_hash.keys().collect::<Vec<_>>(),
            "algorithm": "sha1",
            "loaders": mod_loaders(cfg.loader),
            "game_versions": [cfg.minecraft],
        }),
    )
    .await?;
    let mut out: Vec<Update> = latest
        .into_iter()
        .filter_map(|(hash, latest)| {
            let i = *by_hash.get(hash.as_str())?;
            is_newer(&i.version, &latest).then(|| Update {
                installed: i.clone(),
                latest,
            })
        })
        .collect();
    out.sort_by(|a, b| a.installed.path.cmp(&b.installed.path));
    Ok(out)
}

/// Another, later published version: an "update" is never a downgrade.
fn is_newer(installed: &Version, latest: &Version) -> bool {
    latest.id != installed.id && latest.date_published > installed.date_published
}

/// Installs the update: missing or unfitting required dependencies first, then the new file
/// replaces the old one (validated before the old one is removed).
pub async fn apply_update(
    update: &Update,
    game_dir: &Path,
    cfg: &InstanceConfig,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<(), String> {
    let installed = installed(game_dir, &[Kind::Mod]).await?;
    let mut plan = Plan::default();
    for dep in update
        .latest
        .dependencies
        .iter()
        .filter(|d| d.dependency_type == "required")
    {
        let Some(p) = &dep.project_id else {
            continue;
        };
        match (
            dependency_status(dep, installed.get(p), cfg),
            installed.get(p),
        ) {
            (DepStatus::Satisfied, _) => {}
            (DepStatus::Mismatch(reason), Some(i)) => {
                let r = replacement(p, dep, cfg)
                    .await?
                    .and_then(|r| planned(&r, true, Kind::Mod))
                    .ok_or("Eine benötigte Abhängigkeit gibt es nicht für diese Version.")?;
                plan.conflicts.push(Conflict {
                    installed: i.clone(),
                    replacement: r,
                    reason,
                });
            }
            _ => {
                let sub = Box::pin(self::plan(p, Kind::Mod, cfg, &installed)).await?;
                plan.files.extend(sub.files);
                plan.conflicts.extend(sub.conflicts);
            }
        }
    }
    plan.conflicts.push(Conflict {
        installed: update.installed.clone(),
        replacement: planned(&update.latest, false, Kind::Mod)
            .ok_or("Das Update enthält keine Datei.")?,
        reason: String::new(),
    });
    install(&plan, game_dir, None, true, progress).await
}

/// SHA-1 of every installed file of this kind (for recognising Modrinth projects).
/// Hashes are remembered per file (path, size, modification time): opening a dialog or an
/// instance again does not re-read hundreds of megabytes of jars.
pub fn local_hashes(game_dir: &Path, kind: Kind) -> HashMap<String, PathBuf> {
    type Stamp = (u64, Option<std::time::SystemTime>);
    // shortcut: grows with every file ever hashed in this run (a few thousand entries at most); add eviction if instances get huge.
    static MEMO: Mutex<Option<HashMap<PathBuf, (Stamp, String)>>> = Mutex::new(None);
    crate::instance::content::paths(game_dir, kind)
        .into_iter()
        .filter_map(|path| {
            let meta = std::fs::metadata(&path).ok().filter(|m| m.is_file())?;
            let stamp = (meta.len(), meta.modified().ok());
            let known = MEMO.lock().ok().and_then(|m| {
                m.as_ref()?
                    .get(&path)
                    .filter(|(s, _)| *s == stamp)
                    .map(|(_, h)| h.clone())
            });
            let sha1 = match known {
                Some(h) => h,
                None => {
                    let h = crate::minecraft::sha1_hex(&std::fs::read(&path).ok()?);
                    if let Ok(mut m) = MEMO.lock() {
                        m.get_or_insert_default()
                            .insert(path.clone(), (stamp, h.clone()));
                    }
                    h
                }
            };
            Some((sha1, path))
        })
        .collect()
}

/// Project icon, cached on disk by URL hash. Only Modrinth's CDN, max 1 MB.
pub async fn icon(url: &str, cache_dir: &Path) -> Option<Vec<u8>> {
    let ok = reqwest::Url::parse(url)
        .is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("cdn.modrinth.com"));
    if !ok {
        return None;
    }
    let file = cache_dir
        .join("modrinth-icons")
        .join(crate::minecraft::sha1_hex(url.as_bytes()));
    if let Ok(bytes) = std::fs::read(&file) {
        return Some(bytes);
    }
    let bytes = crate::http::client()
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .await
        .ok()?;
    if bytes.len() > 1024 * 1024 {
        return None;
    }
    let _ = crate::fs::write_atomic(&file, &bytes);
    Some(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_hashes_follow_file_changes() {
        let game = crate::tests::temp_dir("hash_memo");
        let mods = game.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let jar = mods.join("a.jar");
        std::fs::write(&jar, b"first").unwrap();
        std::fs::write(mods.join("notes.txt"), b"x").unwrap();
        let first = local_hashes(&game, Kind::Mod);
        assert_eq!(first.len(), 1, "only jars count");
        assert_eq!(
            local_hashes(&game, Kind::Mod),
            first,
            "same file, same hash"
        );
        // Replaced by another version (different size): hashed again.
        std::fs::write(&jar, b"second version").unwrap();
        let second = local_hashes(&game, Kind::Mod);
        assert_ne!(second.keys().next(), first.keys().next());
        assert_eq!(
            second.keys().next().unwrap(),
            &crate::minecraft::sha1_hex(b"second version")
        );
    }

    fn query(kind: Kind, loader: Option<Loader>) -> Query {
        Query {
            kind,
            text: String::new(),
            minecraft: Some("1.21.4".into()),
            loader,
            sort: Sort::Relevance,
            offset: 0,
            category: None,
        }
    }

    #[test]
    fn facets_follow_the_instance() {
        assert_eq!(
            facets(&query(Kind::Mod, Some(Loader::Fabric))),
            r#"[["project_type:mod"],["versions:1.21.4"],["categories:fabric"]]"#
        );
        assert_eq!(
            facets(&query(Kind::Shader, Some(Loader::NeoForge))),
            r#"[["project_type:shader"],["versions:1.21.4"],["categories:iris"]]"#
        );
        assert_eq!(
            facets(&query(Kind::ResourcePack, Some(Loader::Fabric))),
            r#"[["project_type:resourcepack"],["versions:1.21.4"]]"#
        );
        let mut free = query(Kind::Mod, None);
        free.minecraft = None;
        assert_eq!(facets(&free), r#"[["project_type:mod"]]"#);
    }

    #[test]
    fn version_answers_parse() {
        let v: Vec<Version> = serde_json::from_str(
            r#"[{"id":"v1","project_id":"P","version_number":"1.0","version_type":"release","date_published":"2026-01-01T00:00:00Z","game_versions":["1.21.11"],"loaders":["fabric"],
            "files":[{"url":"https://cdn.modrinth.com/a.jar","filename":"a.jar","primary":true,"hashes":{"sha1":"x"},"size":3}],
            "dependencies":[{"project_id":"FAPI","version_id":null,"dependency_type":"required"}]}]"#,
        )
        .unwrap();
        assert_eq!(v[0].dependencies[0].project_id.as_deref(), Some("FAPI"));
    }

    #[tokio::test]
    async fn install_rejects_foreign_hosts_and_paths() {
        let dir = crate::tests::temp_dir("modrinth_install");
        let file = |url: &str, name: &str| Planned {
            project_id: "P".into(),
            version: "1".into(),
            file: VersionFile {
                url: url.into(),
                filename: name.into(),
                primary: true,
                hashes: HashMap::new(),
                size: None,
            },
            dependency: false,
            kind: Kind::Mod,
        };
        let evil_host = Plan {
            files: vec![file("https://evil.example/a.jar", "a.jar")],
            ..Plan::default()
        };
        assert!(
            install(&evil_host, &dir, None, false, &|_, _| {})
                .await
                .is_err()
        );
        let evil_name = Plan {
            files: vec![file("https://cdn.modrinth.com/a.jar", "../a.jar")],
            ..Plan::default()
        };
        assert!(
            install(&evil_name, &dir, None, false, &|_, _| {})
                .await
                .is_err()
        );
        let no_hash = Plan {
            files: vec![file("https://cdn.modrinth.com/a.jar", "a.jar")],
            ..Plan::default()
        };
        assert!(
            install(&no_hash, &dir, None, false, &|_, _| {})
                .await
                .unwrap_err()
                .contains("Prüfsumme")
        );
    }

    fn installed_version(id: &str, mc: &str, loader: &str, date: &str) -> Installed {
        Installed {
            version: Version {
                id: id.into(),
                project_id: "FAPI".into(),
                name: String::new(),
                version_number: format!("v-{id}"),
                version_type: "release".into(),
                date_published: date.into(),
                game_versions: vec![mc.into()],
                loaders: vec![loader.into()],
                files: vec![],
                dependencies: vec![],
            },
            path: PathBuf::from("mods/fabric-api.jar"),
            sha1: "x".into(),
        }
    }

    #[test]
    fn installed_dependencies_are_checked_against_the_instance() {
        let cfg = InstanceConfig {
            minecraft: "1.21.11".into(),
            loader: Loader::Fabric,
            ..Default::default()
        };
        let any = Dependency {
            project_id: Some("FAPI".into()),
            version_id: None,
            dependency_type: "required".into(),
        };
        let fits = installed_version("a", "1.21.11", "fabric", "2026-01-01T00:00:00Z");
        assert_eq!(dependency_status(&any, None, &cfg), DepStatus::Missing);
        assert_eq!(
            dependency_status(&any, Some(&fits), &cfg),
            DepStatus::Satisfied
        );
        let old_mc = installed_version("a", "1.20.1", "fabric", "2026-01-01T00:00:00Z");
        assert!(matches!(
            dependency_status(&any, Some(&old_mc), &cfg),
            DepStatus::Mismatch(_)
        ));
        let forge = installed_version("a", "1.21.11", "forge", "2026-01-01T00:00:00Z");
        assert!(matches!(
            dependency_status(&any, Some(&forge), &cfg),
            DepStatus::Mismatch(_)
        ));
        let exact = Dependency {
            version_id: Some("b".into()),
            ..any.clone()
        };
        assert!(matches!(
            dependency_status(&exact, Some(&fits), &cfg),
            DepStatus::Mismatch(_)
        ));
        // Quilt runs Fabric mods.
        let quilt = InstanceConfig {
            loader: Loader::Quilt,
            ..cfg
        };
        assert_eq!(
            dependency_status(&any, Some(&fits), &quilt),
            DepStatus::Satisfied
        );
    }

    #[test]
    fn updates_never_downgrade() {
        let old = installed_version("a", "1.21.11", "fabric", "2026-01-01T00:00:00Z").version;
        let new = installed_version("b", "1.21.11", "fabric", "2026-03-01T00:00:00Z").version;
        assert!(is_newer(&old, &new));
        assert!(!is_newer(&new, &old));
        assert!(!is_newer(&old, &old));
    }
}

#[cfg(test)]
mod live {
    /// Read-only check against Modrinth with a real instance:
    /// `ASTRA_GAME_DIR=… ASTRA_MC=1.21.11 cargo test -p astra-core modrinth_live -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs network and a real instance"]
    async fn modrinth_live() {
        let dir = std::path::PathBuf::from(std::env::var("ASTRA_GAME_DIR").unwrap());
        let cfg = crate::instance::InstanceConfig {
            minecraft: std::env::var("ASTRA_MC").unwrap(),
            loader: crate::instance::Loader::Fabric,
            ..Default::default()
        };
        let installed = super::installed(&dir, &[super::Kind::Mod]).await.unwrap();
        println!("recognised {} mods", installed.len());
        for u in super::updates(&dir, &cfg).await.unwrap() {
            println!(
                "update: {} {} -> {}",
                u.installed.path.display(),
                u.installed.version.version_number,
                u.latest.version_number
            );
        }
        // Sodium needs nothing; Iris needs Sodium: planned against what is installed.
        let project = std::env::var("ASTRA_PROJECT").unwrap_or_else(|_| "iris".into());
        let plan = super::plan(&project, super::Kind::Mod, &cfg, &installed)
            .await
            .unwrap();
        println!(
            "iris plan: files {:?}, satisfied {:?}, conflicts {}",
            plan.files
                .iter()
                .map(|f| &f.file.filename)
                .collect::<Vec<_>>(),
            plan.satisfied,
            plan.conflicts.len()
        );
    }

    /// Phase 10: cost of reading a big modpack (copies of real jars from ASTRA_BENCH_JARS, x4).
    /// `ASTRA_BENCH_JARS=… cargo test --release -p astra-core bench_big_modpack -- --ignored --nocapture`
    #[test]
    #[ignore = "benchmark, needs real jars"]
    fn bench_big_modpack() {
        let src = std::path::PathBuf::from(std::env::var("ASTRA_BENCH_JARS").unwrap());
        let game = crate::tests::temp_dir("bench_modpack");
        let mods = game.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let mut bytes = 0;
        for copy in 0..4 {
            for e in std::fs::read_dir(&src).unwrap().flatten() {
                let to = mods.join(format!("{copy}-{}", e.file_name().to_string_lossy()));
                bytes += std::fs::copy(e.path(), to).unwrap();
            }
        }
        let n = std::fs::read_dir(&mods).unwrap().count();
        let t = std::time::Instant::now();
        let items = crate::instance::content::scan(&game, super::Kind::Mod);
        let scan = t.elapsed();
        let t = std::time::Instant::now();
        let h1 = super::local_hashes(&game, super::Kind::Mod);
        let first = t.elapsed();
        let t = std::time::Instant::now();
        let _ = super::local_hashes(&game, super::Kind::Mod);
        let second = t.elapsed();
        println!(
            "{n} jars, {} MB: scan {scan:?} ({} items), hashes {first:?}, again {second:?} ({} hashes)",
            bytes / 1_000_000,
            items.len(),
            h1.len()
        );
    }
}
