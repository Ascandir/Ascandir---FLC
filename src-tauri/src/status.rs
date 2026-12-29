//! Asks a Foundry server who is there. From here instead of from the page, as the browser would
//! want the user's permission for every server in the home network.

use std::time::Duration;

use serde::Serialize;
use tauri::{Url, WebviewWindow};
use ureq::http::StatusCode;
use ureq::http::header::LOCATION;

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Status {
    Online {
        details: serde_json::Value,
    },
    /// Something in front of the server, like Cloudflare Access, wants a login first. Whether the
    /// server behind it runs can't be known until then.
    Login,
}

/// `window` is the FLC window, which shares its cookies with the Foundry windows. That way a login
/// at Cloudflare Access made there counts here, too.
#[tauri::command(async)]
pub fn server_status(window: WebviewWindow, url: Url) -> Result<Status, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        // Followed by hand, so that cookies only go where they belong.
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();

    let mut target = url;
    // One for http to https, one for a server that moved to another path.
    for _ in 0..3 {
        if !matches!(target.scheme(), "http" | "https") {
            return Err("not a web address".into());
        }
        let mut request = agent
            .get(target.as_str())
            .header("Accept", "application/json");
        let cookies: Vec<_> = window
            .cookies_for_url(target.clone())
            .unwrap_or_default()
            .iter()
            .map(|cookie| format!("{}={}", cookie.name(), cookie.value()))
            .collect();
        if !cookies.is_empty() {
            request = request.header("Cookie", cookies.join("; "));
        }
        let mut response = request.call().map_err(|e| e.to_string())?;

        let status = response.status();
        if status.is_redirection() {
            let next = response
                .headers()
                .get(LOCATION)
                .and_then(|location| location.to_str().ok())
                .and_then(|location| target.join(location).ok())
                .ok_or("redirect to nowhere")?;
            if next.host_str() != target.host_str() || next.path().starts_with("/cdn-cgi/access") {
                return Ok(Status::Login);
            }
            target = next;
            continue;
        }
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Ok(Status::Login);
        }
        if !status.is_success() {
            return Err(status.to_string());
        }
        let details = response
            .body_mut()
            .with_config()
            .limit(64 * 1024)
            .read_json()
            .map_err(|e| e.to_string())?;
        return Ok(Status::Online { details });
    }
    Err("too many redirects".into())
}
