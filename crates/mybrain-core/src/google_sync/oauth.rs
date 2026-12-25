//! Google OAuth 2.0 helper functions (authorization URL, code exchange, token refresh).

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::google_sync::http::{HttpRequest, HttpTransport, url_encode};

pub const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
pub const DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:8787/callback";

pub const SCOPE_CALENDAR: &str = "https://www.googleapis.com/auth/calendar.events";
pub const SCOPE_CALENDAR_LIST: &str = "https://www.googleapis.com/auth/calendar.readonly";
pub const SCOPE_KEEP: &str = "https://www.googleapis.com/auth/keep";

/// Tokens returned by Google's OAuth 2.0 token endpoint.
#[derive(Debug, Clone, Deserialize)]
pub struct OAuthTokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u64>,
    #[serde(default)]
    pub token_type: Option<String>,
}

/// Builds a Google OAuth 2.0 consent URL for Calendar and/or Keep scopes.
pub fn build_auth_url(
    client_id: &str,
    redirect_uri: &str,
    include_calendar: bool,
    include_keep: bool,
) -> String {
    let mut scopes = Vec::new();
    if include_calendar {
        scopes.push(SCOPE_CALENDAR);
        scopes.push(SCOPE_CALENDAR_LIST);
    }
    if include_keep {
        scopes.push(SCOPE_KEEP);
    }
    let scope_str = scopes.join(" ");
    format!(
        "{GOOGLE_AUTH_ENDPOINT}?client_id={}&redirect_uri={}&response_type=code&access_type=offline&prompt=consent&scope={}",
        url_encode(client_id.trim()),
        url_encode(redirect_uri.trim()),
        url_encode(&scope_str)
    )
}

/// Exchanges an authorization code for access and refresh tokens.
pub fn exchange_code(
    transport: &dyn HttpTransport,
    client_id: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: &str,
) -> Result<OAuthTokenResponse> {
    if client_id.trim().is_empty() || code.trim().is_empty() {
        return Err(Error::Sync("client_id and authorization code are required".into()));
    }
    let body = format!(
        "grant_type=authorization_code&client_id={}&client_secret={}&code={}&redirect_uri={}",
        url_encode(client_id.trim()),
        url_encode(client_secret.trim()),
        url_encode(code.trim()),
        url_encode(redirect_uri.trim()),
    );
    let req = HttpRequest::post(GOOGLE_TOKEN_ENDPOINT, body)
        .header("Content-Type", "application/x-www-form-urlencoded");
    let resp = transport.execute(&req)?;
    resp.ensure_success("OAuth2 code exchange")?;
    serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid OAuth2 token response: {e}")))
}

/// Refreshes an expired access token using a refresh token.
pub fn refresh_access_token(
    transport: &dyn HttpTransport,
    client_id: &str,
    client_secret: &str,
    refresh_token: &str,
) -> Result<OAuthTokenResponse> {
    if client_id.trim().is_empty() || refresh_token.trim().is_empty() {
        return Err(Error::Sync("client_id and refresh_token are required".into()));
    }
    let body = format!(
        "grant_type=refresh_token&client_id={}&client_secret={}&refresh_token={}",
        url_encode(client_id.trim()),
        url_encode(client_secret.trim()),
        url_encode(refresh_token.trim()),
    );
    let req = HttpRequest::post(GOOGLE_TOKEN_ENDPOINT, body)
        .header("Content-Type", "application/x-www-form-urlencoded");
    let resp = transport.execute(&req)?;
    resp.ensure_success("OAuth2 token refresh")?;
    serde_json::from_str(&resp.body)
        .map_err(|e| Error::Sync(format!("invalid OAuth2 refresh response: {e}")))
}
