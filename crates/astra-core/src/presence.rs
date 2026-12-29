//! "I am playing with Astra Client": while the game runs, the launcher tells the Astra service so
//! that other Astra players see the Astra badge at this player's name (nametag, tab list).
//!
//! Signed with the player's Mojang certificate like a cape choice, so nobody can announce someone
//! else and the access token never leaves for anyone but Mojang. Stored by the service: only
//! "online" with an expiry (`PRESENCE_TTL` in the worker, 30 minutes), renewed every
//! [`RENEW`] while the game runs and withdrawn when it closes.

use std::time::Duration;

use crate::capes::API;

/// How often presence is renewed while the game runs (the service forgets it after 30 minutes).
pub const RENEW: Duration = Duration::from_secs(15 * 60);
const TIMEOUT: Duration = Duration::from_secs(10);

/// What the player signs. Must match `presenceMessage` in the worker.
pub fn message(uuid: &str, online: bool, ts: i64) -> String {
    format!(
        "astra-presence:v1:{}:{}:{ts}",
        uuid.to_lowercase(),
        if online { "on" } else { "off" }
    )
}

/// Announces (`online`) or withdraws presence for the account with this Minecraft token.
pub async fn announce(token: &str, uuid: &str, online: bool) -> Result<(), String> {
    let cert = crate::auth::player_certificate(token)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let uuid = uuid.replace('-', "").to_lowercase();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let signature = cert
        .sign(message(&uuid, online, ts).as_bytes())
        .map_err(|e| format!("{e:?}"))?;
    let r = crate::http::client()
        .post(format!("{API}/v1/presence"))
        .timeout(TIMEOUT)
        .json(&serde_json::json!({
            "uuid": uuid,
            "online": online,
            "ts": ts,
            "publicKey": cert.public_key,
            "expiresAt": cert.expires_at,
            "keySignature": cert.key_signature,
            "signature": signature,
        }))
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if r.status().is_success() {
        Ok(())
    } else {
        Err(format!(
            "Astra-Dienst antwortete mit {}",
            r.status().as_u16()
        ))
    }
}

/// Keeps presence alive until dropped: announce now, renew every [`RENEW`], withdraw on drop.
/// Failures only log; the game never waits for this.
pub struct Presence {
    renew: tokio::task::JoinHandle<()>,
    token: String,
    uuid: String,
}

impl Presence {
    pub fn start(token: String, uuid: String) -> Self {
        let (t, u) = (token.clone(), uuid.clone());
        let renew = tokio::spawn(async move {
            loop {
                if let Err(e) = announce(&t, &u, true).await {
                    tracing::warn!("Astra presence not announced: {e}");
                }
                tokio::time::sleep(RENEW).await;
            }
        });
        Self { renew, token, uuid }
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        self.renew.abort();
        let (t, u) = (
            std::mem::take(&mut self.token),
            std::mem::take(&mut self.uuid),
        );
        // Fire and forget: if this fails, the service forgets the player after 30 minutes anyway.
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move {
                if let Err(e) = announce(&t, &u, false).await {
                    tracing::warn!("Astra presence not withdrawn: {e}");
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_matches_the_service() {
        assert_eq!(
            message("F4A01DA72D494134B680BEE4B983C25B", true, 5),
            "astra-presence:v1:f4a01da72d494134b680bee4b983c25b:on:5"
        );
        assert_eq!(message("ab", false, 1), "astra-presence:v1:ab:off:1");
    }
}
