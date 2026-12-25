use crate::audio::{compute_bytes_sha256, ensure_wav_ai_act_metadata, extract_wav_peaks_hex};
use crate::db::{StudioDb, UploadQueueRecord};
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
use std::fs;
use std::path::{Path, PathBuf};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishResult {
    pub track_id: String,
    pub review_status: String,
    pub visibility: String,
    pub contributor_trust: Value,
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
        return Ok(());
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

pub async fn publish_to_library(
    http: &reqwest::Client,
    cloud_url: &str,
    db: &Mutex<StudioDb>,
    take_id: &str,
    cut_id: Option<&str>,
    target_visibility: &str,
    attestations: &PublishAttestations,
) -> Result<PublishResult, String> {
    let (take, cut, custom_ff, custom_fp) = {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        let t = guard.get_take(take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let c = match cut_id {
            Some(cid) => Some(guard.get_cut(cid)?.ok_or("Social Cut nebyl nalezen.")?),
            None => None,
        };
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, c, ff, fp)
    };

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

    // Transcode to compact FLAC master + Opus preview when FFmpeg is available
    let tools = check_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let mut temp_files: Vec<PathBuf> = Vec::new();
    let (bytes, audio_format, preview_bytes_opt) = if let Some(ff_bin) = tools.ffmpeg_path.as_deref() {
        let tmp_dir = std::env::temp_dir().join(format!("ls_pub_{}", Uuid::new_v4()));
        let _ = fs::create_dir_all(&tmp_dir);
        let out_flac = tmp_dir.join("master.flac");
        let out_opus = tmp_dir.join("preview.ogg");
        match transcode_for_library_upload(
            Path::new(ff_bin),
            Path::new(&source_path),
            &out_flac,
            &out_opus,
            &take.model_revision,
            cut_id.unwrap_or(take_id),
        ) {
            Ok(()) => {
                temp_files.push(tmp_dir);
                let flac_b = fs::read(&out_flac).map_err(|e| e.to_string())?;
                let opus_b = fs::read(&out_opus).ok();
                (flac_b, "flac".to_string(), opus_b)
            }
            Err(_) => {
                let raw = fs::read(Path::new(&source_path)).map_err(|e| format!("Nelze přečíst audio: {e}"))?;
                let prepared = if orig_format == "wav" {
                    ensure_wav_ai_act_metadata(&raw, &take.model_revision, &take.id)
                } else {
                    raw
                };
                (prepared, orig_format, None)
            }
        }
    } else {
        let raw = fs::read(Path::new(&source_path)).map_err(|e| format!("Nelze přečíst audio soubor: {e}"))?;
        let prepared = if orig_format == "wav" {
            ensure_wav_ai_act_metadata(&raw, &take.model_revision, &take.id)
        } else {
            raw
        };
        (prepared, orig_format, None)
    };

    let sha256 = compute_bytes_sha256(&bytes);
    let preview_sha = preview_bytes_opt.as_ref().map(|b| compute_bytes_sha256(b));
    let peaks_hex = extract_wav_peaks_hex(&bytes, 64);
    let idempotency_key = format!("desk_{}_{}", cut_id.unwrap_or(take_id), &sha256[..16]);
    let now = Utc::now().to_rfc3339();
    let queue_id = format!("uq_{}", Uuid::new_v4());

    {
        let guard = db.lock().map_err(|_| "DB lock error".to_string())?;
        guard.upsert_upload_queue(&UploadQueueRecord {
            id: queue_id.clone(),
            take_id: take_id.to_string(),
            cut_id: cut_id.map(|s| s.to_string()),
            target_visibility: target_visibility.to_string(),
            idempotency_key: idempotency_key.clone(),
            status: "uploading".to_string(),
            error_message: None,
            upload_id: None,
            track_id: None,
            attempts: 1,
            created_at: now.clone(),
            updated_at: now.clone(),
        })?;
    }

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

    let init_resp = authed_send(http, cloud_url, |token| {
        http.post(format!("{base}/api/v1/desktop/uploads/init"))
            .bearer_auth(token)
            .header("Idempotency-Key", &idempotency_key)
            .json(&init_payload)
    })
    .await?;

    if !init_resp.status().is_success() {
        let err_txt = init_resp.text().await.unwrap_or_default();
        for dir in temp_files {
            let _ = fs::remove_dir_all(dir);
        }
        if let Ok(guard) = db.lock() {
            let _ = guard.upsert_upload_queue(&UploadQueueRecord {
                id: queue_id,
                take_id: take_id.to_string(),
                cut_id: cut_id.map(|s| s.to_string()),
                target_visibility: target_visibility.to_string(),
                idempotency_key,
                status: "failed".to_string(),
                error_message: Some(err_txt.clone()),
                upload_id: None,
                track_id: None,
                attempts: 1,
                created_at: now,
                updated_at: Utc::now().to_rfc3339(),
            });
        }
        return Err(format!("Upload init rejected: {err_txt}"));
    }

    let init_data: Value = init_resp.json().await.map_err(|e| e.to_string())?;
    let upload_id = init_data["uploadId"].as_str().ok_or("Missing uploadId")?.to_string();
    let master_url = init_data["masterUploadUrl"].as_str().ok_or("Missing masterUploadUrl")?;
    let mime = if audio_format == "flac" { "audio/flac" } else { "audio/wav" };

    let bin_resp = authed_send(http, cloud_url, |token| {
        http.put(format!("{base}{master_url}"))
            .bearer_auth(token)
            .header("Content-Type", mime)
            .header("Content-Length", bytes.len().to_string())
            .body(bytes.clone())
    })
    .await?;
    if !bin_resp.status().is_success() {
        let err_txt = bin_resp.text().await.unwrap_or_default();
        for dir in temp_files {
            let _ = fs::remove_dir_all(dir);
        }
        return Err(format!("Binary upload rejected: {err_txt}"));
    }

    if let (Some(preview_bytes), Some(preview_url)) = (preview_bytes_opt, init_data["previewUploadUrl"].as_str()) {
        let p_resp = authed_send(http, cloud_url, |token| {
            http.put(format!("{base}{preview_url}"))
                .bearer_auth(token)
                .header("Content-Type", "audio/ogg")
                .header("Content-Length", preview_bytes.len().to_string())
                .body(preview_bytes.clone())
        })
        .await?;
        if !p_resp.status().is_success() {
            let err_txt = p_resp.text().await.unwrap_or_default();
            for dir in temp_files {
                let _ = fs::remove_dir_all(dir);
            }
            return Err(format!("Preview upload rejected: {err_txt}"));
        }
    }

    for dir in temp_files {
        let _ = fs::remove_dir_all(dir);
    }

    let commit_resp = authed_send(http, cloud_url, |token| {
        http.post(format!("{base}/api/v1/desktop/uploads/{upload_id}/commit"))
            .bearer_auth(token)
    })
    .await?;
    if !commit_resp.status().is_success() {
        let err_txt = commit_resp.text().await.unwrap_or_default();
        return Err(format!("Upload commit rejected: {err_txt}"));
    }

    let commit_data: Value = commit_resp.json().await.map_err(|e| e.to_string())?;
    let track_id = commit_data["track"]["id"].as_str().unwrap_or("").to_string();
    let review_status = commit_data["review_status"].as_str().unwrap_or("approved").to_string();
    let visibility = commit_data["track"]["visibility"].as_str().unwrap_or(target_visibility).to_string();

    if let Ok(guard) = db.lock() {
        if let Some(cid) = cut_id {
            let _ = guard.mark_cut_published(cid, &track_id, &review_status);
        } else {
            let _ = guard.mark_take_published(take_id, &track_id, &review_status);
        }
        let _ = guard.upsert_upload_queue(&UploadQueueRecord {
            id: queue_id,
            take_id: take_id.to_string(),
            cut_id: cut_id.map(|s| s.to_string()),
            target_visibility: target_visibility.to_string(),
            idempotency_key,
            status: "completed".to_string(),
            error_message: None,
            upload_id: Some(upload_id),
            track_id: Some(track_id.clone()),
            attempts: 1,
            created_at: now,
            updated_at: Utc::now().to_rfc3339(),
        });
    }

    Ok(PublishResult {
        track_id,
        review_status,
        visibility,
        contributor_trust: commit_data["contributorTrust"].clone(),
    })
}

pub async fn fetch_cloud_library(
    http: &reqwest::Client,
    cloud_url: &str,
    genre: Option<&str>,
    vocal: Option<&str>,
    duration_bucket: Option<&str>,
    q: Option<&str>,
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
        assert_eq!(outcome.0, false);
        assert!(outcome.1.unwrap_or_default().contains("Invalid callback state"));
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
}
