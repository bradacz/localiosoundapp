use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

pub const APP_UPDATE_PROGRESS_EVENT: &str = "app-update-progress";

#[derive(Debug, Clone)]
pub struct UpdaterConfig {
    pub endpoint: Option<String>,
    pub pubkey: Option<String>,
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateCheckResult {
    pub current_version: String,
    pub configured: bool,
    pub endpoint: Option<String>,
    pub available: bool,
    pub version: Option<String>,
    pub pub_date: Option<String>,
    pub notes: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateProgressEvent {
    pub phase: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub progress_pct: Option<u8>,
}

pub fn normalize_updater_endpoint(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Updater endpoint is empty.".into());
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| format!("Invalid updater endpoint URL '{trimmed}': {e}"))?;
    if parsed.scheme() != "https" {
        return Err("Updater endpoint must use https://.".into());
    }
    if parsed.path().ends_with(".json") {
        Ok(parsed.to_string())
    } else {
        let base = trimmed.trim_end_matches('/');
        let normalized = format!("{base}/releases/latest.json");
        url::Url::parse(&normalized)
            .map(|u| u.to_string())
            .map_err(|e| format!("Invalid normalized updater endpoint '{normalized}': {e}"))
    }
}

fn resolve_updater_config_from(raw_endpoint: Option<String>, raw_pubkey: Option<String>) -> UpdaterConfig {
    let endpoint = raw_endpoint
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .and_then(|s| normalize_updater_endpoint(&s).ok());
    let pubkey = raw_pubkey
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let configured = endpoint.is_some() && pubkey.is_some();
    UpdaterConfig {
        endpoint,
        pubkey,
        configured,
    }
}

pub fn resolve_updater_config() -> UpdaterConfig {
    let raw_endpoint = std::env::var("LOCALIOSOUND_UPDATER_ENDPOINT")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("LOCALIOSOUND_UPDATER_ENDPOINT").map(String::from));
    let raw_pubkey = std::env::var("LOCALIOSOUND_UPDATER_PUBKEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("LOCALIOSOUND_UPDATER_PUBKEY").map(String::from));
    resolve_updater_config_from(raw_endpoint, raw_pubkey)
}

pub fn current_update_info() -> AppUpdateCheckResult {
    let cfg = resolve_updater_config();
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let message = if cfg.configured {
        format!("Verze v{current_version} · aktualizace připraveny přes Bunny.net CDN.")
    } else {
        "Auto-updater není v tomto buildu nakonfigurován (chybí Bunny.net CDN URL nebo veřejný klíč).".into()
    };
    AppUpdateCheckResult {
        current_version,
        configured: cfg.configured,
        endpoint: cfg.endpoint,
        available: false,
        version: None,
        pub_date: None,
        notes: None,
        message,
    }
}

fn build_updater(app: &AppHandle, cfg: &UpdaterConfig) -> Result<tauri_plugin_updater::Updater, String> {
    let endpoint = cfg
        .endpoint
        .as_deref()
        .ok_or_else(|| "Chybí Bunny.net updater endpoint.".to_string())?;
    let pubkey = cfg
        .pubkey
        .as_deref()
        .ok_or_else(|| "Chybí veřejný podpisový klíč updateru.".to_string())?;
    let parsed_url = url::Url::parse(endpoint)
        .map_err(|e| format!("Neplatný updater endpoint '{endpoint}': {e}"))?;

    app.updater_builder()
        .endpoints(vec![parsed_url])
        .map_err(|e| format!("Chyba nastavení endpointu updateru: {e}"))?
        .pubkey(pubkey)
        .build()
        .map_err(|e| format!("Chyba inicializace updateru: {e}"))
}

pub async fn check_update(app: &AppHandle) -> Result<AppUpdateCheckResult, String> {
    let cfg = resolve_updater_config();
    if !cfg.configured {
        return Ok(current_update_info());
    }

    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let updater = build_updater(app, &cfg)?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("Chyba kontroly aktualizací: {e}"))?;

    match update {
        Some(upd) => {
            let next_ver = upd.version.clone();
            Ok(AppUpdateCheckResult {
                current_version,
                configured: true,
                endpoint: cfg.endpoint,
                available: true,
                version: Some(next_ver.clone()),
                pub_date: upd.date.map(|d| d.to_string()),
                notes: upd.body.clone(),
                message: format!("Je dostupná nová verze v{next_ver}."),
            })
        }
        None => Ok(AppUpdateCheckResult {
            current_version: current_version.clone(),
            configured: true,
            endpoint: cfg.endpoint,
            available: false,
            version: None,
            pub_date: None,
            notes: None,
            message: format!("Používáte nejnovější verzi v{current_version}."),
        }),
    }
}

pub async fn download_and_install_update(app: &AppHandle) -> Result<String, String> {
    let cfg = resolve_updater_config();
    if !cfg.configured {
        return Err("Auto-updater není v tomto buildu nakonfigurován.".into());
    }

    let updater = build_updater(app, &cfg)?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("Chyba kontroly aktualizací: {e}"))?
        .ok_or_else(|| "Žádná novější verze není dostupná.".to_string())?;

    let target_version = update.version.clone();
    let downloaded = Arc::new(Mutex::new(0u64));
    let downloaded_for_chunk = Arc::clone(&downloaded);
    let app_for_chunk = app.clone();
    let app_for_finish = app.clone();

    update
        .download_and_install(
            move |chunk_length, content_length| {
                let total_downloaded = {
                    let mut guard = downloaded_for_chunk.lock().unwrap_or_else(|e| e.into_inner());
                    *guard += chunk_length as u64;
                    *guard
                };
                let progress_pct = content_length.and_then(|total| {
                    if total == 0 {
                        None
                    } else {
                        Some(((total_downloaded.saturating_mul(100)) / total).min(100) as u8)
                    }
                });
                let _ = app_for_chunk.emit(
                    APP_UPDATE_PROGRESS_EVENT,
                    AppUpdateProgressEvent {
                        phase: "downloading".into(),
                        downloaded_bytes: total_downloaded,
                        total_bytes: content_length,
                        progress_pct,
                    },
                );
            },
            move || {
                let total_downloaded = *downloaded.lock().unwrap_or_else(|e| e.into_inner());
                let _ = app_for_finish.emit(
                    APP_UPDATE_PROGRESS_EVENT,
                    AppUpdateProgressEvent {
                        phase: "installing".into(),
                        downloaded_bytes: total_downloaded,
                        total_bytes: Some(total_downloaded),
                        progress_pct: Some(100),
                    },
                );
            },
        )
        .await
        .map_err(|e| format!("Chyba stažení nebo instalace aktualizace: {e}"))?;

    let _ = app.emit(
        APP_UPDATE_PROGRESS_EVENT,
        AppUpdateProgressEvent {
            phase: "restarting".into(),
            downloaded_bytes: 0,
            total_bytes: None,
            progress_pct: Some(100),
        },
    );

    let app_clone = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(350)).await;
        app_clone.restart();
    });

    Ok(target_version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_endpoint_appends_releases_latest_json() {
        let got = normalize_updater_endpoint("https://releases.localiosound.com").unwrap();
        assert_eq!(got, "https://releases.localiosound.com/releases/latest.json");

        let got_slash = normalize_updater_endpoint("https://releases.localiosound.com/").unwrap();
        assert_eq!(got_slash, "https://releases.localiosound.com/releases/latest.json");
    }

    #[test]
    fn normalize_endpoint_keeps_explicit_json_url() {
        let got = normalize_updater_endpoint("https://cdn.example.com/custom/latest.json").unwrap();
        assert_eq!(got, "https://cdn.example.com/custom/latest.json");
    }

    #[test]
    fn normalize_endpoint_rejects_http_url() {
        let err = normalize_updater_endpoint("http://releases.localiosound.com").unwrap_err();
        assert!(err.contains("https://"));
    }

    #[test]
    fn unconfigured_when_env_missing() {
        let cfg = resolve_updater_config_from(None, None);
        assert!(!cfg.configured);
        assert!(cfg.endpoint.is_none());
        assert!(cfg.pubkey.is_none());

        let partial = resolve_updater_config_from(
            Some("https://releases.localiosound.com".into()),
            None,
        );
        assert!(!partial.configured);
        assert_eq!(
            partial.endpoint.as_deref(),
            Some("https://releases.localiosound.com/releases/latest.json")
        );
    }
}
