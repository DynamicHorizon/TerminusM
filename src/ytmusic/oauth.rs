use axum::extract::{Query, State};
use axum::response::Html;
use axum::routing::get;
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Notify};
use url::{form_urlencoded, Url};

const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_OAUTH_SCOPE: &str =
    "https://www.googleapis.com/auth/youtube https://www.googleapis.com/auth/userinfo.profile";

#[derive(Debug, Clone)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<i64>,
}

pub fn generate_pkce_pair() -> Result<(String, String), String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|e| format!("CSPRNG error generating PKCE: {e}"))?;
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(digest);
    Ok((verifier, challenge))
}

pub fn generate_oauth_state() -> Result<String, String> {
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).map_err(|e| format!("CSPRNG error generating state: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub fn build_google_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    code_challenge: &str,
    state: &str,
) -> String {
    Url::parse_with_params(
        GOOGLE_AUTH_ENDPOINT,
        &[
            ("client_id", client_id),
            ("redirect_uri", redirect_uri),
            ("response_type", "code"),
            ("scope", GOOGLE_OAUTH_SCOPE),
            ("code_challenge", code_challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
            ("access_type", "offline"),
            ("prompt", "select_account consent"),
        ],
    )
    .map(|u| u.to_string())
    .expect("valid Google OAuth authorization URL")
}

pub fn open_in_system_browser(raw_url: &str) -> Result<(), String> {
    let parsed = Url::parse(raw_url.trim()).map_err(|e| format!("Invalid URL: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("Refusing to open non-HTTPS URL in system browser.".to_string());
    }
    let clean = parsed.as_str();

    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
        let url_w: Vec<u16> = OsStr::new(clean).encode_wide().chain(Some(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(url_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            return Err(format!(
                "Failed to open system browser (ShellExecuteW code {}).",
                res.0 as isize
            ));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(clean)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(clean)
            .spawn()
            .map_err(|e| format!("Failed to open browser via xdg-open: {e}"))?;
        Ok(())
    }
}

pub async fn bind_loopback_callback() -> Result<(TcpListener, String), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| format!("Failed to bind local OAuth callback port: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to read OAuth callback port: {e}"))?
        .port();
    Ok((listener, format!("http://127.0.0.1:{port}/oauth/callback")))
}

#[derive(Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Clone)]
struct CallbackState {
    expected_state: String,
    result: Arc<Mutex<Option<Result<String, String>>>>,
    done: Arc<Notify>,
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn callback_html(ok: bool, heading: &str, body: &str) -> Html<String> {
    let accent = if ok { "#36d399" } else { "#ff7b72" };
    let h = escape_html(heading);
    let b = escape_html(body);
    Html(format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>{h} — TerminusM</title>
<style>
  body {{ margin:0; min-height:100vh; display:grid; place-items:center; background:#090a0e; color:#f4f2ec; font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif; }}
  .card {{ max-width:440px; padding:28px 30px; border-radius:16px; background:#141720; border:1px solid #2a3040; text-align:center; box-shadow:0 24px 48px rgba(0,0,0,0.45); }}
  .dot {{ width:12px; height:12px; border-radius:50%; background:{accent}; display:inline-block; margin-bottom:14px; }}
  h1 {{ margin:0 0 10px; font-size:1.35rem; }}
  p {{ margin:0; color:#b3b8c6; line-height:1.5; font-size:0.95rem; }}
</style>
</head>
<body>
  <div class="card">
    <span class="dot"></span>
    <h1>{h}</h1>
    <p>{b}</p>
  </div>
</body>
</html>"#
    ))
}

async fn handle_oauth_callback(
    State(cb): State<CallbackState>,
    Query(q): Query<CallbackQuery>,
) -> Html<String> {
    if q.state.as_deref() != Some(cb.expected_state.as_str()) {
        return callback_html(
            false,
            "Invalid sign-in state",
            "This callback did not match the active TerminusM sign-in request. Please start again from the app.",
        );
    }

    let outcome = if let Some(err) = q.error.filter(|s| !s.trim().is_empty()) {
        let desc = q
            .error_description
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Google returned error: {err}"));
        Err(desc)
    } else if let Some(code) = q.code.filter(|s| !s.trim().is_empty()) {
        Ok(code)
    } else {
        Err("Google callback did not contain an authorization code.".to_string())
    };

    let response_html = match &outcome {
        Ok(_) => callback_html(
            true,
            "Connected to TerminusM",
            "You can close this browser tab now and return to TerminusM while your library finishes syncing.",
        ),
        Err(msg) => callback_html(false, "Sign-in was not completed", msg),
    };

    if let Ok(mut guard) = cb.result.lock() {
        if guard.is_none() {
            *guard = Some(outcome);
            cb.done.notify_one();
        }
    }
    response_html
}

pub async fn await_loopback_code(
    listener: TcpListener,
    expected_state: String,
    cancel_rx: oneshot::Receiver<()>,
    timeout: Duration,
) -> Result<String, String> {
    let result = Arc::new(Mutex::new(None::<Result<String, String>>));
    let done = Arc::new(Notify::new());
    let cb_state = CallbackState {
        expected_state,
        result: result.clone(),
        done: done.clone(),
    };
    let router = Router::new()
        .route("/oauth/callback", get(handle_oauth_callback))
        .with_state(cb_state);

    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        let _ = shutdown_rx.await;
    });
    let server_task = tokio::spawn(async move {
        let _ = server.await;
    });

    let wait_res = tokio::select! {
        _ = done.notified() => {
            result
                .lock()
                .ok()
                .and_then(|mut g| g.take())
                .unwrap_or_else(|| Err("OAuth callback ended unexpectedly.".to_string()))
        }
        _ = cancel_rx => Err("Browser sign-in was cancelled.".to_string()),
        _ = tokio::time::sleep(timeout) => Err("Browser sign-in timed out. Please try again.".to_string()),
    };

    let _ = shutdown_tx.send(());
    let _ = tokio::time::timeout(Duration::from_millis(500), server_task).await;
    wait_res
}

fn parse_token_response(status: reqwest::StatusCode, text: &str) -> Result<OAuthTokens, String> {
    let json: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("Invalid JSON from Google token endpoint (HTTP {status}): {e}"))?;
    if !status.is_success() {
        let msg = json
            .get("error_description")
            .or_else(|| json.get("error"))
            .and_then(|v| v.as_str())
            .unwrap_or("OAuth token request failed");
        return Err(format!("Google OAuth error (HTTP {}): {msg}", status.as_u16()));
    }
    let access_token = json
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Google token response did not contain access_token.".to_string())?;
    let refresh_token = json
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty());
    let expires_in = json.get("expires_in").and_then(|v| v.as_i64());
    Ok(OAuthTokens {
        access_token,
        refresh_token,
        expires_in,
    })
}

pub async fn exchange_code_for_tokens(
    http: &reqwest::Client,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<OAuthTokens, String> {
    let body = {
        let mut ser = form_urlencoded::Serializer::new(String::new());
        ser.append_pair("grant_type", "authorization_code")
            .append_pair("code", code)
            .append_pair("client_id", client_id)
            .append_pair("code_verifier", code_verifier)
            .append_pair("redirect_uri", redirect_uri);
        if let Some(sec) = client_secret.map(str::trim).filter(|s| !s.is_empty()) {
            ser.append_pair("client_secret", sec);
        }
        ser.finish()
    };

    let resp = http
        .post(GOOGLE_TOKEN_ENDPOINT)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Network error exchanging OAuth code: {e}"))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading Google token response: {e}"))?;
    parse_token_response(status, &text)
}

pub async fn refresh_access_token(
    http: &reqwest::Client,
    client_id: &str,
    client_secret: Option<&str>,
    refresh_token: &str,
) -> Result<OAuthTokens, String> {
    let body = {
        let mut ser = form_urlencoded::Serializer::new(String::new());
        ser.append_pair("grant_type", "refresh_token")
            .append_pair("refresh_token", refresh_token)
            .append_pair("client_id", client_id);
        if let Some(sec) = client_secret.map(str::trim).filter(|s| !s.is_empty()) {
            ser.append_pair("client_secret", sec);
        }
        ser.finish()
    };

    let resp = http
        .post(GOOGLE_TOKEN_ENDPOINT)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Network error refreshing Google OAuth token: {e}"))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading Google refresh response: {e}"))?;
    parse_token_response(status, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_rfc7636_pkce_pair() {
        let (verifier, challenge) = generate_pkce_pair().unwrap();
        assert_eq!(verifier.len(), 43);
        assert!(verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        let expected = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        assert_eq!(challenge, expected);
    }

    #[test]
    fn builds_google_authorize_url_with_required_params() {
        let url_str = build_google_authorize_url(
            "123.apps.googleusercontent.com",
            "http://127.0.0.1:49152/oauth/callback",
            "abc_challenge",
            "xyz_state",
        );
        let parsed = Url::parse(&url_str).unwrap();
        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("accounts.google.com"));
        let pairs: std::collections::HashMap<_, _> = parsed.query_pairs().into_owned().collect();
        assert_eq!(pairs.get("client_id").map(String::as_str), Some("123.apps.googleusercontent.com"));
        assert_eq!(pairs.get("redirect_uri").map(String::as_str), Some("http://127.0.0.1:49152/oauth/callback"));
        assert_eq!(pairs.get("code_challenge").map(String::as_str), Some("abc_challenge"));
        assert_eq!(pairs.get("code_challenge_method").map(String::as_str), Some("S256"));
        assert_eq!(pairs.get("state").map(String::as_str), Some("xyz_state"));
        assert_eq!(pairs.get("access_type").map(String::as_str), Some("offline"));
        assert_eq!(pairs.get("prompt").map(String::as_str), Some("select_account consent"));
    }

    #[tokio::test]
    async fn loopback_rejects_bad_state_and_accepts_matching_code() {
        let (listener, redirect_uri) = bind_loopback_callback().await.unwrap();
        let (_cancel_tx, cancel_rx) = oneshot::channel();
        let expected = "expected_state_token".to_string();
        let waiter = tokio::spawn(await_loopback_code(
            listener,
            expected.clone(),
            cancel_rx,
            Duration::from_secs(5),
        ));

        let client = reqwest::Client::new();
        let bad = client
            .get(format!("{redirect_uri}?state=wrong&code=bad_code"))
            .send()
            .await
            .unwrap();
        assert!(bad.status().is_success());
        assert!(bad.text().await.unwrap().contains("Invalid sign-in state"));

        let good = client
            .get(format!("{redirect_uri}?state={expected}&code=good_code_123"))
            .send()
            .await
            .unwrap();
        assert!(good.status().is_success());
        assert!(good.text().await.unwrap().contains("Connected to TerminusM"));

        let received = waiter.await.unwrap().unwrap();
        assert_eq!(received, "good_code_123");
    }
}
