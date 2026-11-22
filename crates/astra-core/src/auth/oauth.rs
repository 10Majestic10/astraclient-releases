//! OAuth 2.0 authorization code flow with PKCE (RFC 7636) and a loopback redirect (RFC 8252).

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::{AuthError, CLIENT_ID};

const AUTHORIZE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";
/// After this the browser tab is assumed closed and the sign-in counts as cancelled.
const WAIT: Duration = Duration::from_secs(5 * 60);

pub struct Tokens {
    pub access: String,
    pub refresh: String,
}

pub async fn authorize() -> Result<Tokens, AuthError> {
    let net = |e: std::io::Error| AuthError::Network(e.to_string());
    // Random free port on the loopback interface only; Microsoft accepts any port for it.
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(net)?;
    let redirect = format!(
        "http://127.0.0.1:{}",
        listener.local_addr().map_err(net)?.port()
    );
    let verifier = random_token();
    let state = random_token();
    let url = Url::parse_with_params(
        AUTHORIZE,
        [
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("scope", SCOPE),
            ("code_challenge", &challenge(&verifier)),
            ("code_challenge_method", "S256"),
            ("state", &state),
            ("prompt", "select_account"),
        ],
    )
    .expect("static authorize URL is valid");
    open_browser(url.as_str())?;

    let code = tokio::time::timeout(WAIT, wait_for_code(&listener, &state))
        .await
        .map_err(|_| AuthError::Cancelled)??;
    exchange(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &redirect),
        ("code_verifier", &verifier),
    ])
    .await
}

pub async fn refresh(refresh_token: &str) -> Result<Tokens, AuthError> {
    exchange(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ])
    .await
}

/// 32 random bytes, base64url: used for the PKCE verifier and the `state`.
fn random_token() -> String {
    let mut bytes = [0u8; 32];
    aws_lc_rs::rand::fill(&mut bytes).expect("system random generator is available");
    B64.encode(bytes)
}

fn challenge(verifier: &str) -> String {
    B64.encode(aws_lc_rs::digest::digest(
        &aws_lc_rs::digest::SHA256,
        verifier.as_bytes(),
    ))
}

fn open_browser(url: &str) -> Result<(), AuthError> {
    // The default browser via the shell's URL handler; the URL is one argument, never shell-parsed.
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(drop)
        .map_err(|e| AuthError::Failed(format!("could not open the browser: {e}")))
}

#[derive(Debug, PartialEq)]
enum Callback {
    Code(String),
    Error(AuthError),
    /// Not our redirect (favicon, wrong `state`): answered with 404, keep waiting.
    Ignore,
}

fn parse_callback(target: &str, expected_state: &str) -> Callback {
    let Ok(url) = Url::parse(&format!("http://127.0.0.1{target}")) else {
        return Callback::Ignore;
    };
    let get = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    // A request with another state did not come from our sign-in (CSRF), so it cannot end it.
    if url.path() != "/" || get("state").as_deref() != Some(expected_state) {
        return Callback::Ignore;
    }
    match (get("code"), get("error")) {
        (Some(code), _) if !code.is_empty() => Callback::Code(code),
        (_, Some(e)) if e == "access_denied" => Callback::Error(AuthError::Denied),
        (_, e) => Callback::Error(AuthError::Failed(format!(
            "authorization failed: {}",
            e.unwrap_or_default()
        ))),
    }
}

async fn wait_for_code(listener: &TcpListener, state: &str) -> Result<String, AuthError> {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            continue;
        };
        let mut buf = vec![0u8; 8192];
        let n = stream.read(&mut buf).await.unwrap_or(0);
        let request = String::from_utf8_lossy(&buf[..n]);
        let target = request
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("GET "))
            .and_then(|rest| rest.split(' ').next())
            .unwrap_or("");
        let callback = parse_callback(target, state);
        let (status, page) = match &callback {
            Callback::Code(_) => (
                "200 OK",
                page(
                    "Anmeldung abgeschlossen",
                    "Du kannst dieses Fenster schließen und zu Astra Client zurückkehren.",
                ),
            ),
            Callback::Error(_) => (
                "200 OK",
                page(
                    "Anmeldung abgebrochen",
                    "Du kannst dieses Fenster schließen. In Astra Client kannst du es erneut versuchen.",
                ),
            ),
            Callback::Ignore => ("404 Not Found", String::new()),
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
            page.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.shutdown().await;
        match callback {
            Callback::Code(code) => return Ok(code),
            Callback::Error(e) => return Err(e),
            Callback::Ignore => {}
        }
    }
}

/// The page the browser shows after the redirect, in the app's colours.
fn page(title: &str, body: &str) -> String {
    format!(
        r#"<!doctype html><html lang="de"><meta charset="utf-8"><title>Astra Client</title>
<body style="margin:0;height:100vh;display:grid;place-items:center;background:#0F0B1A;color:#EDE9F7;font:16px/1.5 'Segoe UI',system-ui,sans-serif">
<main style="text-align:center;max-width:420px;padding:24px"><div style="color:#A78BFA;font-size:28px">✦</div>
<h1 style="font-size:20px;font-weight:600;margin:12px 0 8px">{title}</h1><p style="margin:0;color:#B8AFD0">{body}</p></main></body></html>"#
    )
}

#[derive(serde::Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
}

#[derive(serde::Deserialize, Default)]
struct ErrorResponse {
    #[serde(default)]
    error: String,
    #[serde(default)]
    error_description: String,
}

async fn exchange(params: &[(&str, &str)]) -> Result<Tokens, AuthError> {
    let mut form = vec![("client_id", CLIENT_ID), ("scope", SCOPE)];
    form.extend_from_slice(params);
    let response = crate::http::client()
        .post(TOKEN)
        .form(&form)
        .send()
        .await
        .map_err(AuthError::network)?;
    if response.status().is_success() {
        let t: TokenResponse = response.json().await.map_err(AuthError::network)?;
        return Ok(Tokens {
            access: t.access_token,
            refresh: t.refresh_token,
        });
    }
    let e: ErrorResponse = response.json().await.unwrap_or_default();
    if e.error == "invalid_grant" {
        Err(AuthError::Expired)
    } else {
        // Microsoft's error texts never contain the tokens.
        Err(AuthError::Failed(format!(
            "token request failed: {} {}",
            e.error, e.error_description
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_is_base64url_sha256() {
        // SHA-256("abc") from FIPS 180-2, base64url without padding.
        assert_eq!(
            challenge("abc"),
            "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0"
        );
    }

    #[test]
    fn random_tokens_are_long_and_differ() {
        let (a, b) = (random_token(), random_token());
        assert_eq!(a.len(), 43);
        assert_ne!(a, b);
    }

    #[test]
    fn callback_needs_the_right_state() {
        assert_eq!(
            parse_callback("/?code=abc&state=s1", "s1"),
            Callback::Code("abc".into())
        );
        assert_eq!(
            parse_callback("/?code=abc&state=evil", "s1"),
            Callback::Ignore
        );
        assert_eq!(parse_callback("/?code=abc", "s1"), Callback::Ignore);
        assert_eq!(parse_callback("/favicon.ico", "s1"), Callback::Ignore);
        assert_eq!(parse_callback("", "s1"), Callback::Ignore);
    }

    #[test]
    fn declined_consent_is_its_own_error() {
        assert_eq!(
            parse_callback("/?error=access_denied&state=s1", "s1"),
            Callback::Error(AuthError::Denied)
        );
        assert!(matches!(
            parse_callback("/?error=server_error&state=s1", "s1"),
            Callback::Error(AuthError::Failed(_))
        ));
    }
}
