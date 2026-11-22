//! Microsoft token → Xbox Live → XSTS → Minecraft access token → Minecraft profile.

use serde::Deserialize;
use serde_json::json;

use super::{AuthError, Profile};

const XBL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const LOGIN: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const PROFILE: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxToken {
    token: String,
    display_claims: Claims,
}

#[derive(Deserialize)]
struct Claims {
    xui: Vec<UserHash>,
}

#[derive(Deserialize)]
struct UserHash {
    uhs: String,
}

#[derive(Deserialize, Default)]
struct XboxError {
    #[serde(rename = "XErr", default)]
    code: u64,
}

pub async fn minecraft_token(ms_access: &str) -> Result<String, AuthError> {
    let xbl = xbox(
        XBL,
        json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_access}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        }),
    )
    .await?;
    let xsts = xbox(
        XSTS,
        json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl.token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        }),
    )
    .await?;
    let user_hash = xsts
        .display_claims
        .xui
        .first()
        .map(|x| x.uhs.as_str())
        .ok_or_else(|| AuthError::Failed("XSTS answer without user hash".into()))?;

    #[derive(Deserialize)]
    struct Login {
        access_token: String,
    }
    let response = crate::http::client()
        .post(LOGIN)
        .json(&json!({ "identityToken": format!("XBL3.0 x={user_hash};{}", xsts.token) }))
        .send()
        .await
        .map_err(AuthError::network)?;
    // Mojang answers 403 ("Invalid app registration") until the app is approved.
    if response.status() == reqwest::StatusCode::FORBIDDEN {
        return Err(AuthError::AppNotApproved);
    }
    let login: Login = checked(response)?
        .json()
        .await
        .map_err(AuthError::network)?;
    Ok(login.access_token)
}

pub async fn profile(minecraft_token: &str) -> Result<Profile, AuthError> {
    #[derive(Deserialize)]
    struct Raw {
        id: String,
        name: String,
        #[serde(default)]
        skins: Vec<RawSkin>,
    }
    #[derive(Deserialize)]
    struct RawSkin {
        state: String,
        url: String,
        #[serde(default)]
        variant: String,
    }
    let response = crate::http::client()
        .get(PROFILE)
        .bearer_auth(minecraft_token)
        .send()
        .await
        .map_err(AuthError::network)?;
    // No profile = the account does not own Java Edition (or never picked a name).
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AuthError::NoGame);
    }
    let raw: Raw = checked(response)?
        .json()
        .await
        .map_err(AuthError::network)?;
    let active = raw.skins.into_iter().find(|s| s.state == "ACTIVE");
    Ok(Profile {
        id: raw.id,
        name: raw.name,
        slim: active
            .as_ref()
            .is_some_and(|s| s.variant.eq_ignore_ascii_case("slim")),
        skin_url: active.map(|s| s.url),
    })
}

async fn xbox(url: &str, body: serde_json::Value) -> Result<XboxToken, AuthError> {
    let response = crate::http::client()
        .post(url)
        .header("Accept", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(AuthError::network)?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        let e: XboxError = response.json().await.unwrap_or_default();
        return Err(xbox_error(e.code));
    }
    checked(response)?.json().await.map_err(AuthError::network)
}

/// Known XSTS error codes (documented by the Xbox Live team, used by every launcher).
fn xbox_error(code: u64) -> AuthError {
    match code {
        2_148_916_233 => AuthError::NoXboxAccount,
        2_148_916_235..=2_148_916_237 => AuthError::Region,
        2_148_916_238 => AuthError::Child,
        other => AuthError::Failed(format!("Xbox Live refused sign-in (XErr {other})")),
    }
}

fn checked(response: reqwest::Response) -> Result<reqwest::Response, AuthError> {
    let status = response.status();
    if status.is_success() {
        Ok(response)
    } else {
        Err(AuthError::Failed(format!(
            "{} answered {status}",
            response.url().host_str().unwrap_or("server")
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_xsts_codes_get_their_own_error() {
        assert_eq!(xbox_error(2148916233), AuthError::NoXboxAccount);
        assert_eq!(xbox_error(2148916235), AuthError::Region);
        assert_eq!(xbox_error(2148916238), AuthError::Child);
        assert!(matches!(xbox_error(1), AuthError::Failed(_)));
    }

    #[test]
    fn xbox_answers_parse() {
        let t: XboxToken = serde_json::from_str(
            r#"{"IssueInstant":"x","NotAfter":"y","Token":"abc","DisplayClaims":{"xui":[{"uhs":"123"}]}}"#,
        )
        .unwrap();
        assert_eq!(
            (t.token.as_str(), t.display_claims.xui[0].uhs.as_str()),
            ("abc", "123")
        );
        let e: XboxError =
            serde_json::from_str(r#"{"Identity":"0","XErr":2148916238,"Message":""}"#).unwrap();
        assert_eq!(e.code, 2148916238);
    }
}
