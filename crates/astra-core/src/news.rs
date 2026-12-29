//! Astra news: `news.json` built by the private `astraclient-news` repository and published on
//! GitHub Pages. Loaded with an ETag, cached on disk (shown at once on the next start and when
//! offline) and filtered again by publish time. The feed is untrusted input: size, version and
//! field lengths are checked, images only come from the same site.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const BASE: &str = "https://10majestic10.github.io/astraclient-releases/news/";
const MAX_FEED_BYTES: usize = 2 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 1024 * 1024;
const MAX_ITEMS: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub tag: Option<String>,
    /// UTC, `YYYY-MM-DDTHH:MM:SS.sssZ` (normalised by the build).
    pub publish_at: String,
    /// `images/<file>` on the news site.
    pub image: Option<String>,
    pub excerpt: String,
    /// Markdown.
    pub body: String,
}

#[derive(Deserialize)]
struct Feed {
    version: u32,
    items: Vec<Item>,
}

fn dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("news")
}

/// The feed from the last successful download, if any (already filtered by time).
pub fn cached(cache_dir: &Path) -> Option<Vec<Item>> {
    let bytes = std::fs::read(dir(cache_dir).join("news.json")).ok()?;
    parse(&bytes).ok().map(|items| visible(items, &now_iso()))
}

pub(crate) fn parse(bytes: &[u8]) -> Result<Vec<Item>, String> {
    if bytes.len() > MAX_FEED_BYTES {
        return Err("news.json too large".into());
    }
    let feed: Feed = serde_json::from_slice(bytes).map_err(|e| format!("news.json: {e}"))?;
    if feed.version != 1 {
        return Err(format!("unsupported news.json version {}", feed.version));
    }
    Ok(feed
        .items
        .into_iter()
        .filter(|i| {
            !i.id.is_empty()
                && i.id.len() <= 100
                && !i.title.is_empty()
                && i.title.chars().count() <= 120
                && i.body.len() <= 40_000
                && i.publish_at.len() >= 20
        })
        .take(MAX_ITEMS)
        .collect())
}

/// Published at or before `now`, newest first.
pub fn visible(mut items: Vec<Item>, now: &str) -> Vec<Item> {
    items.retain(|i| i.publish_at.as_str() <= now);
    items.sort_by(|a, b| b.publish_at.cmp(&a.publish_at));
    items
}

/// Downloads the feed if it changed. `Ok(None)` = unchanged since the cached copy.
pub async fn fetch(cache_dir: &Path) -> Result<Option<Vec<Item>>, String> {
    let dir = dir(cache_dir);
    let etag = std::fs::read_to_string(dir.join("etag")).ok();
    let has_cache = dir.join("news.json").is_file();
    let mut req = crate::http::client().get(format!("{BASE}news.json"));
    if let (Some(tag), true) = (&etag, has_cache) {
        req = req.header(reqwest::header::IF_NONE_MATCH, tag.trim());
    }
    let response = req.send().await.map_err(|e| e.without_url().to_string())?;
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    // Not published yet (no gh-pages build so far): there simply are no news.
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Some(Vec::new()));
    }
    let response = response
        .error_for_status()
        .map_err(|e| e.without_url().to_string())?;
    if response
        .content_length()
        .is_some_and(|n| n as usize > MAX_FEED_BYTES)
    {
        return Err("news.json too large".into());
    }
    let new_etag = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = response
        .bytes()
        .await
        .map_err(|e| e.without_url().to_string())?;
    let items = parse(&bytes)?;
    if let Err(e) = crate::fs::write_atomic(&dir.join("news.json"), &bytes) {
        tracing::warn!("could not cache news: {e}");
    } else if let Some(tag) = new_etag {
        let _ = crate::fs::write_atomic(&dir.join("etag"), tag.as_bytes());
    }
    Ok(Some(visible(items, &now_iso())))
}

/// `images/<file>` from the feed, as a safe local file name; `None` for anything else.
fn image_name(rel: &str) -> Option<&str> {
    let name = rel.strip_prefix("images/")?;
    let ok = !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    ok.then_some(name)
}

/// The image of a post, from the disk cache or the news site (max 1 MB).
pub async fn image(rel: &str, cache_dir: &Path) -> Option<Vec<u8>> {
    let name = image_name(rel)?;
    let file = dir(cache_dir).join("images").join(name);
    if let Ok(bytes) = std::fs::read(&file) {
        return Some(bytes);
    }
    let response = crate::http::client()
        .get(format!("{BASE}images/{name}"))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    if response
        .content_length()
        .is_some_and(|n| n as usize > MAX_IMAGE_BYTES)
    {
        return None;
    }
    let bytes = response.bytes().await.ok()?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let _ = crate::fs::write_atomic(&file, &bytes);
    Some(bytes.to_vec())
}

/// Current UTC time in the feed's format, for comparing with `publish_at`.
pub fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    iso_from_unix(secs)
}

fn iso_from_unix(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's days-to-civil algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.000Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// "27. Nov." from `publish_at` (UTC date; good enough for a news list).
pub fn date_label(publish_at: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sep.", "Okt.", "Nov.",
        "Dez.",
    ];
    let month: usize = publish_at
        .get(5..7)
        .and_then(|m| m.parse().ok())
        .unwrap_or(0);
    let day: u32 = publish_at
        .get(8..10)
        .and_then(|d| d.parse().ok())
        .unwrap_or(0);
    match MONTHS.get(month.wrapping_sub(1)) {
        Some(m) if day > 0 => format!("{day}. {m}"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, at: &str) -> Item {
        Item {
            id: id.into(),
            title: format!("Titel {id}"),
            tag: None,
            publish_at: at.into(),
            image: None,
            excerpt: String::new(),
            body: "Text".into(),
        }
    }

    #[test]
    fn future_posts_stay_hidden_and_newest_come_first() {
        let items = vec![
            item("old", "2026-10-01T10:00:00.000Z"),
            item("future", "2026-12-24T17:00:00.000Z"),
            item("new", "2026-11-27T11:00:00.000Z"),
        ];
        let v = visible(items, "2026-11-27T12:00:00.000Z");
        assert_eq!(
            v.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            ["new", "old"]
        );
    }

    #[test]
    fn feed_is_validated() {
        assert!(parse(br#"{"version":2,"items":[]}"#).is_err());
        assert!(parse(b"nonsense").is_err());
        let ok = parse(
            br#"{"version":1,"items":[
              {"id":"a","title":"A","tag":"Update","publish_at":"2026-11-27T11:00:00.000Z","image":null,"excerpt":"x","body":"y"},
              {"id":"","title":"leer","tag":null,"publish_at":"2026-11-27T11:00:00.000Z","image":null,"excerpt":"","body":""}]}"#,
        )
        .unwrap();
        assert_eq!(ok.len(), 1, "entries without id are dropped");
        assert!(parse(&vec![b' '; MAX_FEED_BYTES + 1]).is_err());
    }

    #[test]
    fn only_plain_image_names_are_fetched() {
        assert_eq!(
            image_name("images/winter-update.png"),
            Some("winter-update.png")
        );
        for bad in [
            "images/../x.png",
            "../images/x.png",
            "images/",
            "images/.hidden",
            "https://evil/x.png",
            "images/a/b.png",
        ] {
            assert_eq!(image_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn iso_time_and_labels() {
        assert_eq!(iso_from_unix(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_from_unix(1_795_741_200), "2026-11-27T01:00:00.000Z");
        assert!(now_iso().starts_with("20"));
        assert_eq!(date_label("2026-11-27T11:00:00.000Z"), "27. Nov.");
        assert_eq!(date_label("2026-03-05T11:00:00.000Z"), "5. März");
        assert_eq!(date_label("kaputt"), "");
    }

    #[test]
    fn cache_round_trip() {
        let dir = crate::tests::temp_dir("news_cache");
        assert!(cached(&dir).is_none());
        std::fs::create_dir_all(dir.join("news")).unwrap();
        std::fs::write(
            dir.join("news/news.json"),
            br#"{"version":1,"items":[{"id":"a","title":"A","tag":null,"publish_at":"2026-01-01T00:00:00.000Z","image":null,"excerpt":"","body":"x"}]}"#,
        )
        .unwrap();
        assert_eq!(cached(&dir).unwrap().len(), 1);
    }
}
