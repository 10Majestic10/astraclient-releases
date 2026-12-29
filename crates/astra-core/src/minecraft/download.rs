//! Parallel, hash-checked downloads. Files that already exist with the right size are skipped,
//! so a prepared instance starts without network traffic.

use std::path::PathBuf;
use std::time::Duration;

use futures::StreamExt;

use super::{Error, Result};

const PARALLEL: usize = 8;
const ATTEMPTS: u32 = 3;
/// Large files (client jar, Java modules) need longer than the client's default timeout.
const TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl Download {
    fn present(&self) -> bool {
        std::fs::metadata(&self.path)
            .is_ok_and(|m| m.is_file() && self.size.is_none_or(|s| s == m.len()))
    }
}

/// Downloads everything missing; `progress(done, total)` counts files.
pub async fn all(items: Vec<Download>, progress: &(dyn Fn(u64, u64) + Send + Sync)) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    let pending: Vec<Download> = items
        .into_iter()
        .filter(|d| seen.insert(d.path.clone()) && !d.present())
        .collect();
    let total = pending.len() as u64;
    progress(0, total);
    let mut results = futures::stream::iter(pending)
        .map(|d| async move { fetch(&d).await })
        .buffer_unordered(PARALLEL);
    let mut done = 0;
    while let Some(result) = results.next().await {
        result?;
        done += 1;
        progress(done, total);
    }
    Ok(())
}

pub async fn fetch(d: &Download) -> Result<()> {
    let mut last = Error::Network("no attempt".into());
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(500 * u64::from(attempt))).await;
        }
        match fetch_once(d).await {
            Ok(()) => return Ok(()),
            // A wrong hash will not fix itself by retrying.
            Err(e @ Error::Integrity(_)) => return Err(e),
            Err(e) => last = e,
        }
    }
    Err(last)
}

async fn fetch_once(d: &Download) -> Result<()> {
    let bytes = crate::http::client()
        .get(&d.url)
        .timeout(TIMEOUT)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    if let Some(expected) = &d.sha1
        && super::sha1_hex(&bytes) != expected.to_lowercase()
    {
        return Err(Error::Integrity(format!(
            "{} does not match its SHA-1",
            d.path.display()
        )));
    }
    let path = d.path.clone();
    tokio::task::spawn_blocking(move || crate::fs::write_atomic(&path, &bytes))
        .await
        .map_err(|e| Error::Io(e.to_string()))??;
    Ok(())
}

/// Small JSON documents (metadata), with the client's normal timeout.
pub async fn text(url: &str) -> Result<String> {
    Ok(crate::http::client()
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?)
}

pub async fn json<T: serde::de::DeserializeOwned>(url: &str) -> Result<T> {
    Ok(crate::http::client()
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}
