use std::sync::OnceLock;
use std::time::Duration;

/// One shared HTTPS client (connection pool, rustls, Windows certificate store).
/// The user agent names only the app and version, never user data.
pub fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("AstraClient/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build()
            .expect("static HTTP client configuration is valid")
    })
}
