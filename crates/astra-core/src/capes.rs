//! Astra custom capes: the catalog (GitHub Pages, like the news), the player's cape (Astra
//! cape service on Cloudflare) and choosing a cape, signed with the player's Mojang certificate.
//! No secret is involved on the client: the service trusts Mojang's signature, not the client.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::auth::{self, AuthError, Session};

/// Catalog and textures (GitHub Pages of astraclient-releases, folder `capes/`).
pub const CATALOG_BASE: &str = "https://10majestic10.github.io/astraclient-releases/capes";
/// The Astra cape service (Cloudflare Worker). Also the source Cape Provider reads.
pub const API: &str = "https://astra-capes.astra-capes-worker.workers.dev";

/// Capes are small; HD capes go up to 2048×1024 but stay far below this.
const MAX_BYTES: usize = 1024 * 1024;
const MAX_EDGE: u32 = 2048;
const TIMEOUT: Duration = Duration::from_secs(15);

/// A decoded cape texture (Minecraft layout: 64×32 or a multiple of it).
#[derive(Clone, PartialEq)]
pub struct Texture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl std::fmt::Debug for Texture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Texture {{ {}×{} }}", self.width, self.height)
    }
}

/// Validates and decodes a cape PNG: width a multiple of 64 (up to 2048), height half of it.
/// Some capes use 22×17 legacy images; those are padded into a 64×32 canvas.
pub fn decode(bytes: &[u8]) -> Result<Texture, String> {
    let (rgba, w, h) = decode_rgba(bytes, MAX_EDGE)?;
    if w.is_multiple_of(64) && h * 2 == w {
        return Ok(Texture {
            rgba,
            width: w,
            height: h,
        });
    }
    if w <= 64 && h <= 32 {
        // Legacy small cape: place it top-left on the standard canvas.
        let mut out = vec![0u8; 64 * 32 * 4];
        for y in 0..h as usize {
            let row = &rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
            out[y * 64 * 4..y * 64 * 4 + row.len()].copy_from_slice(row);
        }
        return Ok(Texture {
            rgba: out,
            width: 64,
            height: 32,
        });
    }
    Err(format!("unexpected cape size {w}×{h}"))
}

/// Splits an animated cape (Cape Provider's "sprite" format: frames in the cape layout, stacked
/// top to bottom) into its frames. Frame width a multiple of 64 up to 512, 2 to 64 frames.
pub fn decode_frames(bytes: &[u8], frames: u32) -> Result<Vec<Texture>, String> {
    let (rgba, w, h) = decode_rgba(bytes, MAX_EDGE * 4)?;
    let fh = w / 2;
    if !w.is_multiple_of(64) || w > 512 || !(2..=64).contains(&frames) || h != fh * frames {
        return Err(format!(
            "unexpected animated cape {w}×{h} with {frames} frames"
        ));
    }
    let len = (w * fh * 4) as usize;
    Ok(rgba
        .chunks_exact(len)
        .map(|f| Texture {
            rgba: f.to_vec(),
            width: w,
            height: fh,
        })
        .collect())
}

fn decode_rgba(bytes: &[u8], max_height: u32) -> Result<(Vec<u8>, u32, u32), String> {
    if bytes.len() > MAX_BYTES {
        return Err("cape file too large".into());
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("not a PNG: {e}"))?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w > MAX_EDGE || h > max_height {
        return Err(format!("cape too large ({w}×{h})"));
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("broken PNG: {e}"))?;
    let px = &buf[..frame.buffer_size()];
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => px
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("palette not expanded".into()),
    };
    Ok((rgba, w, h))
}

/// One cape of the catalog (`capes/catalog.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cape {
    /// Lowercase letters, digits and `-`; also the texture file name.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// "Astra", "Event", "Saison", "Community" …
    #[serde(default)]
    pub category: String,
    /// Texture path relative to the catalog base, e.g. `textures/astra.png`.
    pub texture: String,
    /// `everyone`, or `restricted` (only the listed players may wear it).
    #[serde(default = "everyone")]
    pub access: String,
    /// Dashless UUIDs allowed to wear a restricted cape.
    #[serde(default)]
    pub owners: Vec<String>,
    #[serde(default)]
    pub author: String,
    /// Publication date, `YYYY-MM-DD` (sorts as text).
    #[serde(default)]
    pub added: String,
    /// Animated capes: the frames as a sprite strip. `None`: a static cape.
    #[serde(default)]
    pub animation: Option<Animation>,
}

/// The frames of an animated cape (catalog `animation`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Animation {
    /// `textures/<id>.anim.png`: frames in the cape layout, stacked top to bottom.
    pub texture: String,
    pub frames: u32,
    /// How long each frame shows (Cape Provider's sprite format: 100 ms).
    #[serde(default = "frame_ms")]
    pub frame_ms: u32,
}

fn frame_ms() -> u32 {
    100
}

fn everyone() -> String {
    "everyone".into()
}

impl Cape {
    pub fn allowed(&self, uuid: &str) -> bool {
        self.access == "everyone" || self.owners.iter().any(|o| o.eq_ignore_ascii_case(uuid))
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Catalog {
    version: u32,
    capes: Vec<Cape>,
}

/// Only well-formed entries of a version-1 catalog.
pub(crate) fn parse_catalog(bytes: &[u8]) -> Option<Vec<Cape>> {
    let c: Catalog = serde_json::from_slice(bytes).ok()?;
    (c.version == 1).then(|| {
        c.capes
            .into_iter()
            .filter(|c| safe_id(&c.id) && texture_path_ok(&c.texture))
            .map(|mut c| {
                // A broken animation leaves a normal static cape.
                c.animation = c.animation.filter(|a| {
                    texture_path_ok(&a.texture)
                        && (2..=64).contains(&a.frames)
                        && (40..=1000).contains(&a.frame_ms)
                });
                c
            })
            .collect()
    })
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn http() -> &'static reqwest::Client {
    crate::http::client()
}

/// The catalog, from the network (cached for offline use). Only well-formed entries survive.
pub async fn catalog(cache_dir: &Path) -> Result<Vec<Cape>, String> {
    let file = cache_dir.join("capes").join("catalog.json");
    let fetched = async {
        let r = http()
            .get(format!("{CATALOG_BASE}/catalog.json"))
            .timeout(TIMEOUT)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.without_url().to_string())?;
        r.bytes().await.map_err(|e| e.to_string())
    }
    .await;
    match fetched {
        Ok(bytes) => {
            let capes = parse_catalog(&bytes).ok_or("Der Cape-Katalog ist ungültig.")?;
            let _ = crate::fs::write_atomic(&file, &bytes);
            Ok(capes)
        }
        Err(e) => std::fs::read(&file)
            .ok()
            .and_then(|b| parse_catalog(&b))
            .ok_or(e),
    }
}

/// `textures/<id>.png` or `textures/<id>.anim.png`.
fn texture_path_ok(p: &str) -> bool {
    p.strip_prefix("textures/")
        .and_then(|n| n.strip_suffix(".png"))
        .map(|n| n.strip_suffix(".anim").unwrap_or(n))
        .is_some_and(safe_id)
}

/// A cape texture from the catalog, cached on disk by cape id and texture path.
pub async fn texture(cape: &Cape, cache_dir: &Path) -> Result<Texture, String> {
    cached(&cape.texture, cache_dir, decode).await
}

/// The frames of an animated cape (`None` for a static one), cached like the textures.
pub async fn frames(cape: &Cape, cache_dir: &Path) -> Result<Option<Vec<Texture>>, String> {
    let Some(a) = &cape.animation else {
        return Ok(None);
    };
    cached(&a.texture, cache_dir, |b| decode_frames(b, a.frames))
        .await
        .map(Some)
}

/// A catalog file, from the disk cache if it decodes, otherwise downloaded (and cached).
async fn cached<T>(
    path: &str,
    cache_dir: &Path,
    decode: impl Fn(&[u8]) -> Result<T, String>,
) -> Result<T, String> {
    if !texture_path_ok(path) {
        return Err("invalid texture path".into());
    }
    let file = cache_dir
        .join("capes")
        .join(path.trim_start_matches("textures/"));
    if let Ok(bytes) = std::fs::read(&file)
        && let Ok(t) = decode(&bytes)
    {
        return Ok(t);
    }
    let bytes = http()
        .get(format!("{CATALOG_BASE}/{path}"))
        .timeout(TIMEOUT)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.without_url().to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    let t = decode(&bytes)?;
    let _ = crate::fs::write_atomic(&file, &bytes);
    Ok(t)
}

/// The cape the player wears right now (`None`: no Astra cape).
pub async fn current(uuid: &str) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Player {
        cape: Option<String>,
    }
    let r = http()
        .get(format!("{API}/v1/players/{uuid}"))
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let p: Player = r
        .error_for_status()
        .map_err(|e| e.without_url().to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(p.cape.filter(|c| safe_id(c)))
}

/// Why choosing a cape failed, in words for the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum SelectError {
    Auth(AuthError),
    /// The service refused (no permission, too many changes, unknown cape …).
    Refused(String),
    Network(String),
}

/// What the player signs. Must match `message()` in the cape service.
pub fn request_message(uuid: &str, cape: Option<&str>, ts: i64) -> String {
    format!(
        "astra-cape:v1:{}:{}:{ts}",
        uuid.to_lowercase(),
        cape.unwrap_or("none")
    )
}

/// Wears `cape` (`None`: take it off). The request is signed with the player's Mojang
/// certificate; the service checks Mojang's signature and ours, so no token or secret is sent.
pub async fn select(session: &Session, cape: Option<&str>) -> Result<(), SelectError> {
    if cape.is_some_and(|c| !safe_id(c)) {
        return Err(SelectError::Refused("Unbekanntes Cape.".into()));
    }
    let cert = auth::player_certificate(&session.minecraft_token)
        .await
        .map_err(SelectError::Auth)?;
    let uuid = session.profile.id.to_lowercase();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let signature = cert
        .sign(request_message(&uuid, cape, ts).as_bytes())
        .map_err(SelectError::Auth)?;
    let r = http()
        .post(format!("{API}/v1/select"))
        .timeout(TIMEOUT)
        .json(&serde_json::json!({
            "uuid": uuid,
            "cape": cape,
            "ts": ts,
            "publicKey": cert.public_key,
            "expiresAt": cert.expires_at,
            "keySignature": cert.key_signature,
            "signature": signature,
        }))
        .send()
        .await
        .map_err(|e| SelectError::Network(e.without_url().to_string()))?;
    if r.status().is_success() {
        return Ok(());
    }
    #[derive(Deserialize, Default)]
    struct Problem {
        #[serde(default)]
        error: String,
    }
    let status = r.status();
    let p: Problem = r.json().await.unwrap_or_default();
    Err(SelectError::Refused(match status.as_u16() {
        403 => "Dieses Cape ist für dein Konto nicht freigeschaltet.".into(),
        429 => "Du hast dein Cape gerade erst gewechselt. Versuche es gleich noch einmal.".into(),
        _ if !p.error.is_empty() => p.error,
        s => format!("Der Cape-Dienst antwortete mit Fehler {s}."),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer
            .write_image_data(&vec![255; (w * h * 4) as usize])
            .unwrap();
        drop(writer);
        out
    }

    #[test]
    fn accepts_standard_and_hd_capes_pads_legacy_and_rejects_others() {
        assert_eq!(decode(&png(64, 32)).unwrap().width, 64);
        assert_eq!(decode(&png(512, 256)).unwrap().height, 256);
        let legacy = decode(&png(22, 17)).unwrap();
        assert_eq!((legacy.width, legacy.height), (64, 32));
        assert!(decode(&png(100, 40)).is_err());
        assert!(decode(b"nope").is_err());
        let frames = decode_frames(&png(128, 64 * 32), 32).unwrap();
        assert_eq!(frames.len(), 32);
        assert_eq!((frames[31].width, frames[31].height), (128, 64));
        assert!(
            decode_frames(&png(128, 64 * 32), 31).is_err(),
            "frame count must match"
        );
        assert!(decode_frames(&png(100, 50 * 4), 4).is_err());
    }

    #[test]
    fn catalog_entries_are_checked() {
        assert!(texture_path_ok("textures/astra-violet.png"));
        assert!(texture_path_ok("textures/nova.anim.png"));
        assert!(!texture_path_ok("textures/a.b.png"));
        for bad in [
            "textures/../x.png",
            "astra.png",
            "textures/A.png",
            "textures/x.gif",
        ] {
            assert!(!texture_path_ok(bad), "{bad}");
        }
        let cape: Cape = serde_json::from_str(
            r#"{"id":"founder","name":"Founder","texture":"textures/founder.png","access":"restricted","owners":["AbC"]}"#,
        )
        .unwrap();
        assert!(cape.allowed("abc") && !cape.allowed("def"));
        let open: Cape =
            serde_json::from_str(r#"{"id":"astra","name":"Astra","texture":"textures/astra.png"}"#)
                .unwrap();
        assert!(open.allowed("anyone"));
        assert!(open.animation.is_none() && open.author.is_empty());
        // The real catalog format: an animated cape keeps its frames; a broken animation is
        // dropped, the cape itself stays.
        let list = parse_catalog(br#"{"version":1,"capes":[
            {"id":"nova","name":"Nova","texture":"textures/nova.png","author":"Astra Studio","added":"2026-12-11",
             "animation":{"texture":"textures/nova.anim.png","frames":32,"frame_ms":100}},
            {"id":"odd","name":"Odd","texture":"textures/odd.png",
             "animation":{"texture":"../odd.png","frames":32}}]}"#)
        .unwrap();
        assert_eq!(list[0].animation.as_ref().unwrap().frames, 32);
        assert_eq!(list[0].added, "2026-12-11");
        assert!(list[1].animation.is_none());
    }

    #[test]
    fn request_message_matches_the_service() {
        assert_eq!(
            request_message("F4A01DA72D494134B680BEE4B983C25B", None, 5),
            "astra-cape:v1:f4a01da72d494134b680bee4b983c25b:none:5"
        );
        assert_eq!(
            request_message("ab", Some("astra"), 1),
            "astra-cape:v1:ab:astra:1"
        );
    }

    /// Real round trip with the signed-in account, then back to no cape:
    /// `ASTRA_ROOT=%LOCALAPPDATA%/AstraClient cargo test -p astra-core capes_live -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs network and a signed-in account"]
    async fn capes_live() {
        let root = std::path::PathBuf::from(std::env::var("ASTRA_ROOT").unwrap());
        let crate::auth::Restored::Session(session) = crate::auth::restore(&root).await else {
            panic!("not signed in");
        };
        let before = current(&session.profile.id).await.unwrap();
        println!("before: {before:?}");
        select(&session, Some("astra")).await.unwrap();
        assert_eq!(
            current(&session.profile.id).await.unwrap().as_deref(),
            Some("astra")
        );
        let png = http()
            .get(format!("{API}/v1/capes/{}", session.profile.id))
            .send()
            .await
            .unwrap();
        assert_eq!(png.status(), 200);
        assert!(decode(&png.bytes().await.unwrap()).is_ok());
        // Cooldown of the service, then restore the previous state.
        tokio::time::sleep(Duration::from_secs(11)).await;
        select(&session, before.as_deref()).await.unwrap();
        println!(
            "restored: {:?}",
            current(&session.profile.id).await.unwrap()
        );
    }
}
