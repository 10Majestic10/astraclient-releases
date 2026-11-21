//! Spike T03: Velopack updates gated by our own minisign-signed manifest.

mod manifest;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc::Sender};

use sha2::{Digest, Sha256};
use velopack::sources::{FileSource, UpdateSource};
use velopack::{Error, UpdateCheck, UpdateManager, UpdateOptions, VelopackApp, VelopackAsset, VelopackAssetFeed};

const PUBLIC_KEY: &str = include_str!("../keys/spike.pub");
const DEFAULT_FEED: &str = r"C:\Users\mika1\astraclient\spikes\velopack\feed";

fn main() {
    VelopackApp::build().on_restarted(|v| log(&format!("restarted after update into {v}"))).run();
    log(&format!("running version {}", env!("CARGO_PKG_VERSION")));
    if let Err(e) = check_and_update() {
        log(&format!("update failed: {e}"));
    }
}

fn check_and_update() -> Result<(), Error> {
    let feed = std::env::var("ASTRA_FEED").unwrap_or_else(|_| DEFAULT_FEED.into());
    let options = UpdateOptions { MaximumDeltasBeforeFallback: -1, ..Default::default() };
    let um = UpdateManager::new(SignedSource::new(feed.into()), Some(options), None)?;

    match um.check_for_updates()? {
        UpdateCheck::UpdateAvailable(info) => {
            log(&format!("update available: {}", info.TargetFullRelease.Version));
            um.download_updates(&info, None)?;
            log("download verified");
            if std::env::var("ASTRA_APPLY").is_ok() {
                log("applying and restarting");
                um.apply_updates_and_restart(&*info)?;
            }
        }
        UpdateCheck::NoUpdateAvailable => log("no update available"),
        UpdateCheck::RemoteIsEmpty => log("remote feed empty (nothing passed signature filter)"),
    }
    Ok(())
}

/// Wraps Velopack's source: feed entries must match the signed manifest, downloads are re-hashed.
struct SignedSource {
    dir: PathBuf,
    inner: FileSource,
    pubkey: minisign_verify::PublicKey,
    allowed: Mutex<Vec<manifest::Artifact>>,
}

impl SignedSource {
    fn new(dir: PathBuf) -> Self {
        Self {
            inner: FileSource::new(&dir),
            dir,
            pubkey: minisign_verify::PublicKey::decode(PUBLIC_KEY).expect("embedded public key is valid"),
            allowed: Mutex::new(Vec::new()),
        }
    }

    fn is_allowed(&self, asset: &VelopackAsset) -> bool {
        self.allowed.lock().unwrap().iter().any(|a| {
            a.file.eq_ignore_ascii_case(&asset.FileName) && a.sha256.eq_ignore_ascii_case(&asset.SHA256) && a.size == asset.Size
        })
    }
}

impl UpdateSource for SignedSource {
    fn get_release_feed(
        &self,
        channel: &str,
        app: &velopack::bundle::Manifest,
        staged_user_id: &str,
    ) -> Result<VelopackAssetFeed, Error> {
        let path = self.dir.join(format!("astra-manifest.{channel}.json"));
        let bytes = std::fs::read(&path)?;
        let sig = std::fs::read_to_string(path.with_extension("json.minisig"))?;
        let m = manifest::verify(&self.pubkey, &bytes, &sig, &app.version).map_err(Error::Other)?;
        log(&format!("signed manifest ok: {}", m.version));
        *self.allowed.lock().unwrap() = m.artifacts;

        let mut feed = self.inner.get_release_feed(channel, app, staged_user_id)?;
        feed.Assets.retain(|a| self.is_allowed(a));
        Ok(feed)
    }

    fn download_release_entry(
        &self,
        asset: &VelopackAsset,
        local_file: &Path,
        progress: Option<Sender<i16>>,
    ) -> Result<(), Error> {
        if !self.is_allowed(asset) {
            return Err(Error::Other(format!("{} is not in the signed manifest", asset.FileName)));
        }
        self.inner.download_release_entry(asset, local_file, progress)?;
        let actual = sha256_file(local_file)?;
        if !actual.eq_ignore_ascii_case(&asset.SHA256) {
            let _ = std::fs::remove_file(local_file);
            return Err(Error::ChecksumInvalid(local_file.into(), asset.SHA256.clone(), actual));
        }
        Ok(())
    }
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hex::encode(h.finalize()));
        }
        h.update(&buf[..n]);
    }
}

fn log(msg: &str) {
    println!("{msg}");
    let path = std::env::temp_dir().join("astra-spike-update.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{}] {msg}", env!("CARGO_PKG_VERSION"));
    }
}
