//! Microsoft account sign-in: OAuth 2.0 with PKCE in the system browser → Xbox Live → XSTS →
//! Minecraft. Public client: no own server, no client secret.
//!
//! Only the Microsoft refresh token is kept on disk (DPAPI-encrypted, see `store`). The Minecraft
//! access token lives in memory only and is never logged.

mod oauth;
mod store;
mod xbox;

use std::path::Path;

/// Azure app "Astra Client" (personal Microsoft accounts, public client). Not a secret.
pub const CLIENT_ID: &str = "29870e4f-1ea7-4e69-b015-8438efd17306";

/// The Minecraft profile of the signed-in player.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    /// UUID without dashes, as Mojang returns it.
    pub id: String,
    pub name: String,
    /// Active skin texture; `None` means Mojang's default skin.
    pub skin_url: Option<String>,
    pub slim: bool,
}

/// A signed-in player. The token is needed later to launch the game.
#[derive(Clone)]
pub struct Session {
    pub profile: Profile,
    pub minecraft_token: String,
}

impl std::fmt::Debug for Session {
    // Never print the token, not even in debug logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("profile", &self.profile)
            .finish_non_exhaustive()
    }
}

/// Why signing in did not work. Each case has its own message in the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum AuthError {
    /// Browser closed or no answer within the time limit.
    Cancelled,
    /// The user declined the permission request.
    Denied,
    Network(String),
    /// Microsoft account without an Xbox profile.
    NoXboxAccount,
    /// Child account that is not part of a family group.
    Child,
    /// Xbox Live not available in the country, or age verification required.
    Region,
    /// Mojang has not (yet) approved this app for the Minecraft API.
    AppNotApproved,
    /// The account does not own Minecraft: Java Edition.
    NoGame,
    /// Stored sign-in is no longer valid; the user must sign in again.
    Expired,
    Failed(String),
}

impl AuthError {
    fn network(e: reqwest::Error) -> Self {
        // Without the URL: it can carry query parameters.
        Self::Network(e.without_url().to_string())
    }
}

const SKINS: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const CERTIFICATES: &str = "https://api.minecraftservices.com/player/certificates";

/// Sets the skin of the signed-in account through Mojang's API (the same request minecraft.net
/// makes). Returns the updated profile. The token goes only to Mojang, as a bearer header.
pub async fn set_skin(token: &str, png: Vec<u8>, slim: bool) -> Result<Profile, AuthError> {
    let file = reqwest::multipart::Part::bytes(png)
        .file_name("skin.png")
        .mime_str("image/png")
        .map_err(AuthError::network)?;
    let form = reqwest::multipart::Form::new()
        .text("variant", if slim { "slim" } else { "classic" })
        .part("file", file);
    let response = crate::http::client()
        .post(SKINS)
        .bearer_auth(token)
        .multipart(form)
        .send()
        .await
        .map_err(AuthError::network)?;
    skin_answer(response.status())?;
    xbox::profile(token).await
}

fn skin_answer(status: reqwest::StatusCode) -> Result<(), AuthError> {
    match status.as_u16() {
        200..=299 => Ok(()),
        401 => Err(AuthError::Expired),
        429 => Err(AuthError::Failed(
            "Zu viele Skin-Wechsel in kurzer Zeit. Versuche es in ein paar Minuten erneut.".into(),
        )),
        400 => Err(AuthError::Failed(
            "Mojang hat diesen Skin abgelehnt.".into(),
        )),
        s => Err(AuthError::Failed(format!(
            "Mojang antwortete mit Fehler {s}."
        ))),
    }
}

/// A key pair Mojang issued for this player (the keys Minecraft signs chat with). Mojang's
/// signature binds the public key to the player's UUID, so a third party can check that a
/// request signed with the private key comes from this account – without any token.
pub struct Certificate {
    /// PKCS#8 DER (Mojang labels it "RSA PRIVATE KEY", the content is PKCS#8).
    private_key: Vec<u8>,
    /// X.509 SubjectPublicKeyInfo DER, base64.
    pub public_key: String,
    /// Unix milliseconds, as Mojang signed it.
    pub expires_at: i64,
    /// Mojang's signature (v2) over UUID + expiry + public key, base64.
    pub key_signature: String,
}

impl std::fmt::Debug for Certificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Certificate")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl Certificate {
    /// SHA256withRSA (PKCS#1 v1.5) signature of `message`, base64.
    pub fn sign(&self, message: &[u8]) -> Result<String, AuthError> {
        use aws_lc_rs::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
        use base64::Engine;
        let key = RsaKeyPair::from_pkcs8(&self.private_key)
            .map_err(|_| AuthError::Failed("Mojang-Schlüssel unlesbar.".into()))?;
        let mut sig = vec![0; key.public_modulus_len()];
        key.sign(
            &RSA_PKCS1_SHA256,
            &aws_lc_rs::rand::SystemRandom::new(),
            message,
            &mut sig,
        )
        .map_err(|_| AuthError::Failed("Signieren fehlgeschlagen.".into()))?;
        Ok(base64::engine::general_purpose::STANDARD.encode(sig))
    }
}

/// Fetches a fresh player certificate. The token is only sent to Mojang.
pub async fn player_certificate(token: &str) -> Result<Certificate, AuthError> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Raw {
        key_pair: KeyPair,
        public_key_signature_v2: String,
        expires_at: String,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct KeyPair {
        private_key: String,
        public_key: String,
    }
    let response = crate::http::client()
        .post(CERTIFICATES)
        .bearer_auth(token)
        .header("content-length", "0")
        .send()
        .await
        .map_err(AuthError::network)?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(AuthError::Expired);
    }
    if !response.status().is_success() {
        return Err(AuthError::Failed(format!(
            "Mojang gab kein Zertifikat aus ({}).",
            response.status().as_u16()
        )));
    }
    let raw: Raw = response.json().await.map_err(AuthError::network)?;
    let bad = || AuthError::Failed("Mojang-Zertifikat unlesbar.".into());
    use base64::Engine;
    Ok(Certificate {
        private_key: pem_der(&raw.key_pair.private_key).ok_or_else(bad)?,
        public_key: base64::engine::general_purpose::STANDARD
            .encode(pem_der(&raw.key_pair.public_key).ok_or_else(bad)?),
        expires_at: iso_millis(&raw.expires_at).ok_or_else(bad)?,
        key_signature: raw.public_key_signature_v2,
    })
}

/// The DER bytes inside a PEM block.
pub(crate) fn pem_der(pem: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let body: String = pem
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .flat_map(|l| l.trim().chars())
        .collect();
    base64::engine::general_purpose::STANDARD.decode(body).ok()
}

/// RFC 3339 UTC timestamp ("2026-11-28T20:10:12.345678Z") to Unix milliseconds, truncated like
/// Java's `Instant.toEpochMilli`.
pub fn iso_millis(iso: &str) -> Option<i64> {
    let (date, time) = iso.strip_suffix('Z')?.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let (hms, frac) = time.split_once('.').unwrap_or((time, ""));
    let mut t = hms.split(':').map(|p| p.parse::<i64>().ok());
    let (h, mi, s) = (t.next()??, t.next()??, t.next()??);
    let ms: i64 = format!("{:0<3}", frac.get(..3.min(frac.len()))?)
        .parse()
        .ok()?;
    // Out-of-range fields would overflow below (found by fuzzing).
    let ok = (0..=9999).contains(&y)
        && (1..=12).contains(&m)
        && (1..=31).contains(&day)
        && (0..=23).contains(&h)
        && (0..=59).contains(&mi)
        && (0..=60).contains(&s)
        && frac.bytes().all(|b| b.is_ascii_digit());
    if !ok {
        return None;
    }
    // Days from civil (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi) * 60_000 + s * 1000 + ms)
}

/// Opens the browser for sign-in and completes the whole chain. Saves the sign-in for next time.
pub async fn sign_in(root: &Path) -> Result<Session, AuthError> {
    let ms = oauth::authorize().await?;
    finish(root, ms).await
}

/// Result of restoring the sign-in at startup.
#[derive(Debug, Clone)]
pub enum Restored {
    NotSignedIn,
    Session(Session),
    /// The saved player, and why the silent sign-in failed.
    Failed(Profile, AuthError),
}

/// Whether a sign-in is saved (cheap check, so the UI can show a loading state right away).
pub fn has_saved(root: &Path) -> bool {
    store::file(root).exists()
}

/// Silent sign-in with the saved refresh token. An expired token is deleted.
pub async fn restore(root: &Path) -> Restored {
    let Some((refresh_token, profile)) = store::load(root) else {
        return Restored::NotSignedIn;
    };
    let result = match oauth::refresh(&refresh_token).await {
        Ok(ms) => finish(root, ms).await,
        Err(e) => Err(e),
    };
    match result {
        Ok(session) => Restored::Session(session),
        Err(e) => {
            if e == AuthError::Expired
                && let Err(io) = store::delete(root)
            {
                tracing::warn!("could not delete expired sign-in: {io}");
            }
            Restored::Failed(profile, e)
        }
    }
}

/// Forgets the saved sign-in.
pub fn sign_out(root: &Path) -> std::io::Result<()> {
    store::delete(root)
}

async fn finish(root: &Path, ms: oauth::Tokens) -> Result<Session, AuthError> {
    let minecraft_token = xbox::minecraft_token(&ms.access).await?;
    let profile = xbox::profile(&minecraft_token).await?;
    // Signing in still works for this session if saving fails; only the next start asks again.
    if let Err(e) = store::save(root, &ms.refresh, &profile) {
        tracing::warn!("could not save sign-in: {e}");
    }
    tracing::info!("signed in as {}", profile.name);
    Ok(Session {
        profile,
        minecraft_token,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_timestamps_become_java_millis() {
        assert_eq!(iso_millis("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            iso_millis("2026-11-28T20:10:12.345678Z"),
            Some(1_795_896_612_345)
        );
        assert_eq!(iso_millis("2000-03-01T00:00:00.5Z"), Some(951_868_800_500));
        assert_eq!(iso_millis("garbage"), None);
        assert_eq!(iso_millis("99999999999999-01-01T00:00:00Z"), None);
        assert_eq!(iso_millis("2026-13-01T00:00:00Z"), None);
    }

    #[test]
    fn skin_answers_map_to_messages() {
        assert!(skin_answer(reqwest::StatusCode::OK).is_ok());
        assert_eq!(
            skin_answer(reqwest::StatusCode::UNAUTHORIZED),
            Err(AuthError::Expired)
        );
        assert!(matches!(
            skin_answer(reqwest::StatusCode::TOO_MANY_REQUESTS),
            Err(AuthError::Failed(m)) if m.contains("Zu viele")
        ));
    }

    #[test]
    fn pem_blocks_decode() {
        assert_eq!(
            pem_der("-----BEGIN RSA PUBLIC KEY-----\nAAEC\nAw==\n-----END RSA PUBLIC KEY-----\n"),
            Some(vec![0, 1, 2, 3])
        );
    }
}
