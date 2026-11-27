//! Java runtimes from Mojang's runtime manifest (the same ones the official launcher uses),
//! so players never have to install Java themselves.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::download::{self, Download};
use super::{Error, Result};

const ALL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const PLATFORM: &str = if cfg!(target_arch = "aarch64") {
    "windows-arm64"
} else {
    "windows-x64"
};
/// Written after a complete install; a half-installed runtime is completed on the next start.
const MARKER: &str = ".astra-complete";

pub fn executable(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("bin").join("java.exe")
}

/// The runtime `component` (e.g. "java-runtime-delta"), downloaded if needed. Returns java.exe.
pub async fn ensure(
    shared: &Path,
    component: &str,
    progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<PathBuf> {
    if component.is_empty()
        || !component
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(Error::NotFound(format!("Java runtime {component:?}")));
    }
    let dir = shared.join("runtimes").join(component);
    let java = executable(&dir);
    if dir.join(MARKER).exists() && java.exists() {
        return Ok(java);
    }
    let all: Value = download::json(ALL).await?;
    let manifest_url = all[PLATFORM][component][0]["manifest"]["url"]
        .as_str()
        .ok_or_else(|| Error::NotFound(format!("Java runtime {component} for {PLATFORM}")))?;
    let manifest: Value = download::json(manifest_url).await?;
    let files = manifest["files"]
        .as_object()
        .ok_or_else(|| Error::NotFound("Java runtime file list".into()))?;
    let mut downloads = Vec::new();
    for (path, file) in files {
        let target = super::safe_join(&dir, path)
            .ok_or_else(|| Error::Integrity(format!("unsafe runtime path {path}")))?;
        match file["type"].as_str() {
            Some("directory") => std::fs::create_dir_all(&target)?,
            Some("file") => {
                let raw = &file["downloads"]["raw"];
                if let Some(url) = raw["url"].as_str() {
                    downloads.push(Download {
                        url: url.to_owned(),
                        path: target,
                        sha1: raw["sha1"].as_str().map(str::to_owned),
                        size: raw["size"].as_u64(),
                    });
                }
            }
            _ => {}
        }
    }
    download::all(downloads, progress).await?;
    if !java.exists() {
        return Err(Error::NotFound(format!("java.exe missing in {component}")));
    }
    std::fs::write(dir.join(MARKER), b"")?;
    Ok(java)
}
