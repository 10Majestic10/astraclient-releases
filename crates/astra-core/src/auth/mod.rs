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
