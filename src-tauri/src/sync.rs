use crate::audio::{
    compute_bytes_sha256, compute_file_sha256, ensure_wav_ai_act_metadata,
    extract_wav_peaks_hex, DEFAULT_WAVEFORM_PEAK_BINS,
};
use crate::db::{StatusChangeEvent, StudioDb, UploadQueueRecord};
use crate::media::{check_media_tools, transcode_for_library_upload};
use crate::providers::security::{is_localhost_host, validate_path_segment, validate_same_origin_url};
use crate::secrets::{
    delete_secret, get_secret, set_secret, ACCOUNT_ACCESS_TOKEN_KEY, ACCOUNT_DEVICE_ID_KEY,
    ACCOUNT_REFRESH_TOKEN_KEY,
};
use base64::Engine;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PkceStartInfo {
    pub auth_url: String,
    pub redirect_uri: String,
    pub code_verifier: String,
    pub code_challenge: String,
    pub state: String,
    pub loopback_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishAttestations {
    pub attest_ai_generated: bool,
    pub attest_no_third_party_copyright: bool,
    pub attest_license_grant: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishResult {
    pub track_id: String,
    pub review_status: String,
    pub visibility: String,
    pub contributor_trust: Value,
    #[serde(default = "default_true")]
    pub status_verified: bool,
}

pub fn validate_browser_url(raw: &str) -> Result<url::Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(|c| c.is_control() || matches!(c, '"' | '\'' | '`'))
    {
        return Err("Refusing to open URL containing disallowed characters.".to_string());
    }
    let parsed = url::Url::parse(trimmed).map_err(|e| format!("Invalid URL: {e}"))?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Refusing to open URL containing embedded credentials.".to_string());
    }
    let allowed = match parsed.scheme() {
        "https" => true,
        "http" => parsed.host_str().map(is_localhost_host).unwrap_or(false),
        _ => false,
    };
    if !allowed {
        return Err("Refusing to open disallowed URL scheme.".to_string());
    }
    Ok(parsed)
}

pub fn open_system_browser(url: &str) -> Result<(), String> {
    let parsed = validate_browser_url(url)?;
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(parsed.as_str()).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("rundll32.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["url.dll,FileProtocolHandler", parsed.as_str()])
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        Command::new("xdg-open").arg(parsed.as_str()).spawn().map_err(|e| e.to_string())?;
        return Ok(());
    }
}

pub fn default_device_name() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    format!("LocalioSound Studio ({os})")
}

pub fn build_pkce_auth_url(
    cloud_url: &str,
    lang: &str,
    challenge: &str,
    redirect_uri: &str,
    state: &str,
) -> String {
    let account_path = if lang.eq_ignore_ascii_case("cs") {
        "/cs/ucet/"
    } else {
        "/account/"
    };
    format!(
        "{}{}?desktop_pkce=1&code_challenge={}&code_challenge_method=S256&redirect_uri={}&state={}",
        cloud_url.trim_end_matches('/'),
        account_path,
        challenge,
        url::form_urlencoded::byte_serialize(redirect_uri.as_bytes()).collect::<String>(),
        state
    )
}

#[allow(clippy::too_many_arguments)]
async fn run_pkce_loopback_listener<F>(
    listener: TcpListener,
    http: reqwest::Client,
    cloud_url: String,
    redirect_uri: String,
    verifier: String,
    expected_state: String,
    lang: String,
    on_complete: F,
) where
    F: FnOnce(bool, Option<String>) + Send + 'static,
{
    let is_cs = lang.eq_ignore_ascii_case("cs");
    let outcome = tokio::time::timeout(Duration::from_secs(300), async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return Some((false, Some("Loopback listener closed.".to_string())));
            };
            let mut buf = [0u8; 4096];
            let Ok(n) = socket.read(&mut buf).await else {
                continue;
            };
            let req_line = String::from_utf8_lossy(&buf[..n])
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            let path_part = req_line.split_whitespace().nth(1).unwrap_or("/");
            let Some(parsed) = url::Url::parse(&format!("http://127.0.0.1{path_part}")).ok() else {
                continue;
            };
            if parsed.path() != "/callback" {
                let not_found = "Not Found";
                let resp = format!(
                    "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    not_found.len(),
                    not_found
                );
                let _ = socket.write_all(resp.as_bytes()).await;
                continue;
            }
            let mut code_opt = None;
            let mut got_state = String::new();
            for (k, v) in parsed.query_pairs() {
                if k == "code" {
                    code_opt = Some(v.to_string());
                } else if k == "state" {
                    got_state = v.to_string();
                }
            }
            let (status, html, result) =
                if let Some(code) = code_opt.filter(|c| !c.is_empty() && got_state == expected_state) {
                    let exchange = exchange_pkce_code(
                        &http,
                        &cloud_url,
                        &code,
                        &verifier,
                        &redirect_uri,
                        &default_device_name(),
                    )
                    .await;
                    match exchange {
                        Ok(_) => (
                            "200 OK",
                            if is_cs {
                                "<!doctype html><html><body style='background:#090A0D;color:#fff;font-family:sans-serif;text-align:center;padding:80px'><h2>Přihlášení dokončeno ✓</h2><p>Můžete zavřít tuto kartu a vrátit se do LocalioSound Studio.</p><script>setTimeout(function(){window.close();},900);</script></body></html>"
                            } else {
                                "<!doctype html><html><body style='background:#090A0D;color:#fff;font-family:sans-serif;text-align:center;padding:80px'><h2>Sign-in complete ✓</h2><p>You can close this tab and return to LocalioSound Studio.</p><script>setTimeout(function(){window.close();},900);</script></body></html>"
                            },
                            (true, None),
                        ),
                        Err(err) => (
                            "200 OK",
                            if is_cs {
                                "<!doctype html><html><body style='background:#090A0D;color:#fff;font-family:sans-serif;text-align:center;padding:80px'><h2>Výměna kódu selhala</h2><p>Zkopírujte kód ručně do aplikace.</p></body></html>"
                            } else {
                                "<!doctype html><html><body style='background:#090A0D;color:#fff;font-family:sans-serif;text-align:center;padding:80px'><h2>Code exchange failed</h2><p>Copy the code manually into the app.</p></body></html>"
                            },
                            (false, Some(err)),
                        ),
                    }
                } else {
                    (
                        "400 Bad Request",
                        if is_cs {
                            "<!doctype html><html><body style='background:#090A0D;color:#fff;font-family:sans-serif;text-align:center;padding:80px'><h2>Neplatný callback</h2></body></html>"
                        } else {
                            "<!doctype html><html><body style='background:#090A0D;color:#fff;font-family:sans-serif;text-align:center;padding:80px'><h2>Invalid callback</h2></body></html>"
                        },
                        (false, Some("Invalid callback state".to_string())),
                    )
                };
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = socket.write_all(resp.as_bytes()).await;
            return Some(result);
        }
    })
    .await;

    match outcome {
        Ok(Some((ok, err))) => on_complete(ok, err),
        Ok(None) => on_complete(false, Some("Loopback listener ended.".to_string())),
        Err(_) => on_complete(false, Some("Sign-in timed out after 5 minutes.".to_string())),
    }
}

pub async fn begin_pkce_auth_loopback<F>(
    http: reqwest::Client,
    cloud_url: String,
    lang: String,
    on_complete: F,
) -> PkceStartInfo
where
    F: FnOnce(bool, Option<String>) + Send + 'static,
{
    let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hasher.finalize());
    let state = Uuid::new_v4().simple().to_string();

    let (redirect_uri, loopback_active) = match TcpListener::bind("127.0.0.1:0").await {
        Ok(listener) => {
            let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
            if port >= 1024 {
                let uri = format!("http://127.0.0.1:{port}/callback");
                tokio::spawn(run_pkce_loopback_listener(
                    listener,
                    http,
                    cloud_url.clone(),
                    uri.clone(),
                    verifier.clone(),
                    state.clone(),
                    lang.clone(),
                    on_complete,
                ));
                (uri, true)
            } else {
                ("localiosound://auth/callback".to_string(), false)
            }
        }
        Err(_) => ("localiosound://auth/callback".to_string(), false),
    };

    let auth_url = build_pkce_auth_url(&cloud_url, &lang, &challenge, &redirect_uri, &state);
    let _ = open_system_browser(&auth_url);

    PkceStartInfo {
        auth_url,
        redirect_uri,
        code_verifier: verifier,
        code_challenge: challenge,
        state,
        loopback_active,
    }
}

pub async fn exchange_pkce_code(
    http: &reqwest::Client,
    cloud_url: &str,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
    device_name: &str,
) -> Result<Value, String> {
    let url = format!("{}/api/v1/desktop/auth/exchange", cloud_url.trim_end_matches('/'));
    let resp = http
        .post(url)
        .json(&json!({
            "grant_type": "authorization_code",
            "code": code.trim(),
            "code_verifier": code_verifier.trim(),
            "redirect_uri": redirect_uri.trim(),
            "device_name": device_name.trim(),
        }))
        .send()
        .await
        .map_err(|e| format!("Chyba při výměně PKCE kódu: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Přihlášení selhalo: {body}"));
    }
    let data: Value = resp.json().await.map_err(|e| e.to_string())?;
    if let Some(access) = data["access_token"].as_str() {
        set_secret(ACCOUNT_ACCESS_TOKEN_KEY, access)?;
    }
    if let Some(refresh) = data["refresh_token"].as_str() {
        set_secret(ACCOUNT_REFRESH_TOKEN_KEY, refresh)?;
    }
    if let Some(dev_id) = data["device_id"].as_str() {
        set_secret(ACCOUNT_DEVICE_ID_KEY, dev_id)?;
    }
    Ok(json!({ "connected": true, "device_id": data["device_id"] }))
}

pub async fn refresh_desktop_session(http: &reqwest::Client, cloud_url: &str) -> Result<String, String> {
    let refresh = get_secret(ACCOUNT_REFRESH_TOKEN_KEY)?
        .ok_or_else(|| "Nejste přihlášen k LocalioSound účtu.".to_string())?;
    let url = format!("{}/api/v1/desktop/auth/exchange", cloud_url.trim_end_matches('/'));
    let resp = http
        .post(url)
        .json(&json!({ "grant_type": "refresh_token", "refresh_token": refresh }))
        .send()
        .await
        .map_err(|e| format!("Obnova tokenu selhala: {e}"))?;
    if !resp.status().is_success() {
        return Err("Platnost přihlášení vypršela. Přihlaste se prosím znovu.".to_string());
    }
    let data: Value = resp.json().await.map_err(|e| e.to_string())?;
    let access = data["access_token"].as_str().ok_or("Missing access_token")?.to_string();
    set_secret(ACCOUNT_ACCESS_TOKEN_KEY, &access)?;
    if let Some(new_refresh) = data["refresh_token"].as_str() {
        set_secret(ACCOUNT_REFRESH_TOKEN_KEY, new_refresh)?;
    }
    Ok(access)
}

pub async fn get_valid_access_token(http: &reqwest::Client, cloud_url: &str) -> Result<String, String> {
    if let Ok(Some(token)) = get_secret(ACCOUNT_ACCESS_TOKEN_KEY) {
        return Ok(token);
    }
    refresh_desktop_session(http, cloud_url).await
}

/// Sends an authenticated request and automatically rotates + retries once on HTTP 401.
pub async fn authed_send<F>(
    http: &reqwest::Client,
    cloud_url: &str,
    build: F,
) -> Result<reqwest::Response, String>
where
    F: Fn(&str) -> reqwest::RequestBuilder,
{
    let token = get_valid_access_token(http, cloud_url).await?;
    let resp = build(&token).send().await.map_err(|e| e.to_string())?;
    if resp.status().as_u16() == 401 {
        let new_token = refresh_desktop_session(http, cloud_url).await?;
        return build(&new_token).send().await.map_err(|e| e.to_string());
    }
    Ok(resp)
}

pub async fn logout_desktop_account(http: &reqwest::Client, cloud_url: &str) -> Result<(), String> {
    if let Ok(Some(device_id)) = get_secret(ACCOUNT_DEVICE_ID_KEY) {
        if !device_id.trim().is_empty() {
            let _ = revoke_desktop_device(http, cloud_url, &device_id).await;
        }
    }
    delete_secret(ACCOUNT_ACCESS_TOKEN_KEY)?;
    delete_secret(ACCOUNT_REFRESH_TOKEN_KEY)?;
    delete_secret(ACCOUNT_DEVICE_ID_KEY)?;
    Ok(())
}

pub async fn fetch_account_me(http: &reqwest::Client, cloud_url: &str) -> Result<Value, String> {
    let url = format!("{}/api/v1/desktop/me", cloud_url.trim_end_matches('/'));
    let resp = authed_send(http, cloud_url, |token| http.get(&url).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn fetch_desktop_devices(http: &reqwest::Client, cloud_url: &str) -> Result<Value, String> {
    let url = format!("{}/api/v1/desktop/auth/devices", cloud_url.trim_end_matches('/'));
    let resp = authed_send(http, cloud_url, |token| http.get(&url).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("Devices HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn revoke_desktop_device(
    http: &reqwest::Client,
    cloud_url: &str,
    device_id: &str,
) -> Result<Value, String> {
    let url = format!(
        "{}/api/v1/desktop/auth/devices?id={}",
        cloud_url.trim_end_matches('/'),
        url::form_urlencoded::byte_serialize(device_id.as_bytes()).collect::<String>()
    );
    let resp = authed_send(http, cloud_url, |token| http.delete(&url).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("Revoke device HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn fetch_my_desktop_tracks(http: &reqwest::Client, cloud_url: &str) -> Result<Value, String> {
    let url = format!("{}/api/v1/desktop/library/my-tracks", cloud_url.trim_end_matches('/'));
    let resp = authed_send(http, cloud_url, |token| http.get(&url).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("My tracks HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusSyncReport {
    pub synced_track_ids: Vec<String>,
    pub failed_track_ids: Vec<String>,
    pub missing_on_server_ids: Vec<String>,
    pub changes: Vec<StatusChangeEvent>,
    pub verified_at: String,
    pub account_user_id: Option<String>,
}

pub async fn fetch_my_desktop_tracks_page(
    http: &reqwest::Client,
    cloud_url: &str,
    limit: u32,
    cursor: Option<&str>,
) -> Result<Value, String> {
    let base = cloud_url.trim_end_matches('/');
    let clamped = limit.clamp(1, 200);
    let url = if let Some(c) = cursor.filter(|s| !s.trim().is_empty()) {
        let enc: String = url::form_urlencoded::byte_serialize(c.trim().as_bytes()).collect();
        format!("{base}/api/v1/desktop/library/my-tracks?limit={clamped}&cursor={enc}")
    } else {
        format!("{base}/api/v1/desktop/library/my-tracks?limit={clamped}")
    };
    let resp = authed_send(http, cloud_url, |token| http.get(&url).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("My tracks page HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn reconcile_local_published_statuses(
    http: &reqwest::Client,
    cloud_url: &str,
    db: &Mutex<StudioDb>,
    account_user_id: Option<&str>,
) -> Result<StatusSyncReport, String> {
    let local_ids = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.list_published_track_ids()?
    };
    let verified_at = Utc::now().to_rfc3339();
    if local_ids.is_empty() {
        return Ok(StatusSyncReport {
            synced_track_ids: Vec::new(),
            failed_track_ids: Vec::new(),
            missing_on_server_ids: Vec::new(),
            changes: Vec::new(),
            verified_at,
            account_user_id: account_user_id.map(String::from),
        });
    }

    let mut synced_track_ids = Vec::new();
    let mut failed_track_ids = Vec::new();
    let mut missing_on_server_ids = Vec::new();
    let mut changes = Vec::new();

    for chunk in local_ids.chunks(80) {
        match fetch_my_desktop_tracks_by_ids(http, cloud_url, chunk).await {
            Ok(val) => {
                let mut found_in_chunk = HashSet::new();
                if let Some(items) = val["items"].as_array() {
                    let db_write_res = db
                        .lock()
                        .map_err(|_| "DB lock".to_string())
                        .and_then(|guard| {
                            guard.sync_published_statuses_from_server_items_with_account(
                                items,
                                Some(&verified_at),
                                account_user_id,
                            )
                        });
                    match db_write_res {
                        Ok(batch_changes) => {
                            changes.extend(batch_changes);
                            for item in items {
                                if let Some(id) = item["id"].as_str().filter(|s| !s.is_empty()) {
                                    found_in_chunk.insert(id.to_string());
                                    synced_track_ids.push(id.to_string());
                                }
                            }
                            for req_id in chunk {
                                if !found_in_chunk.contains(req_id) {
                                    missing_on_server_ids.push(req_id.clone());
                                }
                            }
                        }
                        Err(_) => {
                            failed_track_ids.extend(chunk.iter().cloned());
                        }
                    }
                } else {
                    for req_id in chunk {
                        missing_on_server_ids.push(req_id.clone());
                    }
                }
            }
            Err(_) => {
                failed_track_ids.extend(chunk.iter().cloned());
            }
        }
    }

    Ok(StatusSyncReport {
        synced_track_ids,
        failed_track_ids,
        missing_on_server_ids,
        changes,
        verified_at,
        account_user_id: account_user_id.map(String::from),
    })
}

pub async fn fetch_my_desktop_tracks_by_ids(
    http: &reqwest::Client,
    cloud_url: &str,
    track_ids: &[String],
) -> Result<Value, String> {
    let mut seen = HashSet::new();
    let unique_ids: Vec<String> = track_ids
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && seen.insert(s.clone()))
        .collect();
    if unique_ids.is_empty() {
        return Ok(json!({ "items": [], "total": 0 }));
    }

    let base = cloud_url.trim_end_matches('/');
    let mut merged: Vec<Value> = Vec::new();
    for chunk in unique_ids.chunks(80) {
        let csv = chunk.join(",");
        let encoded: String = url::form_urlencoded::byte_serialize(csv.as_bytes()).collect();
        let url = format!("{base}/api/v1/desktop/library/my-tracks?ids={encoded}");
        let resp = authed_send(http, cloud_url, |token| http.get(&url).bearer_auth(token)).await?;
        if !resp.status().is_success() {
            return Err(format!("My tracks by IDs HTTP {}", resp.status().as_u16()));
        }
        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(items) = body["items"].as_array() {
            merged.extend(items.iter().cloned());
        }
    }
    let total = merged.len();
    Ok(json!({ "items": merged, "total": total }))
}

pub async fn download_authenticated_audio_to_temp(
    http: &reqwest::Client,
    cloud_url: &str,
    media_dir: &Path,
    cache_id: &str,
    audio_path: &str,
) -> Result<String, String> {
    let url = validate_same_origin_url(cloud_url, audio_path)?;
    let resp = authed_send(http, cloud_url, |token| http.get(url.clone()).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("Audio download HTTP {}", resp.status().as_u16()));
    }
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("audio/wav")
        .to_ascii_lowercase();
    let ext = if ct.contains("ogg") || ct.contains("opus") {
        "ogg"
    } else if ct.contains("flac") {
        "flac"
    } else if ct.contains("mp4") || ct.contains("m4a") {
        "m4a"
    } else {
        "wav"
    };
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    let cache_dir = media_dir.join("cache");
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Cannot create cache dir: {e}"))?;
    let safe_id: String = cache_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let out_path = cache_dir.join(format!("{safe_id}.{ext}"));
    fs::write(&out_path, &bytes).map_err(|e| format!("Cannot write cached audio: {e}"))?;
    Ok(out_path.to_string_lossy().to_string())
}

pub fn reconcile_completed_from_my_tracks_value(
    db: &Mutex<StudioDb>,
    take_id: &str,
    cut_id: Option<&str>,
    existing_tid: &str,
    val: &Value,
) -> Option<(String, String)> {
    let items = val["items"].as_array()?;
    let guard = db.lock().ok()?;
    let _ = guard.sync_published_statuses_from_server_items(items);
    let matched = items.iter().find(|item| item["id"].as_str() == Some(existing_tid))?;
    let (eff_review, eff_vis) = if matched["rights_status"].as_str() == Some("revoked") {
        ("revoked".to_string(), "project_private".to_string())
    } else {
        let rev = matched["review_status"].as_str().unwrap_or("pending_review").to_string();
        let vis = matched["visibility"]
            .as_str()
            .unwrap_or(if rev == "approved" {
                "social_library"
            } else {
                "project_private"
            })
            .to_string();
        (rev, vis)
    };
    if let Some(cid) = cut_id {
        let _ = guard.mark_cut_published(cid, existing_tid, &eff_review, &eff_vis);
    } else {
        let _ = guard.mark_take_published(take_id, existing_tid, &eff_review, &eff_vis);
    }
    Some((eff_review, eff_vis))
}

pub fn is_public_upload_blocked(provider_origin: &str, model_revision: &str) -> bool {
    let origin = provider_origin.trim().to_ascii_lowercase();
    let rev = model_revision.trim().to_ascii_lowercase();
    origin.starts_with("demo:")
        || origin.starts_with("private:")
        || origin.starts_with("dsp:")
        || origin.starts_with("import:")
        || origin.starts_with("voice:")
        || rev.ends_with("-demo")
        || rev.contains("+dsp-synth")
}

pub struct PublishParams<'a> {
    pub account_id: &'a str,
    pub media_dir: &'a Path,
    pub take_id: &'a str,
    pub cut_id: Option<&'a str>,
    pub target_visibility: &'a str,
    pub attestations: &'a PublishAttestations,
    pub expected_source_sha256: Option<&'a str>,
    pub retry_queue_id: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StagedUploadMeta {
    original_source_sha256: String,
    audio_format: String,
    has_preview: bool,
}

pub(crate) fn check_public_eligibility_chain(db: &StudioDb, take: &crate::db::TakeRecord) -> Result<(), String> {
    let mut pending = vec![take.clone()];
    let mut checked = HashSet::new();
    while let Some(cur) = pending.pop() {
        if !checked.insert(cur.id.clone()) {
            continue;
        }
        if cur.source_origin_kind == "imported"
            || is_public_upload_blocked(&cur.provider_origin, &cur.model_revision)
            || (cur.take_role == "mix" && cur.mix_sources.is_empty())
        {
            return Err(
                "Demo, DSP-synthesized, or private-only tracks cannot be submitted to the public Social Library."
                    .to_string(),
            );
        }
        match db.get_provider(&cur.provider_id)? {
            Some(p) if p.distribution_rights != "eligible_for_public_library" => {
                return Err(
                    "This track originates from a private-library-only provider and cannot be submitted publicly."
                        .to_string(),
                );
            }
            None if cur.provider_origin != "localiosound-cloud" => {
                return Err(
                    "The original provider for this track is missing; public submission is blocked."
                        .to_string(),
                );
            }
            _ => {}
        }
        // A mix is a graph, not a single parent chain. Recheck current provider
        // rights as well as restrictions captured when each channel was rendered.
        for source in &cur.mix_sources {
            if !source.public_eligible || is_public_upload_blocked(&source.provider_origin, "") {
                return Err("A mixer source is restricted to private use.".into());
            }
            let input = source.take_id.as_deref().ok_or("Missing mixer source.")?;
            if !checked.contains(input) {
                let t = db.get_take(input)?.ok_or("Missing mixer source.")?;
                if t.session_id != cur.session_id || t.provider_origin != source.provider_origin {
                    return Err("Mixer source provenance has changed.".into());
                }
                pending.push(t);
            }
        }
        if let Some(pid) = cur.parent_take_id {
            if !checked.contains(&pid) {
                pending.push(db.get_take(&pid)?.ok_or("The original track is missing.")?);
            }
        }
    }
    Ok(())
}

struct UploadSession<'a> {
    http: &'a reqwest::Client,
    cloud_url: &'a str,
    account_id: &'a str,
    token: String,
}

impl UploadSession<'_> {
    // Bind the entire operation to the exact bearer checked by /me. Token
    // rotation must repeat that check before sending any data or consent.
    async fn verify(&mut self, allow_refresh: bool) -> Result<(), String> {
        let url = format!("{}/api/v1/desktop/me", self.cloud_url.trim_end_matches('/'));
        let mut resp = self.http.get(&url).bearer_auth(&self.token).send().await.map_err(|e| e.to_string())?;
        if allow_refresh && resp.status().as_u16() == 401 {
            self.token = refresh_desktop_session(self.http, self.cloud_url).await?;
            resp = self.http.get(&url).bearer_auth(&self.token).send().await.map_err(|e| e.to_string())?;
        }
        let me: Value = resp.error_for_status().map_err(|e| e.to_string())?
            .json().await.map_err(|e| e.to_string())?;
        if self.account_id.trim().is_empty() || me["user"]["id"].as_str() != Some(self.account_id) {
            return Err("Upload account changed. Please confirm rights again in the Inspector.".into());
        }
        Ok(())
    }

    async fn fetch_track(&mut self, id: &str) -> Result<Value, String> {
        let http = self.http;
        let url = format!("{}/api/v1/desktop/library/my-tracks", self.cloud_url.trim_end_matches('/'));
        self.send(|token| http.get(&url).query(&[("ids", id)]).bearer_auth(token)).await?
            .error_for_status().map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())
    }

    async fn send(&mut self, build: impl Fn(&str) -> reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
        let resp = build(&self.token).send().await.map_err(|e| e.to_string())?;
        if resp.status().as_u16() == 401 {
            self.token = refresh_desktop_session(self.http, self.cloud_url).await?;
            self.verify(false).await?;
            return build(&self.token).send().await.map_err(|e| e.to_string());
        }
        Ok(resp)
    }
}

fn upload_idempotency_key(account_id: &str, target: &str, visibility: &str, sha: &str) -> String {
    let payload = json!([account_id, target, visibility, sha]).to_string();
    format!("desk_{}", compute_bytes_sha256(payload.as_bytes()))
}

fn upload_stage_key(owner: Option<&str>, target: &str, visibility: &str, sha: &str) -> String {
    let legacy = format!("{target}_{visibility}_{}", &sha[..16]);
    match owner {
        Some(account_id) => format!("{legacy}_{}", &compute_bytes_sha256(account_id.as_bytes())[..16]),
        None => legacy,
    }
}

pub async fn publish_to_library(
    http: &reqwest::Client,
    cloud_url: &str,
    db: &Mutex<StudioDb>,
    params: PublishParams<'_>,
) -> Result<PublishResult, String> {
    publish_with_token(http, cloud_url, db, params, get_valid_access_token(http, cloud_url)).await
}

async fn publish_with_token(
    http: &reqwest::Client,
    cloud_url: &str,
    db: &Mutex<StudioDb>,
    params: PublishParams<'_>,
    token: impl std::future::Future<Output = Result<String, String>>,
) -> Result<PublishResult, String> {
    let PublishParams {
        account_id,
        media_dir,
        take_id,
        cut_id,
        target_visibility,
        attestations,
        expected_source_sha256,
        retry_queue_id,
    } = params;

    let (take, cut, custom_ff, custom_fp) = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let t = guard.get_take(take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let c = match cut_id {
            Some(cid) => Some(guard.get_cut(cid)?.ok_or("Social Cut nebyl nalezen.")?),
            None => None,
        };
        // R1: Verify cut actually belongs to the specified parent take before reading any audio.
        if let Some(ref cut_rec) = c {
            if cut_rec.parent_take_id != t.id {
                return Err("Social Cut does not belong to the specified take.".to_string());
            }
        }
        // R3: Defense-in-depth rights check across provider config and parent chain.
        if target_visibility == "social_library" {
            check_public_eligibility_chain(&guard, &t)?;
        }
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, c, ff, fp)
    };

    if take.deleted_at.is_some() || cut.as_ref().is_some_and(|c| c.deleted_at.is_some()) {
        return Err("Restore this item from trash before publishing.".into());
    }
    let _session_lease = db.lock().map_err(|_| "DB lock")?.active_session_lease(&take.session_id)?;
    let (source_path, duration_sec, parent_track_id, title_en, title_cs, orig_format) = match &cut {
        Some(c) => (
            c.file_path.clone(),
            c.duration_sec,
            take.published_track_id.clone(),
            format!("{} ({})", take.title_en, c.label),
            format!("{} ({})", take.title_cs, c.label),
            "wav".to_string(),
        ),
        None => (
            take.file_path.clone().ok_or("Skladba nemá uložený audio soubor.")?,
            take.duration_sec,
            None,
            take.title_en.clone(),
            take.title_cs.clone(),
            take.audio_format.clone(),
        ),
    };

    // R2: Content-bind attestations to the exact source file BEFORE transcoding, queue updates, or network calls.
    let raw_source_sha = compute_file_sha256(Path::new(&source_path))?;
    if let Some(expected_sha) = expected_source_sha256 {
        if expected_sha != raw_source_sha {
            return Err(
                "Source audio file changed since rights were attested. Please re-confirm attestations in the Inspector."
                    .to_string(),
            );
        }
    }
    let stored_db_sha = cut
        .as_ref()
        .map(|c| c.sha256.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| take.sha256.as_deref().filter(|s| !s.is_empty()));
    if let Some(db_sha) = stored_db_sha {
        if db_sha != raw_source_sha {
            return Err(
                "Source audio file on disk changed since it was recorded. Re-import or regenerate the audio and confirm rights again."
                    .to_string(),
            );
        }
    }

    let mut session = UploadSession { http, cloud_url, account_id, token: token.await? };
    session.verify(true).await?;

    // Bonus: Compute peaksHex from original PCM/stored peaks rather than transcoded FLAC.
    let raw_peaks_hex = cut
        .as_ref()
        .map(|c| c.peaks_hex.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| take.peaks_hex.clone().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| {
            fs::read(Path::new(&source_path))
                .ok()
                .map(|raw| extract_wav_peaks_hex(&raw, DEFAULT_WAVEFORM_PEAK_BINS))
                .unwrap_or_default()
        });
    // Cloud upload init enforces peaksHex length <= 256 hex chars (128 bytes).
    let peaks_hex = if raw_peaks_hex.len() > 256 {
        let bytes_len = raw_peaks_hex.len() / 2;
        let mut out = String::with_capacity(256);
        for i in 0..128 {
            let src_idx = (i * bytes_len) / 128;
            let pos = src_idx * 2;
            if pos + 2 <= raw_peaks_hex.len() {
                out.push_str(&raw_peaks_hex[pos..pos + 2]);
            }
        }
        out
    } else {
        raw_peaks_hex
    };

    // R4: Persist transcoded master + Opus preview under deterministic staging dir so retries send identical checksums.
    let stage_key = upload_stage_key(Some(account_id), cut_id.unwrap_or(take_id), target_visibility, &raw_source_sha);
    let staging_dir = media_dir.join("upload_staging").join(&stage_key);
    let staged_master = staging_dir.join("master.bin");
    let staged_preview = staging_dir.join("preview.ogg");
    let staged_meta = staging_dir.join("meta.json");

    let cached_stage: Option<(Vec<u8>, String, Option<Vec<u8>>)> = fs::read_to_string(&staged_meta)
        .ok()
        .and_then(|s| serde_json::from_str::<StagedUploadMeta>(&s).ok())
        .filter(|m| m.original_source_sha256 == raw_source_sha)
        .and_then(|m| {
            let master_b = fs::read(&staged_master).ok()?;
            let prev_b = if m.has_preview {
                Some(fs::read(&staged_preview).ok()?)
            } else {
                None
            };
            Some((master_b, m.audio_format, prev_b))
        });

    let (bytes, audio_format, preview_bytes_opt) = if let Some(cached) = cached_stage {
        cached
    } else {
        let _ = fs::create_dir_all(&staging_dir);
        let tools = check_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
        let prepared = if let Some(ff_bin) = tools.ffmpeg_path.as_deref() {
            let out_flac = staging_dir.join("master.flac");
            let out_opus = staging_dir.join("preview.ogg");
            match transcode_for_library_upload(
                Path::new(ff_bin),
                Path::new(&source_path),
                &out_flac,
                &out_opus,
                &take.model_revision,
                cut_id.unwrap_or(take_id),
            ) {
                Ok(()) => {
                    let flac_b = fs::read(&out_flac).map_err(|e| e.to_string())?;
                    let opus_b = fs::read(&out_opus).ok();
                    let _ = fs::remove_file(&out_flac);
                    (flac_b, "flac".to_string(), opus_b)
                }
                Err(_) => {
                    let raw = fs::read(Path::new(&source_path)).map_err(|e| format!("Nelze přečíst audio: {e}"))?;
                    let buf = if orig_format == "wav" {
                        ensure_wav_ai_act_metadata(&raw, &take.model_revision, &take.id)
                    } else {
                        raw
                    };
                    (buf, orig_format, None)
                }
            }
        } else {
            let raw = fs::read(Path::new(&source_path)).map_err(|e| format!("Nelze přečíst audio soubor: {e}"))?;
            let buf = if orig_format == "wav" {
                ensure_wav_ai_act_metadata(&raw, &take.model_revision, &take.id)
            } else {
                raw
            };
            (buf, orig_format, None)
        };
        let _ = fs::write(&staged_master, &prepared.0);
        if let Some(ref pb) = prepared.2 {
            let _ = fs::write(&staged_preview, pb);
        } else {
            let _ = fs::remove_file(&staged_preview);
        }
        let meta = StagedUploadMeta {
            original_source_sha256: raw_source_sha.clone(),
            audio_format: prepared.1.clone(),
            has_preview: prepared.2.is_some(),
        };
        if let Ok(js) = serde_json::to_string(&meta) {
            let _ = fs::write(&staged_meta, js);
        }
        prepared
    };

    let sha256 = compute_bytes_sha256(&bytes);
    let preview_sha = preview_bytes_opt.as_ref().map(|b| compute_bytes_sha256(b));
    let idempotency_key = upload_idempotency_key(account_id, cut_id.unwrap_or(take_id), target_visibility, &sha256);
    let now = Utc::now().to_rfc3339();
    // Claim a retry atomically across GUI instances. All outcome paths reuse
    // this record, including its owner, source checksums and consent.
    let item = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let tx = rusqlite::Transaction::new_unchecked(&guard.conn, rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let existing = guard.get_upload_queue_by_idempotency(&idempotency_key)?;
        if let Some(retry_id) = retry_queue_id {
            if existing.as_ref().map(|ex| ex.id.as_str()) != Some(retry_id) {
                return Err("Upload changed. Please confirm rights again in the Inspector.".into());
            }
        }
        if let Some(ref ex) = existing {
            if ex.account_id.as_deref() != Some(account_id) {
                return Err("Upload owner changed. Please confirm rights again in the Inspector.".into());
            }
            if ex.status == "uploading" {
                return Err("This upload is already running.".into());
            }
        }
        let entry = if let Some(done) = existing.as_ref().filter(|ex| ex.status == "completed" && ex.track_id.is_some()) {
            done.clone()
        } else {
            let item = UploadQueueRecord {
                account_id: Some(account_id.to_string()),
                id: existing.as_ref().map(|ex| ex.id.clone()).unwrap_or_else(|| format!("uq_{}", Uuid::new_v4())),
                take_id: take_id.to_string(),
                cut_id: cut_id.map(String::from),
                target_visibility: target_visibility.to_string(),
                idempotency_key: idempotency_key.clone(),
                status: "uploading".to_string(),
                error_message: None,
                upload_id: None,
                track_id: None,
                attempts: existing.as_ref().map_or(1, |ex| ex.attempts + 1),
                attest_ai_generated: Some(attestations.attest_ai_generated),
                attest_no_third_party_copyright: Some(attestations.attest_no_third_party_copyright),
                attest_license_grant: Some(attestations.attest_license_grant),
                source_sha256: Some(sha256.clone()),
                original_source_sha256: Some(raw_source_sha),
                created_at: existing.map_or_else(|| now.clone(), |ex| ex.created_at),
                updated_at: now,
            };
            guard.upsert_upload_queue(&item)?;
            item
        };
        tx.commit().map_err(|e| e.to_string())?;
        entry
    };

    if let Some(track_id) = item.track_id.as_deref() {
        let _ = fs::remove_dir_all(&staging_dir);
        if let Ok(val) = session.fetch_track(track_id).await {
            if let Some((review_status, visibility)) =
                reconcile_completed_from_my_tracks_value(db, take_id, cut_id, track_id, &val)
            {
                return Ok(PublishResult {
                    track_id: track_id.to_string(), review_status, visibility,
                    contributor_trust: Value::Null, status_verified: true,
                });
            }
        }
        // The same local take can also have been published by another user.
        // Never substitute that track's cached review for this owner's upload.
        let (review, visibility) = match &cut {
            Some(c) if c.published_track_id.as_deref() == Some(track_id) =>
                (c.review_status.clone(), c.published_visibility.clone()),
            None if take.published_track_id.as_deref() == Some(track_id) =>
                (take.review_status.clone(), take.published_visibility.clone()),
            _ => (None, None),
        };
        let review_status = review.unwrap_or_else(|| {
            if target_visibility == "social_library" { "pending_review".into() } else { "approved".into() }
        });
        let visibility = visibility.unwrap_or_else(|| {
            if review_status == "approved" { target_visibility.into() } else { "project_private".into() }
        });
        return Ok(PublishResult {
            track_id: track_id.to_string(), review_status, visibility,
            contributor_trust: Value::Null, status_verified: false,
        });
    }

    let record_failure = |err_msg: &str, upload_id: Option<String>| {
        if let Ok(guard) = db.lock() {
            let _ = guard.upsert_upload_queue(&UploadQueueRecord {
                status: "failed".to_string(),
                error_message: Some(err_msg.to_string()),
                upload_id,
                updated_at: Utc::now().to_rfc3339(),
                ..item.clone()
            });
        }
    };
    let record_success = |track: &str, review: &str, visibility: &str, upload_id: Option<String>| -> Result<(), String> {
        let guard = db.lock().map_err(|_| "DB lock")?;
        let tx = guard.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        if let Some(cid) = cut_id {
            guard.mark_cut_published(cid, track, review, visibility)?;
        } else {
            guard.mark_take_published(take_id, track, review, visibility)?;
        }
        guard.upsert_upload_queue(&UploadQueueRecord {
            status: "completed".to_string(),
            track_id: Some(track.to_string()),
            upload_id,
            updated_at: Utc::now().to_rfc3339(),
            ..item.clone()
        })?;
        tx.commit().map_err(|e| e.to_string())
    };

    let base = cloud_url.trim_end_matches('/');
    let init_payload = json!({
        "titleEn": title_en,
        "titleCs": title_cs,
        "genre": take.genre,
        "mood": take.mood,
        "tags": take.tags,
        "bpm": take.bpm,
        "durationSec": duration_sec,
        "vocalMode": take.vocal_mode,
        "vocalLanguage": take.vocal_language,
        "voiceoverSafe": take.voiceover_safe,
        "parentTrackId": parent_track_id,
        "revisionOfTrackId": if cut.is_none() { take.revision_of_track_id.clone() } else { None },
        "providerOrigin": take.provider_origin,
        "modelRevision": take.model_revision,
        "audioFormat": audio_format,
        "masterSha256": sha256,
        "masterBytes": bytes.len(),
        "previewSha256": preview_sha,
        "previewBytes": preview_bytes_opt.as_ref().map(|b| b.len()),
        "peaksHex": peaks_hex,
        "targetVisibility": target_visibility,
        "attestAiGenerated": attestations.attest_ai_generated,
        "attestNoThirdPartyCopyright": attestations.attest_no_third_party_copyright,
        "attestLicenseGrant": attestations.attest_license_grant,
    });

    let init_resp = match session.send(|token| {
        http.post(format!("{base}/api/v1/desktop/uploads/init"))
            .bearer_auth(token)
            .header("Idempotency-Key", &idempotency_key)
            .json(&init_payload)
    })
    .await
    {
        Ok(r) => r,
        Err(e) => {
            record_failure(&e, None);
            return Err(e);
        }
    };

    if !init_resp.status().is_success() {
        let status_code = init_resp.status().as_u16();
        let err_txt = init_resp.text().await.unwrap_or_default();
        // R4: Recover gracefully if server already committed this exact idempotent session.
        if status_code == 409 {
            if let Ok(v) = serde_json::from_str::<Value>(&err_txt) {
                if v["error"].as_str() == Some("already_committed") {
                    if let Some(tid) = v["trackId"].as_str().filter(|s| !s.is_empty()) {
                        let rev_status = v["reviewStatus"].as_str().unwrap_or("approved").to_string();
                        let vis = v["visibility"].as_str().unwrap_or(target_visibility).to_string();
                        record_success(tid, &rev_status, &vis, None)?;
                        let _ = fs::remove_dir_all(&staging_dir);
                        return Ok(PublishResult {
                            track_id: tid.to_string(),
                            review_status: rev_status,
                            visibility: vis,
                            contributor_trust: Value::Null,
                            status_verified: true,
                        });
                    }
                }
            }
        }
        let msg = format!("Upload init rejected: {err_txt}");
        record_failure(&msg, None);
        return Err(msg);
    }

    let init_data: Value = match init_resp.json().await {
        Ok(v) => v,
        Err(e) => {
            let msg = format!("Invalid upload init JSON: {e}");
            record_failure(&msg, None);
            return Err(msg);
        }
    };
    if init_data["promoted"].as_bool() == Some(true) {
        let track_id = init_data["track"]["id"]
            .as_str()
            .or_else(|| init_data["trackId"].as_str())
            .unwrap_or("")
            .to_string();
        if track_id.is_empty() {
            let msg = "Promoted track response is missing trackId.".to_string();
            record_failure(&msg, None);
            return Err(msg);
        }
        let review_status = init_data["review_status"]
            .as_str()
            .or_else(|| init_data["reviewStatus"].as_str())
            .unwrap_or("pending_review")
            .to_string();
        let visibility = init_data["track"]["visibility"]
            .as_str()
            .or_else(|| init_data["visibility"].as_str())
            .unwrap_or(if review_status == "approved" {
                target_visibility
            } else {
                "project_private"
            })
            .to_string();
        record_success(&track_id, &review_status, &visibility, None)?;
        let _ = fs::remove_dir_all(&staging_dir);
        return Ok(PublishResult {
            track_id,
            review_status,
            visibility,
            contributor_trust: init_data["contributorTrust"].clone(),
            status_verified: true,
        });
    }
    let Some(upload_id) = init_data["uploadId"].as_str().map(|s| s.to_string()) else {
        record_failure("Missing uploadId", None);
        return Err("Missing uploadId".to_string());
    };
    let Some(master_url) = init_data["masterUploadUrl"].as_str() else {
        record_failure("Missing masterUploadUrl", Some(upload_id));
        return Err("Missing masterUploadUrl".to_string());
    };
    let mime = if audio_format == "flac" { "audio/flac" } else { "audio/wav" };

    let bin_resp = match session.send(|token| {
        http.put(format!("{base}{master_url}"))
            .bearer_auth(token)
            .header("Content-Type", mime)
            .header("Content-Length", bytes.len().to_string())
            .body(bytes.clone())
    })
    .await
    {
        Ok(r) => r,
        Err(e) => {
            record_failure(&e, Some(upload_id));
            return Err(e);
        }
    };
    if !bin_resp.status().is_success() {
        let err_txt = bin_resp.text().await.unwrap_or_default();
        let msg = format!("Binary upload rejected: {err_txt}");
        record_failure(&msg, Some(upload_id));
        return Err(msg);
    }

    if let (Some(preview_bytes), Some(preview_url)) = (preview_bytes_opt, init_data["previewUploadUrl"].as_str()) {
        let p_resp = match session.send(|token| {
            http.put(format!("{base}{preview_url}"))
                .bearer_auth(token)
                .header("Content-Type", "audio/ogg")
                .header("Content-Length", preview_bytes.len().to_string())
                .body(preview_bytes.clone())
        })
        .await
        {
            Ok(r) => r,
            Err(e) => {
                record_failure(&e, Some(upload_id));
                return Err(e);
            }
        };
        if !p_resp.status().is_success() {
            let err_txt = p_resp.text().await.unwrap_or_default();
            let msg = format!("Preview upload rejected: {err_txt}");
            record_failure(&msg, Some(upload_id));
            return Err(msg);
        }
    }

    let commit_resp = match session.send(|token| {
        http.post(format!("{base}/api/v1/desktop/uploads/{upload_id}/commit"))
            .bearer_auth(token)
    })
    .await
    {
        Ok(r) => r,
        Err(e) => {
            record_failure(&e, Some(upload_id));
            return Err(e);
        }
    };
    if !commit_resp.status().is_success() {
        let err_txt = commit_resp.text().await.unwrap_or_default();
        let msg = format!("Upload commit rejected: {err_txt}");
        record_failure(&msg, Some(upload_id));
        return Err(msg);
    }

    let commit_data: Value = match commit_resp.json().await {
        Ok(v) => v,
        Err(e) => {
            let msg = format!("Invalid upload commit JSON: {e}");
            record_failure(&msg, Some(upload_id));
            return Err(msg);
        }
    };
    let track_id = commit_data["track"]["id"].as_str().unwrap_or("").to_string();
    let review_status = commit_data["review_status"].as_str().unwrap_or("approved").to_string();
    let visibility = commit_data["track"]["visibility"].as_str().unwrap_or(target_visibility).to_string();

    record_success(&track_id, &review_status, &visibility, Some(upload_id))?;
    let _ = fs::remove_dir_all(&staging_dir);

    Ok(PublishResult {
        track_id,
        review_status,
        visibility,
        contributor_trust: commit_data["contributorTrust"].clone(),
        status_verified: true,
    })
}

pub fn cleanup_staging_for_targets(media_dir: &Path, target_ids: &[String]) {
    if target_ids.is_empty() {
        return;
    }
    let staging_root = media_dir.join("upload_staging");
    let Ok(entries) = fs::read_dir(&staging_root) else {
        return;
    };
    let prefixes: Vec<String> = target_ids
        .iter()
        .filter(|id| !id.is_empty())
        .map(|id| format!("{id}_"))
        .collect();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if prefixes.iter().any(|p| name.starts_with(p)) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn prune_orphaned_upload_staging(media_dir: &Path, db: &StudioDb) {
    let staging_root = media_dir.join("upload_staging");
    let Ok(entries) = fs::read_dir(&staging_root) else {
        return;
    };
    let Ok(queue) = db.list_upload_queue() else {
        return;
    };
    let mut active_exact: HashSet<String> = HashSet::new();
    let mut active_prefixes: Vec<String> = Vec::new();
    for q in queue {
        if q.status == "completed" {
            continue;
        }
        let target = q.cut_id.as_deref().unwrap_or(&q.take_id);
        if let Some(orig_sha) = q.original_source_sha256.as_deref().filter(|s| s.len() >= 16) {
            active_exact.insert(upload_stage_key(q.account_id.as_deref(), target, &q.target_visibility, orig_sha));
        } else {
            active_prefixes.push(format!("{}_{}_", target, q.target_visibility));
        }
    }
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let keep = active_exact.contains(&name) || active_prefixes.iter().any(|p| name.starts_with(p));
        if !keep {
            let _ = fs::remove_dir_all(path);
        }
    }
}

pub async fn fetch_cloud_library(
    http: &reqwest::Client,
    cloud_url: &str,
    genre: Option<&str>,
    vocal: Option<&str>,
    duration_bucket: Option<&str>,
    q: Option<&str>,
    cursor: Option<&str>,
) -> Result<Value, String> {
    let mut url = url::Url::parse(&format!("{}/api/v1/library/tracks", cloud_url.trim_end_matches('/')))
        .map_err(|e| e.to_string())?;
    {
        let mut qp = url.query_pairs_mut();
        qp.append_pair("limit", "50");
        if let Some(g) = genre.filter(|s| !s.is_empty() && *s != "all") {
            qp.append_pair("genre", g);
        }
        if let Some(v) = vocal.filter(|s| !s.is_empty() && *s != "all") {
            qp.append_pair("vocal", v);
        }
        if let Some(b) = duration_bucket.filter(|s| !s.is_empty() && *s != "all") {
            qp.append_pair("duration_bucket", b);
        }
        if let Some(query) = q.filter(|s| !s.trim().is_empty()) {
            qp.append_pair("q", query.trim());
        }
        if let Some(c) = cursor.filter(|s| !s.trim().is_empty()) {
            qp.append_pair("cursor", c.trim());
        }
    }
    let resp = http.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Cloud library HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn fetch_curator_queue(http: &reqwest::Client, cloud_url: &str) -> Result<Value, String> {
    let url = format!("{}/api/v1/desktop/curator/queue", cloud_url.trim_end_matches('/'));
    let resp = authed_send(http, cloud_url, |token| http.get(&url).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("Curator queue HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn fetch_curator_recent_tracks(
    http: &reqwest::Client,
    cloud_url: &str,
) -> Result<Value, String> {
    let url = format!("{}/api/v1/desktop/curator/tracks/recent", cloud_url.trim_end_matches('/'));
    let resp = authed_send(http, cloud_url, |token| http.get(&url).bearer_auth(token)).await?;
    if !resp.status().is_success() {
        return Err(format!("Curator recent tracks HTTP {}", resp.status().as_u16()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn submit_curator_review(
    http: &reqwest::Client,
    cloud_url: &str,
    track_id: &str,
    payload: Value,
) -> Result<Value, String> {
    let safe_id = validate_path_segment(track_id, "track_id", false)?;
    let url = format!("{}/api/v1/desktop/curator/reviews/{safe_id}", cloud_url.trim_end_matches('/'));
    let resp = authed_send(http, cloud_url, |token| {
        http.post(&url).bearer_auth(token).json(&payload)
    })
    .await?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Review failed: {body}"));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn revoke_curator_track(
    http: &reqwest::Client,
    cloud_url: &str,
    track_id: &str,
    payload: Value,
) -> Result<Value, String> {
    let safe_id = validate_path_segment(track_id, "track_id", false)?;
    let url = format!("{}/api/v1/desktop/curator/tracks/{safe_id}/revoke", cloud_url.trim_end_matches('/'));
    let resp = authed_send(http, cloud_url, |token| {
        http.post(&url).bearer_auth(token).json(&payload)
    })
    .await?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Revoke failed: {body}"));
    }
    resp.json().await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex as StdMutex};

    #[test]
    fn default_device_name_includes_os() {
        let name = default_device_name();
        assert!(name.starts_with("LocalioSound Studio ("));
        assert!(name.ends_with(')'));
        assert!(name.len() > "LocalioSound Studio ()".len());
    }

    #[test]
    fn build_pkce_auth_url_routes_by_language_and_encodes_params() {
        let cs_url = build_pkce_auth_url(
            "https://localiosound.com/",
            "cs",
            "abc_123-XYZ",
            "http://127.0.0.1:45678/callback",
            "state123",
        );
        assert!(cs_url.starts_with("https://localiosound.com/cs/ucet/?desktop_pkce=1"));
        assert!(cs_url.contains("code_challenge=abc_123-XYZ"));
        assert!(cs_url.contains("code_challenge_method=S256"));
        assert!(cs_url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A45678%2Fcallback"));
        assert!(cs_url.contains("state=state123"));

        let en_url = build_pkce_auth_url(
            "https://localiosound.com",
            "en",
            "abc_123-XYZ",
            "http://127.0.0.1:45678/callback",
            "state123",
        );
        assert!(en_url.starts_with("https://localiosound.com/account/?desktop_pkce=1"));
    }

    #[tokio::test]
    async fn loopback_ignores_favicon_and_rejects_bad_state() {
        let listener = match TcpListener::bind("127.0.0.1:0").await {
            Ok(l) => l,
            Err(_) => return, // Skip if sandbox disallows local loopback bind
        };
        let port = listener.local_addr().unwrap().port();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");
        let recorded = Arc::new(StdMutex::new(None::<(bool, Option<String>)>));
        let recorded_clone = recorded.clone();

        let task = tokio::spawn(run_pkce_loopback_listener(
            listener,
            reqwest::Client::new(),
            "https://localiosound.com".to_string(),
            redirect_uri,
            "verifier".repeat(8),
            "expected-state".to_string(),
            "cs".to_string(),
            move |ok, err| {
                *recorded_clone.lock().unwrap() = Some((ok, err));
            },
        ));

        // 1. Send /favicon.ico -> should return 404 and keep waiting
        {
            let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            s.write_all(b"GET /favicon.ico HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").await.unwrap();
            let mut resp = vec![0u8; 512];
            let n = s.read(&mut resp).await.unwrap();
            let text = String::from_utf8_lossy(&resp[..n]);
            assert!(text.starts_with("HTTP/1.1 404"));
        }

        // 2. Send /callback with wrong state -> should return 400 and report failure
        {
            let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            s.write_all(b"GET /callback?code=lsc_123&state=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                .await
                .unwrap();
            let mut resp = vec![0u8; 1024];
            let n = s.read(&mut resp).await.unwrap();
            let text = String::from_utf8_lossy(&resp[..n]);
            assert!(text.starts_with("HTTP/1.1 400"));
        }

        task.await.unwrap();
        let outcome = recorded.lock().unwrap().clone().expect("callback should have fired");
        assert!(!outcome.0);
        assert!(outcome.1.unwrap_or_default().contains("Invalid callback state"));
    }

    #[test]
    fn blocks_demo_dsp_and_private_origins_from_public_library() {
        assert!(is_public_upload_blocked("demo:local-synth", "ace-step"));
        assert!(is_public_upload_blocked("local:acestep-mps", "ace-step-1.5-demo"));
        assert!(is_public_upload_blocked("dsp:local-synth", "ace-step+dsp-synth"));
        assert!(is_public_upload_blocked("private:local:acestep-mps", "ace-step"));
        assert!(is_public_upload_blocked("import:local-file", "import-wav"));
        assert!(is_public_upload_blocked("import:mixed-source", "multitrack-mix"));
        assert!(!is_public_upload_blocked("local:acestep-mps", "ace-step-1.5-xl-turbo"));
    }

    #[tokio::test]
    async fn publish_blocks_mismatched_cut_changed_source_and_legacy_private() {
        let dir = std::env::temp_dir().join(format!("ls_sync_reg_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let db = Mutex::new(StudioDb::open_in_memory().unwrap());
        let http = reqwest::Client::new();
        let now = Utc::now().to_rfc3339();

        let wav_a = dir.join("a.wav");
        fs::write(&wav_a, b"RIFF\x24\x00\x00\x00WAVEfmt test-a").unwrap();
        let cut_a = dir.join("cut_a.wav");
        fs::write(&cut_a, b"RIFF\x24\x00\x00\x00WAVEfmt cut-a").unwrap();
        let cut_sha = compute_file_sha256(&cut_a).unwrap();

        {
            let guard = db.lock().unwrap();
            let sess = guard.create_session("S", "", Some("prov_local_acestep")).unwrap();
            let mk_take = |id: &str, prov: &str| crate::db::TakeRecord {
                id: id.to_string(),
                session_id: sess.id.clone(),
                parent_take_id: None,
                title_en: id.to_string(),
                title_cs: id.to_string(),
                prompt: "p".to_string(),
                lyrics: None,
                genre: "cinematic".to_string(),
                mood: "warm".to_string(),
                tags: vec![],
                bpm: 100,
                duration_sec: 8,
                requested_duration_sec: Some(8),
                duration_bucket: "short_15".to_string(),
                vocal_mode: "instrumental".to_string(),
                vocal_language: "en".to_string(),
                voiceover_safe: true,
                seed: 1,
                provider_id: prov.to_string(),
                provider_origin: "local:acestep-mps".to_string(),
                model_revision: "ace-step".to_string(),
                status: "ready".to_string(),
                progress_pct: 100,
                phase: "ready".to_string(),
                error_message: None,
                external_job_id: None,
                file_path: Some(wav_a.to_string_lossy().to_string()),
                audio_format: "wav".to_string(),
                file_bytes: 24,
                sha256: None,
                peaks_hex: None,
                qa_json: None,
                approved: false,
                published_track_id: None,
                review_status: None,
                published_visibility: None,
                review_note: None,
                reviewed_at: None,
                verified_at: None,
                verified_account_id: None,
                deleted_at: None,
                style_match_json: None,
                take_role: "main".to_string(),
                branch_name: None,
                user_notes: None,
                rating: None,
                color_label: None,
                revision_of_track_id: None,
                original_file_path: None,
                mix_sources: vec![],
                source_origin_kind: "generated".to_string(),
                created_at: now.clone(),
                updated_at: now.clone(),
            };
            guard.insert_take(&mk_take("take_a", "prov_local_acestep")).unwrap();
            guard.insert_take(&mk_take("take_b", "prov_local_acestep")).unwrap();
            guard.insert_cut(&crate::db::TakeCutRecord {
                id: "cut_a".to_string(),
                parent_take_id: "take_a".to_string(),
                label: "Cut A".to_string(),
                start_sec: 0.0,
                duration_sec: 5,
                duration_bucket: "short_15".to_string(),
                fade_in_sec: 0.1,
                fade_out_sec: 0.1,
                file_path: cut_a.to_string_lossy().to_string(),
                file_bytes: 24,
                sha256: cut_sha.clone(),
                peaks_hex: String::new(),
                published_track_id: None,
                review_status: None,
                published_visibility: None,
                review_note: None,
                reviewed_at: None,
                verified_at: None,
                verified_account_id: None,
                deleted_at: None,
                created_at: now.clone(),
            }).unwrap();

            // Legacy private provider with unprefixed take origin
            guard.save_provider(&crate::db::ProviderConfigRecord {
                id: "prov_legacy_priv".to_string(),
                kind: crate::providers::types::ProviderKind::LocalAcestep,
                name: "Legacy Private".to_string(),
                enabled: true,
                is_default: false,
                base_url: Some("http://127.0.0.1:8000".to_string()),
                model_id: Some("ace-step".to_string()),
                endpoint_id: None,
                distribution_rights: "private_library_only".to_string(),
                allowed_host: Some("127.0.0.1".to_string()),
                config_json: "{}".to_string(),
                capabilities: crate::providers::types::default_capabilities(&crate::providers::types::ProviderKind::LocalAcestep),
                created_at: now.clone(),
                updated_at: now.clone(),
            }).unwrap();
            guard.insert_take(&mk_take("take_legacy_priv", "prov_legacy_priv")).unwrap();
        }

        let att = PublishAttestations {
            attest_ai_generated: true,
            attest_no_third_party_copyright: true,
            attest_license_grant: true,
        };

        // R1: take_b paired with cut_a (belongs to take_a) -> rejected immediately
        let r1 = publish_to_library(
            &http,
            "http://127.0.0.1:9",
            &db,
            PublishParams {
                account_id: "account-a",
                media_dir: &dir,
                take_id: "take_b",
                cut_id: Some("cut_a"),
                target_visibility: "social_library",
                attestations: &att,
                expected_source_sha256: None,
                retry_queue_id: None,
            },
        )
        .await;
        assert!(r1.unwrap_err().contains("does not belong"));

        // R2: expected_source_sha256 mismatch -> rejected before queue/network
        let r2 = publish_to_library(
            &http,
            "http://127.0.0.1:9",
            &db,
            PublishParams {
                account_id: "account-a",
                media_dir: &dir,
                take_id: "take_a",
                cut_id: Some("cut_a"),
                target_visibility: "social_library",
                attestations: &att,
                expected_source_sha256: Some("0000000000000000000000000000000000000000000000000000000000000000"),
                retry_queue_id: None,
            },
        )
        .await;
        assert!(r2.unwrap_err().contains("changed since rights were attested"));

        // R3: unprefixed take from private_library_only provider -> blocked at runtime too
        let r3 = publish_to_library(
            &http,
            "http://127.0.0.1:9",
            &db,
            PublishParams {
                account_id: "account-a",
                media_dir: &dir,
                take_id: "take_legacy_priv",
                cut_id: None,
                target_visibility: "social_library",
                attestations: &att,
                expected_source_sha256: None,
                retry_queue_id: None,
            },
        )
        .await;
        assert!(r3.unwrap_err().contains("private-library-only"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_browser_url_rejects_shell_chars_and_bad_schemes() {
        assert!(validate_browser_url("https://localiosound.com/cs/ucet/?desktop_pkce=1&state=abc").is_ok());
        assert!(validate_browser_url("http://127.0.0.1:45678/callback").is_ok());
        assert!(validate_browser_url("http://evil.example.com").is_err());
        assert!(validate_browser_url("file:///etc/passwd").is_err());
        assert!(validate_browser_url("javascript:alert(1)").is_err());
        assert!(validate_browser_url("https://localiosound.com/\"&calc.exe").is_err());
        assert!(validate_browser_url("https://localiosound.com/\ncalc").is_err());
    }

    #[tokio::test]
    async fn publish_blocks_disk_tampering_even_without_expected_sha() {
        let dir = std::env::temp_dir().join(format!("ls_sync_tamper_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let db = Mutex::new(StudioDb::open_in_memory().unwrap());
        let http = reqwest::Client::new();
        let now = Utc::now().to_rfc3339();

        let cut_file = dir.join("cut_tamper.wav");
        fs::write(&cut_file, b"RIFF\x24\x00\x00\x00WAVEfmt original-cut-15s").unwrap();
        let orig_sha = compute_file_sha256(&cut_file).unwrap();

        {
            let guard = db.lock().unwrap();
            let sess = guard.create_session("S", "", Some("prov_local_acestep")).unwrap();
            guard.insert_take(&crate::db::TakeRecord {
                id: "take_t".to_string(),
                session_id: sess.id.clone(),
                parent_take_id: None,
                title_en: "T".to_string(),
                title_cs: "T".to_string(),
                prompt: "p".to_string(),
                lyrics: None,
                genre: "cinematic".to_string(),
                mood: "warm".to_string(),
                tags: vec![],
                bpm: 100,
                duration_sec: 15,
                requested_duration_sec: Some(15),
                duration_bucket: "short_15".to_string(),
                vocal_mode: "instrumental".to_string(),
                vocal_language: "en".to_string(),
                voiceover_safe: true,
                seed: 1,
                provider_id: "prov_local_acestep".to_string(),
                provider_origin: "local:acestep-mps".to_string(),
                model_revision: "ace-step".to_string(),
                status: "ready".to_string(),
                progress_pct: 100,
                phase: "ready".to_string(),
                error_message: None,
                external_job_id: None,
                file_path: Some(cut_file.to_string_lossy().to_string()),
                audio_format: "wav".to_string(),
                file_bytes: 32,
                sha256: Some(orig_sha.clone()),
                peaks_hex: None,
                qa_json: None,
                approved: false,
                published_track_id: None,
                review_status: None,
                published_visibility: None,
                review_note: None,
                reviewed_at: None,
                verified_at: None,
                verified_account_id: None,
                deleted_at: None,
                style_match_json: None,
                take_role: "main".to_string(),
                branch_name: None,
                user_notes: None,
                rating: None,
                color_label: None,
                revision_of_track_id: None,
                original_file_path: None,
                mix_sources: vec![],
                source_origin_kind: "generated".to_string(),
                created_at: now.clone(),
                updated_at: now.clone(),
            }).unwrap();
            guard.insert_cut(&crate::db::TakeCutRecord {
                id: "cut_t".to_string(),
                parent_take_id: "take_t".to_string(),
                label: "Cut T".to_string(),
                start_sec: 0.0,
                duration_sec: 15,
                duration_bucket: "short_15".to_string(),
                fade_in_sec: 0.1,
                fade_out_sec: 0.1,
                file_path: cut_file.to_string_lossy().to_string(),
                file_bytes: 32,
                sha256: orig_sha.clone(),
                peaks_hex: String::new(),
                published_track_id: None,
                review_status: None,
                published_visibility: None,
                review_note: None,
                reviewed_at: None,
                verified_at: None,
                verified_account_id: None,
                deleted_at: None,
                created_at: now,
            }).unwrap();
        }

        // Overwrite file on disk after recording DB checksum
        fs::write(&cut_file, b"RIFF\x24\x00\x00\x00WAVEfmt replaced-cut-8s").unwrap();

        let att = PublishAttestations {
            attest_ai_generated: true,
            attest_no_third_party_copyright: true,
            attest_license_grant: true,
        };
        // Both first and second direct IPC calls with expected_source_sha256: None must be blocked
        for _ in 0..2 {
            let err = publish_to_library(
                &http,
                "http://127.0.0.1:9",
                &db,
                PublishParams {
                    account_id: "account-a",
                    media_dir: &dir,
                    take_id: "take_t",
                    cut_id: Some("cut_t"),
                    target_visibility: "social_library",
                    attestations: &att,
                    expected_source_sha256: None,
                    retry_queue_id: None,
                },
            )
            .await
            .unwrap_err();
            assert!(err.contains("changed since it was recorded"));
        }
        assert!(db.lock().unwrap().list_upload_queue().unwrap().is_empty());
        assert!(!dir.join("upload_staging").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn staging_cleanup_and_orphan_prune_preserve_active_uploads() {
        let dir = std::env::temp_dir().join(format!("ls_sync_stage_{}", Uuid::new_v4()));
        let staging = dir.join("upload_staging");
        let cut_dir = staging.join("cut_1_social_library_0123456789abcdef");
        let take_dir = staging.join("take_1_project_private_0123456789abcdef");
        let keep_dir = staging.join("take_keep_social_library_abcdef0123456789");
        let orphan_dir = staging.join("take_orphan_social_library_1111111111111111");
        for d in [&cut_dir, &take_dir, &keep_dir, &orphan_dir] {
            fs::create_dir_all(d).unwrap();
            fs::write(d.join("master.bin"), b"audio").unwrap();
        }

        cleanup_staging_for_targets(&dir, &["cut_1".to_string(), "take_1".to_string()]);
        assert!(!cut_dir.exists());
        assert!(!take_dir.exists());
        assert!(keep_dir.exists());
        assert!(orphan_dir.exists());

        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        let sess = db.create_session("S", "", Some("prov_local_acestep")).unwrap();
        db.insert_take(&crate::db::TakeRecord {
            id: "take_keep".to_string(),
            session_id: sess.id,
            parent_take_id: None,
            title_en: "K".to_string(),
            title_cs: "K".to_string(),
            prompt: "p".to_string(),
            lyrics: None,
            genre: "cinematic".to_string(),
            mood: "warm".to_string(),
            tags: vec![],
            bpm: 100,
            duration_sec: 15,
            requested_duration_sec: Some(15),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 1,
            provider_id: "prov_local_acestep".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "ace-step".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: None,
            audio_format: "wav".to_string(),
            file_bytes: 5,
            sha256: None,
            peaks_hex: None,
            qa_json: None,
            approved: false,
            published_track_id: None,
            review_status: None,
            published_visibility: None,
            review_note: None,
            reviewed_at: None,
            verified_at: None,
            verified_account_id: None,
            deleted_at: None,
            style_match_json: None,
            take_role: "main".to_string(),
            branch_name: None,
            user_notes: None,
            rating: None,
            color_label: None,
            revision_of_track_id: None,
            original_file_path: None,
            mix_sources: vec![],
            source_origin_kind: "generated".to_string(),
            created_at: now.clone(),
            updated_at: now.clone(),
        }).unwrap();
        db.upsert_upload_queue(&UploadQueueRecord {
            account_id: None,
            id: "uq_keep".to_string(),
            take_id: "take_keep".to_string(),
            cut_id: None,
            target_visibility: "social_library".to_string(),
            idempotency_key: "ik_keep".to_string(),
            status: "failed".to_string(),
            error_message: Some("network error".to_string()),
            upload_id: None,
            track_id: None,
            attempts: 1,
            attest_ai_generated: Some(true),
            attest_no_third_party_copyright: Some(true),
            attest_license_grant: Some(true),
            source_sha256: None,
            original_source_sha256: Some("abcdef0123456789000000000000000000000000000000000000000000000000".to_string()),
            created_at: now.clone(),
            updated_at: now,
        }).unwrap();

        prune_orphaned_upload_staging(&dir, &db);
        assert!(keep_dir.exists());
        assert!(!orphan_dir.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    fn pending_upload_fixture() -> (std::path::PathBuf, Mutex<StudioDb>, String) {
        let dir = std::env::temp_dir().join(format!("ls_sync_replay_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let db = Mutex::new(StudioDb::open_in_memory().unwrap());
        let now = Utc::now().to_rfc3339();

        let raw_bytes = b"RIFF\x24\x00\x00\x00WAVEfmt pending-review-track";
        let wav_file = dir.join("pending.wav");
        fs::write(&wav_file, raw_bytes).unwrap();
        let sha = compute_file_sha256(&wav_file).unwrap();

        // Pre-populate deterministic staging dir so FFmpeg transcoding is bypassed in unit test
        let meta = StagedUploadMeta {
            original_source_sha256: sha.clone(),
            audio_format: "wav".to_string(),
            has_preview: false,
        };
        for (account, visibility) in [
            ("account-a", "social_library"),
            ("account-a", "project_private"),
            ("account-b", "project_private"),
        ] {
            let stage = dir.join("upload_staging").join(upload_stage_key(Some(account), "take_p", visibility, &sha));
            fs::create_dir_all(&stage).unwrap();
            fs::write(stage.join("master.bin"), raw_bytes).unwrap();
            fs::write(stage.join("meta.json"), serde_json::to_string(&meta).unwrap()).unwrap();
        }

        let idem = upload_idempotency_key("account-a", "take_p", "social_library", &sha);
        {
            let guard = db.lock().unwrap();
            let sess = guard.create_session("S", "", Some("prov_local_acestep")).unwrap();
            guard.insert_take(&crate::db::TakeRecord {
                id: "take_p".to_string(),
                session_id: sess.id,
                parent_take_id: None,
                title_en: "P".to_string(),
                title_cs: "P".to_string(),
                prompt: "p".to_string(),
                lyrics: None,
                genre: "cinematic".to_string(),
                mood: "warm".to_string(),
                tags: vec![],
                bpm: 100,
                duration_sec: 15,
                requested_duration_sec: Some(15),
                duration_bucket: "short_15".to_string(),
                vocal_mode: "instrumental".to_string(),
                vocal_language: "en".to_string(),
                voiceover_safe: true,
                seed: 1,
                provider_id: "prov_local_acestep".to_string(),
                provider_origin: "local:acestep-mps".to_string(),
                model_revision: "ace-step".to_string(),
                status: "ready".to_string(),
                progress_pct: 100,
                phase: "ready".to_string(),
                error_message: None,
                external_job_id: None,
                file_path: Some(wav_file.to_string_lossy().to_string()),
                audio_format: "wav".to_string(),
                file_bytes: raw_bytes.len() as i64,
                sha256: Some(sha.clone()),
                peaks_hex: None,
                qa_json: None,
                approved: false,
                published_track_id: Some("trk_pending_1".to_string()),
                review_status: Some("pending_review".to_string()),
                published_visibility: Some("project_private".to_string()),
                review_note: None,
                reviewed_at: None,
                verified_at: None,
                verified_account_id: None,
                deleted_at: None,
                style_match_json: None,
                take_role: "main".to_string(),
                branch_name: None,
                user_notes: None,
                rating: None,
                color_label: None,
                revision_of_track_id: None,
                original_file_path: None,
                mix_sources: vec![],
                source_origin_kind: "generated".to_string(),
                created_at: now.clone(),
                updated_at: now.clone(),
            }).unwrap();
            guard.upsert_upload_queue(&UploadQueueRecord {
                account_id: Some("account-a".into()),
                id: "uq_p".to_string(),
                take_id: "take_p".to_string(),
                cut_id: None,
                target_visibility: "social_library".to_string(),
                idempotency_key: idem,
                status: "completed".to_string(),
                error_message: None,
                upload_id: Some("upl_p".to_string()),
                track_id: Some("trk_pending_1".to_string()),
                attempts: 1,
                attest_ai_generated: Some(true),
                attest_no_third_party_copyright: Some(true),
                attest_license_grant: Some(true),
                source_sha256: Some(sha.clone()),
                original_source_sha256: Some(sha.clone()),
                created_at: now.clone(),
                updated_at: now,
            }).unwrap();
        }
        (dir, db, sha)
    }

    // Only the two test tokens are accepted. No OS credentials are read.
    async fn upload_test_server() -> (String, tokio::task::JoinHandle<()>, Arc<StdMutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(StdMutex::new(Vec::new()));
        let log = calls.clone();
        let server = tokio::spawn(async move {
            loop {
                let (mut client, _) = listener.accept().await.unwrap();
                let mut bytes = vec![];
                while !bytes.windows(4).any(|s| s == b"\r\n\r\n") {
                    if client.read_buf(&mut bytes).await.unwrap() == 0 { return; }
                }
                let req = String::from_utf8_lossy(&bytes).to_lowercase();
                let account = if req.contains("authorization: bearer test-a\r\n") {
                    "account-a"
                } else {
                    assert!(req.contains("authorization: bearer test-b\r\n"));
                    "account-b"
                };
                let (status, body) = if req.starts_with("get /api/v1/desktop/me ") {
                    ("200 OK", json!({"user": {"id": account}}).to_string())
                } else {
                    if req.starts_with("post ") {
                        assert!(req.starts_with("post /api/v1/desktop/uploads/init "));
                        log.lock().unwrap().push(req);
                    }
                    ("503 Service Unavailable", "{}".into())
                };
                let response = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len());
                client.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (url, server, calls)
    }

    #[tokio::test]
    async fn retry_rejects_another_account_before_post_and_fresh_consent_uses_new_key() {
        let (dir, db, sha) = pending_upload_fixture();
        let (url, server, calls) = upload_test_server().await;
        let http = reqwest::Client::new();
        let att = PublishAttestations {
            attest_ai_generated: true, attest_no_third_party_copyright: true, attest_license_grant: false,
        };
        let params = |account_id, retry_queue_id| PublishParams {
            media_dir: &dir, account_id, take_id: "take_p", cut_id: None, target_visibility: "project_private",
            attestations: &att, expected_source_sha256: Some(&sha), retry_queue_id,
        };
        let err = publish_with_token(&http, &url, &db, params("account-a", None), async { Ok("test-a".into()) })
            .await.unwrap_err();
        assert!(err.contains("Upload init rejected"), "{err}");
        let key_a = upload_idempotency_key("account-a", "take_p", "project_private", &sha);
        let item = db.lock().unwrap().get_upload_queue_by_idempotency(&key_a).unwrap().unwrap();
        assert_eq!(item.account_id.as_deref(), Some("account-a"));
        let err = publish_with_token(&http, &url, &db, params("account-a", Some(&item.id)), async { Ok("test-b".into()) })
            .await.unwrap_err();
        assert!(err.contains("account changed"), "{err}");
        assert_eq!(calls.lock().unwrap().len(), 1);
        let err = publish_with_token(&http, &url, &db, params("account-b", None), async { Ok("test-b".into()) })
            .await.unwrap_err();
        assert!(err.contains("Upload init rejected"), "{err}");
        let key_b = upload_idempotency_key("account-b", "take_p", "project_private", &sha);
        assert_ne!(key_a, key_b);
        let log = calls.lock().unwrap();
        assert_eq!(log.len(), 2);
        assert!(log[0].contains(&key_a) && log[1].contains(&key_b));
        let mut reassigned = item;
        reassigned.account_id = Some("account-b".into());
        assert!(db.lock().unwrap().upsert_upload_queue(&reassigned).is_err());
        server.abort();
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn completed_replay_returns_true_pending_review_status() {
        let (dir, db, sha) = pending_upload_fixture();
        let staging_dir = dir.join("upload_staging").join(upload_stage_key(Some("account-a"), "take_p", "social_library", &sha));
        let (url, server, calls) = upload_test_server().await;
        let res = publish_with_token(
            &reqwest::Client::new(),
            &url,
            &db,
            PublishParams {
                account_id: "account-a",
                media_dir: &dir,
                take_id: "take_p",
                cut_id: None,
                target_visibility: "social_library",
                attestations: &PublishAttestations {
                    attest_ai_generated: true,
                    attest_no_third_party_copyright: true,
                    attest_license_grant: true,
                },
                expected_source_sha256: None,
                retry_queue_id: None,
            },
            async { Ok("test-a".into()) },
        )
        .await
        .unwrap();
        server.abort();
        assert!(calls.lock().unwrap().is_empty());
        assert_eq!(res.track_id, "trk_pending_1");
        assert_eq!(res.review_status, "pending_review");
        assert_eq!(res.visibility, "project_private");
        assert!(!res.status_verified);
        assert!(!staging_dir.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_published_statuses_reconciles_takes_and_cuts_across_restart() {
        let dir = std::env::temp_dir().join(format!("ls_sync_restart_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("studio.sqlite");
        let now = Utc::now().to_rfc3339();

        {
            let db = StudioDb::open(&db_path).unwrap();
            let sess = db.create_session("Restart", "", Some("prov_local_acestep")).unwrap();
            let mk_take = |id: &str, tid: &str, rev: &str, vis: &str| crate::db::TakeRecord {
                id: id.to_string(),
                session_id: sess.id.clone(),
                parent_take_id: None,
                title_en: id.to_string(),
                title_cs: id.to_string(),
                prompt: "p".to_string(),
                lyrics: None,
                genre: "cinematic".to_string(),
                mood: "warm".to_string(),
                tags: vec![],
                bpm: 100,
                duration_sec: 15,
                requested_duration_sec: Some(15),
                duration_bucket: "short_15".to_string(),
                vocal_mode: "instrumental".to_string(),
                vocal_language: "en".to_string(),
                voiceover_safe: true,
                seed: 1,
                provider_id: "prov_local_acestep".to_string(),
                provider_origin: "local:acestep-mps".to_string(),
                model_revision: "ace-step".to_string(),
                status: "ready".to_string(),
                progress_pct: 100,
                phase: "ready".to_string(),
                error_message: None,
                external_job_id: None,
                file_path: None,
                audio_format: "wav".to_string(),
                file_bytes: 10,
                sha256: Some("abc".to_string()),
                peaks_hex: None,
                qa_json: None,
                approved: false,
                published_track_id: Some(tid.to_string()),
                review_status: Some(rev.to_string()),
                published_visibility: Some(vis.to_string()),
                review_note: None,
                reviewed_at: None,
                verified_at: None,
                verified_account_id: None,
                deleted_at: None,
                style_match_json: None,
                take_role: "main".to_string(),
                branch_name: None,
                user_notes: None,
                rating: None,
                color_label: None,
                revision_of_track_id: None,
                original_file_path: None,
                mix_sources: vec![],
                source_origin_kind: "generated".to_string(),
                created_at: now.clone(),
                updated_at: now.clone(),
            };
            db.insert_take(&mk_take("take_pub", "trk_take_1", "pending_review", "project_private")).unwrap();
            db.insert_take(&mk_take("take_priv", "trk_priv_1", "approved", "project_private")).unwrap();
            db.insert_cut(&crate::db::TakeCutRecord {
                id: "cut_pub".to_string(),
                parent_take_id: "take_pub".to_string(),
                label: "Cut 15s".to_string(),
                start_sec: 0.0,
                duration_sec: 15,
                duration_bucket: "short_15".to_string(),
                fade_in_sec: 0.1,
                fade_out_sec: 0.1,
                file_path: "/tmp/cut_pub.wav".to_string(),
                file_bytes: 10,
                sha256: "def".to_string(),
                peaks_hex: String::new(),
                published_track_id: Some("trk_cut_1".to_string()),
                review_status: Some("pending_review".to_string()),
                published_visibility: Some("project_private".to_string()),
                review_note: None,
                reviewed_at: None,
                verified_at: None,
                verified_account_id: None,
                deleted_at: None,
                created_at: now.clone(),
            }).unwrap();

            let db_mutex = Mutex::new(db);
            let server_val = json!({
                "items": [
                    { "id": "trk_take_1", "review_status": "approved", "visibility": "social_library", "rights_status": "active" },
                    { "id": "trk_cut_1", "review_status": "rejected", "visibility": "project_private", "rights_status": "active" },
                    { "id": "trk_priv_1", "review_status": "approved", "visibility": "project_private", "rights_status": "active" }
                ]
            });

            let t_res = reconcile_completed_from_my_tracks_value(&db_mutex, "take_pub", None, "trk_take_1", &server_val).unwrap();
            assert_eq!(t_res, ("approved".to_string(), "social_library".to_string()));
            let c_res = reconcile_completed_from_my_tracks_value(&db_mutex, "take_pub", Some("cut_pub"), "trk_cut_1", &server_val).unwrap();
            assert_eq!(c_res, ("rejected".to_string(), "project_private".to_string()));
        }

        // Reopen SQLite from disk to simulate full process restart
        let reopened = StudioDb::open(&db_path).unwrap();
        let take_after = reopened.get_take("take_pub").unwrap().unwrap();
        assert_eq!(take_after.review_status.as_deref(), Some("approved"));
        assert_eq!(take_after.published_visibility.as_deref(), Some("social_library"));

        let cut_after = reopened.get_cut("cut_pub").unwrap().unwrap();
        assert_eq!(cut_after.review_status.as_deref(), Some("rejected"));
        assert_eq!(cut_after.published_visibility.as_deref(), Some("project_private"));

        let priv_after = reopened.get_take("take_priv").unwrap().unwrap();
        assert_eq!(priv_after.review_status.as_deref(), Some("approved"));
        assert_eq!(priv_after.published_visibility.as_deref(), Some("project_private"));

        let _ = fs::remove_dir_all(&dir);
    }
}
