//! Authorization of this application to edit OSM on behalf of the user, with OAuth 2.0 (authorization code):
//! the user registers an application in the OSM account settings, with `write_api` as permission and the
//! URL of `get_redirect_url` as redirect URI, and gives its client id and secret in the `OSM_OAUTH_CLIENT_ID`
//! and `OSM_OAUTH_CLIENT_SECRET` environment variables. The user accepts the authorization once on the OSM
//! website, which redirects to the api-server with a code, exchanged for an access token. OSM access tokens
//! do not expire: the token is kept in a file until the user revokes it in the OSM account settings.

use anyhow::{bail, ensure, Context, Result};
use reqwest::Client;
use serde::Deserialize;
use shared::config;
use std::path::PathBuf;
use std::sync::Mutex;
use uuid::Uuid;

/// Permission asked: change the map
const SCOPE: &str = "write_api";

/// Path of the api-server where OSM redirects the user once the authorization is accepted
pub const AUTHORIZED_PATH: &str = "/osm/authorized";

/// State of the authorization the user was last sent to: the redirect must give it back, which tells it
/// answers a request made here
static PENDING_STATE: Mutex<Option<String>> = Mutex::new(None);

/// URL of the OSM website, the `OSM_OAUTH_URL` environment variable: the main one by default, or the one of
/// the development server (`https://master.apis.dev.openstreetmap.org`) to try the edits
fn get_oauth_url() -> String {
    config::get_env_value("OSM_OAUTH_URL", "https://www.openstreetmap.org")
}

/// Client id and secret of the application registered in OSM
fn get_client() -> Result<(String, String)> {
    let id = config::get_env_value("OSM_OAUTH_CLIENT_ID", "");
    let secret = config::get_env_value("OSM_OAUTH_CLIENT_SECRET", "");
    ensure!(
        !id.is_empty() && !secret.is_empty(),
        "OSM_OAUTH_CLIENT_ID and OSM_OAUTH_CLIENT_SECRET are not set: register an application in the OSM \
         account settings, with the redirect URI {}",
        get_redirect_url()
    );
    Ok((id, secret))
}

/// Redirect URI to register in OSM: the api-server on this computer, on the port of the `API_PORT`
/// environment variable
pub fn get_redirect_url() -> String {
    format!(
        "http://127.0.0.1:{}{AUTHORIZED_PATH}",
        config::get_env_value("API_PORT", "3001")
    )
}

/// File keeping the access token, the `OSM_ACCESS_TOKEN_FILE` environment variable: `.osm_access_token` at the
/// root of the repository by default, ignored by git
fn get_token_path() -> PathBuf {
    PathBuf::from(config::get_env_value(
        "OSM_ACCESS_TOKEN_FILE",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../.osm_access_token"),
    ))
}

/// Access token of the user, `None` until the authorization is accepted
pub fn get_access_token() -> Result<Option<String>> {
    let path = get_token_path();
    if !path.exists() {
        return Ok(None);
    }
    let token = std::fs::read_to_string(&path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    Ok(Some(token.trim().to_string()).filter(|token| !token.is_empty()))
}

/// URL of the OSM page where the user accepts the authorization
fn authorization_url(oauth_url: &str, client_id: &str, redirect_url: &str, state: &str) -> String {
    format!(
        "{oauth_url}/oauth2/authorize?response_type=code&client_id={}&redirect_uri={}&scope={SCOPE}&state={}",
        urlencoding::encode(client_id),
        urlencoding::encode(redirect_url),
        urlencoding::encode(state)
    )
}

/// Start an authorization: returns the URL of the OSM page to open, which replaces the one of an
/// authorization started before
pub fn start_authorization() -> Result<String> {
    let (client_id, _) = get_client()?;
    let state = Uuid::new_v4().to_string();
    let url = authorization_url(&get_oauth_url(), &client_id, &get_redirect_url(), &state);
    *PENDING_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(state);
    Ok(url)
}

/// Response of the token request
#[derive(Deserialize)]
struct Token {
    access_token: String,
}

/// Exchange the code given by the redirect for an access token
async fn exchange_code(
    client: &Client,
    oauth_url: &str,
    (client_id, client_secret): (&str, &str),
    redirect_url: &str,
    code: &str,
) -> Result<String> {
    let body: Vec<String> = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_url),
        ("client_id", client_id),
        ("client_secret", client_secret),
    ]
    .iter()
    .map(|(key, value)| format!("{key}={}", urlencoding::encode(value)))
    .collect();
    let response = client
        .post(format!("{oauth_url}/oauth2/token"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body.join("&"))
        .send()
        .await
        .context("OSM: failed to request the access token")?;
    let status = response.status();
    if !status.is_success() {
        bail!(
            "OSM: access token refused ({status}): {}",
            response.text().await.unwrap_or_default()
        );
    }
    let token: Token = response
        .json()
        .await
        .context("OSM: invalid access token response")?;
    Ok(token.access_token)
}

/// Keep the access token in the file of `get_token_path`, readable by the user only
fn save_access_token(token: &str) -> Result<()> {
    let path = get_token_path();
    std::fs::write(&path, token).with_context(|| format!("Failed to write {}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// End the authorization started by `start_authorization` with the code and state of the redirect: the
/// access token is requested and kept. Fails when the state is not the one of the authorization started,
/// which can then not be ended by another redirect.
pub async fn finish_authorization(code: &str, state: &str) -> Result<()> {
    let pending = PENDING_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    ensure!(
        pending.as_deref() == Some(state),
        "OSM: this authorization was not started here, or was replaced by another one"
    );
    let (client_id, client_secret) = get_client()?;
    let token = exchange_code(
        &Client::new(),
        &get_oauth_url(),
        (&client_id, &client_secret),
        &get_redirect_url(),
        code,
    )
    .await?;
    save_access_token(&token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_env::lock_env;
    use axum::http::StatusCode;
    use axum::routing::post;
    use axum::Router;

    #[test]
    fn test_authorization_url() {
        assert_eq!(
            authorization_url("https://osm.test", "id 1", "http://127.0.0.1:3001/osm/authorized", "a&b"),
            "https://osm.test/oauth2/authorize?response_type=code&client_id=id%201\
             &redirect_uri=http%3A%2F%2F127.0.0.1%3A3001%2Fosm%2Fauthorized&scope=write_api&state=a%26b"
        );
    }

    /// URL of a local server answering the token requests with the status, and with their body as access token
    async fn serve_token(status: StatusCode) -> String {
        let router = Router::new().route(
            "/oauth2/token",
            post(move |body: String| async move {
                (
                    status,
                    serde_json::json!({ "access_token": body }).to_string(),
                )
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });
        url
    }

    #[tokio::test]
    async fn test_exchange_code() {
        let client = Client::builder().no_proxy().build().unwrap();
        // (status of the token request, whether a token is given)
        let cases = [(StatusCode::OK, true), (StatusCode::BAD_REQUEST, false)];
        for (status, is_given) in cases {
            let oauth_url = serve_token(status).await;
            let token =
                exchange_code(&client, &oauth_url, ("id", "s&cret"), "http://a/b", "c d").await;
            let expected =
                "grant_type=authorization_code&code=c%20d&redirect_uri=http%3A%2F%2Fa%2Fb\
                            &client_id=id&client_secret=s%26cret";
            assert_eq!(
                token.ok().as_deref(),
                is_given.then_some(expected),
                "{status}"
            );
        }
    }

    #[tokio::test]
    async fn test_finish_authorization_with_another_state() {
        let url = {
            let _env = lock_env();
            std::env::set_var("OSM_OAUTH_CLIENT_ID", "id");
            std::env::set_var("OSM_OAUTH_CLIENT_SECRET", "secret");
            let url = start_authorization();
            std::env::remove_var("OSM_OAUTH_CLIENT_ID");
            std::env::remove_var("OSM_OAUTH_CLIENT_SECRET");
            url.unwrap()
        };
        assert!(url.contains("client_id=id&"), "{url}");
        // Refused before any request, and the authorization started is dropped
        for _ in 0..2 {
            let error = finish_authorization("code", "another state")
                .await
                .unwrap_err();
            assert!(error.to_string().contains("not started here"), "{error}");
        }
    }

    #[test]
    fn test_access_token_file() {
        let _env = lock_env();
        let directory = tempfile::tempdir().unwrap();
        std::env::set_var("OSM_ACCESS_TOKEN_FILE", directory.path().join("token"));
        let before = get_access_token().unwrap();
        save_access_token("abc").unwrap();
        let after = get_access_token().unwrap();
        std::env::remove_var("OSM_ACCESS_TOKEN_FILE");
        assert_eq!((before, after), (None, Some("abc".to_string())));
    }
}
