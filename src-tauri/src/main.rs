#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod db;
mod media;
mod providers;
mod secrets;
mod style;
mod sync;
mod updater;

use audio::{analyze_wav_qa, apply_mastering_chain_wav, classify_duration_bucket, compute_bytes_sha256, compute_file_sha256, ensure_wav_ai_act_metadata, extend_wav_native, extract_wav_peaks_hex, inpaint_wav_native, make_seamless_loop_wav, separate_stems_wav, trim_wav_cut, StemFileOutput};
use style::{compose_styled_prompt, compute_style_drift, extract_audio_fingerprint, format_dna_for_copilot, SessionStyleDna};
use chrono::Utc;
use db::{LlmConfigRecord, ProviderConfigRecord, SessionRecord, StorageStats, StudioDb, TakeCutRecord, TakeRecord, UploadQueueRecord};
use media::{check_media_tools as detect_media_tools, default_video_output_path, execute_offline_video_mix, export_take_copy as do_export_take_copy, pick_local_video_file, probe_video, reveal_in_finder as do_reveal_in_finder, trim_audio_with_ffmpeg, MediaToolsStatus, VideoMixCommandOptions, VideoMixResult, VideoProbeResult};
use providers::drivers::{execute_generation, fetch_provider_credits, test_provider_connection};
use providers::llm::{draft_lyrics, enhance_prompt, suggest_metadata, test_llm_connection, SuggestedMetadata};
use providers::security::build_safe_http_client;
use providers::types::{default_capabilities, default_distribution_rights, provider_origin_tag, ConnectionTestResult, GenerateTrackRequest, ProviderBlueprint, ProviderCreditsInfo, ProviderKind};
use secrets::{get_secret, llm_secret_key, provider_secret_key, secret_status, set_secret, delete_secret, SecretStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use sync::{begin_pkce_auth_loopback, default_device_name, download_authenticated_audio_to_temp, exchange_pkce_code, fetch_account_me, fetch_cloud_library, fetch_curator_queue, fetch_desktop_devices, fetch_my_desktop_tracks, get_valid_access_token, logout_desktop_account, open_system_browser, publish_to_library, revoke_curator_track, revoke_desktop_device, submit_curator_review, PkceStartInfo, PublishAttestations, PublishResult};
use tauri::{Emitter, Manager, State};
use uuid::Uuid;

const DEFAULT_CLOUD_URL: &str = "https://localiosound.com";

struct AppState {
    db: Mutex<StudioDb>,
    http: reqwest::Client,
    media_dir: PathBuf,
    cloud_url: String,
}

#[derive(Serialize)]
struct ProviderView {
    #[serde(flatten)]
    config: ProviderConfigRecord,
    secret_status: SecretStatus,
}

#[derive(Serialize)]
struct LlmView {
    #[serde(flatten)]
    config: LlmConfigRecord,
    secret_status: SecretStatus,
}

#[derive(Deserialize)]
struct SaveProviderInput {
    id: Option<String>,
    kind: ProviderKind,
    name: String,
    enabled: Option<bool>,
    is_default: Option<bool>,
    base_url: Option<String>,
    model_id: Option<String>,
    endpoint_id: Option<String>,
    distribution_rights: Option<String>,
    config_json: Option<String>,
    api_key: Option<String>,
}

#[derive(Deserialize)]
struct SaveLlmInput {
    id: Option<String>,
    kind: String,
    name: String,
    enabled: Option<bool>,
    is_default: Option<bool>,
    base_url: Option<String>,
    model_id: Option<String>,
    api_key: Option<String>,
}

#[derive(Deserialize)]
struct GenerateInput {
    session_id: String,
    parent_take_id: Option<String>,
    provider_id: String,
    title_en: Option<String>,
    title_cs: Option<String>,
    prompt: String,
    lyrics: Option<String>,
    negative_prompt: Option<String>,
    genre: String,
    mood: String,
    bpm: i32,
    duration_sec: i32,
    voice: String,
    vocal_language: String,
    voiceover_safe: bool,
    seed: Option<i64>,
    demo_fallback: Option<bool>,
    musical_key: Option<String>,
    sections_prompt: Option<String>,
    generation_mode: Option<String>,
    energy_level: Option<i32>,
    role_hint: Option<String>,
    seamless_loop: Option<bool>,
}

#[derive(Serialize)]
struct ProjectPackResult {
    output_dir: String,
    track_count: usize,
    manifest_path: String,
}

#[derive(Deserialize)]
struct CreateCutInput {
    parent_take_id: String,
    label: String,
    start_sec: f64,
    duration_sec: i32,
    fade_in_sec: Option<f64>,
    fade_out_sec: Option<f64>,
}

fn extract_host(url_str: Option<&str>) -> Option<String> {
    url_str
        .and_then(|s| url::Url::parse(s.trim()).ok())
        .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
}

// ---------- Sessions ----------

#[tauri::command]
fn list_sessions(state: State<'_, AppState>) -> Result<Vec<SessionRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_sessions()
}

#[tauri::command(rename_all = "snake_case")]
fn create_session(
    state: State<'_, AppState>,
    title: String,
    description: Option<String>,
    provider_id: Option<String>,
) -> Result<SessionRecord, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .create_session(&title, description.as_deref().unwrap_or(""), provider_id.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
fn update_session(
    state: State<'_, AppState>,
    id: String,
    title: Option<String>,
    description: Option<String>,
    active_provider_id: Option<Option<String>>,
    pinned_video_path: Option<Option<String>>,
    pinned_video_duration_sec: Option<Option<f64>>,
) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.update_session(
        &id,
        title.as_deref(),
        description.as_deref(),
        active_provider_id.as_ref().map(|o| o.as_deref()),
        pinned_video_path.as_ref().map(|o| o.as_deref()),
        pinned_video_duration_sec,
    )
}

#[tauri::command]
fn delete_session(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let paths_to_remove = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let mut paths = Vec::new();
        if let Ok(takes) = guard.list_takes(Some(&id)) {
            for t in takes {
                if let Some(fp) = t.file_path {
                    paths.push(fp);
                }
                if let Ok(cuts) = guard.list_cuts(&t.id) {
                    for c in cuts {
                        paths.push(c.file_path);
                    }
                }
            }
        }
        guard.delete_session(&id)?;
        paths
    };
    for p in paths_to_remove {
        let _ = fs::remove_file(p);
    }
    Ok(())
}

// ---------- Takes & Generation ----------

#[tauri::command(rename_all = "snake_case")]
fn list_takes(state: State<'_, AppState>, session_id: Option<String>) -> Result<Vec<TakeRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_takes(session_id.as_deref())
}

fn load_session_dna_and_anchor_path(
    db: &StudioDb,
    session_id: &str,
) -> (Option<SessionStyleDna>, Option<String>, Vec<String>) {
    let dna: Option<SessionStyleDna> = db
        .get_session_style_dna(session_id)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok());
    let mut anchor_path = None;
    let mut anchor_titles = Vec::new();
    if let Some(d) = dna.as_ref() {
        for aid in &d.anchor_take_ids {
            if let Ok(Some(t)) = db.get_take(aid) {
                anchor_titles.push(t.title_en.clone());
                if anchor_path.is_none() {
                    anchor_path = t.file_path.clone();
                }
            }
        }
    }
    (dna, anchor_path, anchor_titles)
}

fn compute_and_format_style_match(
    wav_bytes: &[u8],
    bpm: i32,
    dna: Option<&SessionStyleDna>,
    anchor_path: Option<&str>,
) -> Option<String> {
    let d = dna.filter(|x| x.enabled)?;
    let take_fp = extract_audio_fingerprint(wav_bytes)?;
    let anchor_fp = anchor_path
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| extract_audio_fingerprint(&b));
    let report = compute_style_drift(&take_fp, bpm, anchor_fp.as_ref(), d);
    serde_json::to_string(&report).ok()
}

#[tauri::command]
async fn generate_track(state: State<'_, AppState>, input: GenerateInput) -> Result<TakeRecord, String> {
    let (provider, dna, anchor_path) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard
            .get_provider(&input.provider_id)?
            .ok_or_else(|| "Zvolený AI poskytovatel nebyl nalezen.".to_string())?;
        let (d, ap, _) = load_session_dna_and_anchor_path(&guard, &input.session_id);
        (p, d, ap)
    };

    let take_id = format!("take_{}", Uuid::new_v4());
    let seed = input.seed.unwrap_or_else(|| (Uuid::new_v4().as_u128() % 900_000 + 100_000) as i64);
    let duration_sec = input.duration_sec.clamp(5, 300);
    let role_hint = input.role_hint.clone().unwrap_or_else(|| "main".to_string());
    let bpm = if let Some(d) = dna.as_ref().filter(|x| x.enabled) {
        input.bpm.clamp(d.bpm_min.clamp(40, 240), d.bpm_max.clamp(40, 240).max(d.bpm_min))
    } else {
        input.bpm.clamp(40, 240)
    };
    let effective_key = input
        .musical_key
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| dna.as_ref().filter(|d| d.enabled).map(|d| d.musical_key.clone()));

    let (effective_prompt, effective_negative) = compose_styled_prompt(
        &input.prompt,
        dna.as_ref(),
        Some(&role_hint),
        input.sections_prompt.as_deref(),
        input.negative_prompt.as_deref(),
    );

    let generation_mode = if input.seamless_loop.unwrap_or(false) {
        "loop".to_string()
    } else {
        input.generation_mode.clone().unwrap_or_else(|| "generate".to_string())
    };

    let secret = get_secret(&provider_secret_key(&provider.id)).ok().flatten();
    let cloud_token = if provider.kind == ProviderKind::LocaliosoundCloud {
        get_valid_access_token(&state.http, &state.cloud_url).await.ok()
    } else {
        None
    };

    let req = GenerateTrackRequest {
        prompt: effective_prompt,
        lyrics: input.lyrics.clone(),
        negative_prompt: effective_negative,
        genre: input.genre.clone(),
        mood: input.mood.clone(),
        bpm,
        duration_sec,
        voice: input.voice.clone(),
        vocal_language: input.vocal_language.clone(),
        voiceover_safe: input.voiceover_safe,
        seed,
        demo_fallback: input.demo_fallback.unwrap_or(false),
        musical_key: effective_key,
        reference_audio_path: if dna.as_ref().map(|d| d.enabled).unwrap_or(false) {
            anchor_path.clone()
        } else {
            None
        },
        style_strength: dna.as_ref().filter(|d| d.enabled).map(|d| (d.style_strength as f64) / 100.0),
        sections_prompt: input.sections_prompt.clone(),
        generation_mode,
        source_audio_path: None,
        inpaint_start_sec: None,
        inpaint_end_sec: None,
        energy_level: input.energy_level,
        role_hint: Some(role_hint.clone()),
    };

    let output = execute_generation(
        &state.http,
        &provider,
        secret.as_deref(),
        cloud_token.as_deref(),
        &req,
    )
    .await?;

    let final_bytes = if output.audio_format == "wav" {
        ensure_wav_ai_act_metadata(&output.bytes, &output.model_revision, &take_id)
    } else {
        output.bytes
    };

    let session_dir = state.media_dir.join(&input.session_id);
    fs::create_dir_all(&session_dir).map_err(|e| format!("Cannot create session media dir: {e}"))?;
    let file_path = session_dir.join(format!("{take_id}.{}", output.audio_format));
    fs::write(&file_path, &final_bytes).map_err(|e| format!("Cannot save audio file: {e}"))?;

    let sha256 = compute_bytes_sha256(&final_bytes);
    let peaks_hex = extract_wav_peaks_hex(&final_bytes, 64);
    let qa = analyze_wav_qa(&final_bytes, duration_sec);
    let qa_json = serde_json::to_string(&qa).ok();
    let style_match_json = compute_and_format_style_match(&final_bytes, bpm, dna.as_ref(), anchor_path.as_deref());
    let now = Utc::now().to_rfc3339();
    let default_title = input
        .prompt
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    let title_base = if default_title.is_empty() {
        format!("Take {}", &take_id[5..9])
    } else {
        default_title
    };

    let record = TakeRecord {
        id: take_id,
        session_id: input.session_id,
        parent_take_id: input.parent_take_id,
        title_en: input.title_en.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| title_base.clone()),
        title_cs: input.title_cs.filter(|s| !s.trim().is_empty()).unwrap_or(title_base),
        prompt: input.prompt,
        lyrics: input.lyrics,
        genre: input.genre,
        mood: input.mood,
        tags: vec!["desktop".to_string()],
        bpm,
        duration_sec,
        duration_bucket: classify_duration_bucket(duration_sec).to_string(),
        vocal_mode: if input.voice == "instrumental" { "instrumental" } else { "vocals" }.to_string(),
        vocal_language: input.vocal_language,
        voiceover_safe: input.voiceover_safe,
        seed,
        provider_id: provider.id,
        provider_origin: provider_origin_tag(&provider.kind).to_string(),
        model_revision: output.model_revision,
        status: "ready".to_string(),
        progress_pct: 100,
        phase: "ready".to_string(),
        error_message: None,
        external_job_id: output.external_job_id,
        file_path: Some(file_path.to_string_lossy().to_string()),
        audio_format: output.audio_format,
        file_bytes: final_bytes.len() as i64,
        sha256: Some(sha256),
        peaks_hex: Some(peaks_hex),
        qa_json,
        approved: false,
        published_track_id: None,
        review_status: None,
        style_match_json,
        take_role: role_hint,
        created_at: now.clone(),
        updated_at: now,
    };

    state.db.lock().map_err(|_| "DB lock")?.insert_take(&record)?;
    Ok(record)
}

#[tauri::command(rename_all = "snake_case")]
fn update_take(
    state: State<'_, AppState>,
    id: String,
    title_en: String,
    title_cs: String,
    genre: String,
    mood: String,
    tags: Vec<String>,
    voiceover_safe: bool,
) -> Result<(), String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .update_take_metadata(&id, &title_en, &title_cs, &genre, &mood, &tags, voiceover_safe)
}

#[tauri::command]
fn approve_take(state: State<'_, AppState>, id: String, approved: bool) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.set_take_approved(&id, approved)
}

#[tauri::command]
fn delete_take(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let (fp, session_id) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let sid = guard.get_take(&id)?.map(|t| t.session_id);
        let fp = guard.delete_take(&id)?;
        if let Some(s) = sid.as_deref() {
            if let Ok(Some(raw_dna)) = guard.get_session_style_dna(s) {
                if let Ok(mut dna) = serde_json::from_str::<SessionStyleDna>(&raw_dna) {
                    let before = dna.anchor_take_ids.len();
                    dna.anchor_take_ids.retain(|aid| aid != &id);
                    if dna.anchor_take_ids.len() != before {
                        if let Ok(js) = serde_json::to_string(&dna) {
                            let _ = guard.save_session_style_dna(s, &js);
                        }
                        recompute_session_style_matches(&guard, s, &dna);
                    }
                }
            }
        }
        (fp, sid)
    };
    let _ = session_id;
    if let Some(path) = fp {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

// ---------- Social Cuts ----------

#[tauri::command]
fn create_social_cut(state: State<'_, AppState>, input: CreateCutInput) -> Result<TakeCutRecord, String> {
    let (parent, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard
            .get_take(&input.parent_take_id)?
            .ok_or("Rodičovská skladba nebyla nalezena.")?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (p, ff, fp)
    };
    let source_path = parent.file_path.ok_or("Skladba nemá lokální audio soubor.")?;
    let cut_id = format!("cut_{}", Uuid::new_v4());
    let target_path = state
        .media_dir
        .join(&parent.session_id)
        .join("cuts")
        .join(format!("{cut_id}.wav"));

    let fade_in = input.fade_in_sec.unwrap_or(0.25);
    let fade_out = input.fade_out_sec.unwrap_or(1.2);

    let trimmed = match trim_wav_cut(
        PathBuf::from(&source_path).as_path(),
        &target_path,
        input.start_sec,
        input.duration_sec,
        fade_in,
        fade_out,
        &parent.model_revision,
        &cut_id,
    ) {
        Ok(res) => res,
        Err(wav_err) => {
            let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
            let ff_bin = tools
                .ffmpeg_path
                .ok_or_else(|| format!("{wav_err} (Pro FLAC/MP3 výřez nainstalujte FFmpeg: brew install ffmpeg)"))?;
            trim_audio_with_ffmpeg(
                std::path::Path::new(&ff_bin),
                std::path::Path::new(&source_path),
                &target_path,
                input.start_sec,
                input.duration_sec,
                fade_in,
                fade_out,
                &parent.model_revision,
                &cut_id,
            )?;
            let out_bytes = fs::read(&target_path).map_err(|e| e.to_string())?;
            let sha256 = compute_file_sha256(&target_path)?;
            let peaks_hex = extract_wav_peaks_hex(&out_bytes, 64);
            let qa = analyze_wav_qa(&out_bytes, input.duration_sec);
            audio::TrimmedCutOutput {
                file_path: target_path.to_string_lossy().to_string(),
                file_bytes: out_bytes.len() as i64,
                sha256,
                peaks_hex,
                duration_sec: input.duration_sec,
                duration_bucket: classify_duration_bucket(input.duration_sec).to_string(),
                qa,
            }
        }
    };

    let cut = TakeCutRecord {
        id: cut_id,
        parent_take_id: parent.id,
        label: input.label,
        start_sec: input.start_sec,
        duration_sec: trimmed.duration_sec,
        duration_bucket: trimmed.duration_bucket,
        fade_in_sec: fade_in,
        fade_out_sec: fade_out,
        file_path: trimmed.file_path,
        file_bytes: trimmed.file_bytes,
        sha256: trimmed.sha256,
        peaks_hex: trimmed.peaks_hex,
        published_track_id: None,
        review_status: None,
        created_at: Utc::now().to_rfc3339(),
    };
    state.db.lock().map_err(|_| "DB lock")?.insert_cut(&cut)?;
    Ok(cut)
}

#[tauri::command]
fn delete_cut(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let fp = state.db.lock().map_err(|_| "DB lock")?.delete_cut(&id)?;
    if let Some(path) = fp {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
fn list_cuts(state: State<'_, AppState>, parent_take_id: String) -> Result<Vec<TakeCutRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_cuts(&parent_take_id)
}

// ---------- Providers & Blueprints ----------

#[tauri::command]
fn list_providers(state: State<'_, AppState>) -> Result<Vec<ProviderView>, String> {
    let list = state.db.lock().map_err(|_| "DB lock")?.list_providers()?;
    Ok(list
        .into_iter()
        .map(|config| {
            let status = secret_status(&provider_secret_key(&config.id));
            ProviderView { config, secret_status: status }
        })
        .collect())
}

#[tauri::command]
fn save_provider(state: State<'_, AppState>, input: SaveProviderInput) -> Result<ProviderView, String> {
    let now = Utc::now().to_rfc3339();
    let is_edit = input.id.is_some();
    let id = input.id.unwrap_or_else(|| format!("prov_{}", Uuid::new_v4()));
    let cfg_json = input.config_json.unwrap_or_else(|| "{}".to_string());
    let (effective_base_url, allowed_host) = if id == "prov_localiosound_cloud" || input.kind == ProviderKind::LocaliosoundCloud {
        (Some(state.cloud_url.clone()), extract_host(Some(&state.cloud_url)))
    } else {
        let submit_url_from_cfg = serde_json::from_str::<Value>(&cfg_json)
            .ok()
            .and_then(|v| v["submit_url"].as_str().map(|s| s.to_string()));
        (
            input.base_url.clone(),
            extract_host(submit_url_from_cfg.as_deref().or(input.base_url.as_deref())),
        )
    };

    // Host-binding guard: changing an existing provider's target host without providing
    // a new API key must clear the stored secret so it cannot be sent to a different host.
    let has_new_key = input.api_key.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    if is_edit && !has_new_key {
        let prev_host = state
            .db
            .lock()
            .map_err(|_| "DB lock")?
            .get_provider(&id)?
            .and_then(|p| p.allowed_host);
        if prev_host != allowed_host {
            let _ = delete_secret(&provider_secret_key(&id));
        }
    }

    let record = ProviderConfigRecord {
        id: id.clone(),
        capabilities: default_capabilities(&input.kind),
        distribution_rights: input
            .distribution_rights
            .unwrap_or_else(|| default_distribution_rights(&input.kind).to_string()),
        kind: input.kind,
        name: input.name.trim().to_string(),
        enabled: input.enabled.unwrap_or(true),
        is_default: input.is_default.unwrap_or(false),
        base_url: effective_base_url,
        model_id: input.model_id,
        endpoint_id: input.endpoint_id,
        allowed_host,
        config_json: cfg_json,
        created_at: now.clone(),
        updated_at: now,
    };

    if has_new_key {
        if let Some(secret) = input.api_key.as_deref() {
            set_secret(&provider_secret_key(&id), secret)?;
        }
    }

    state.db.lock().map_err(|_| "DB lock")?.save_provider(&record)?;
    let status = secret_status(&provider_secret_key(&id));
    Ok(ProviderView { config: record, secret_status: status })
}

#[tauri::command]
fn delete_provider(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = delete_secret(&provider_secret_key(&id));
    state.db.lock().map_err(|_| "DB lock")?.delete_provider(&id)
}

#[tauri::command]
async fn test_provider(state: State<'_, AppState>, id: String) -> Result<ConnectionTestResult, String> {
    let provider = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_provider(&id)?
        .ok_or("Provider nenalezen.")?;
    let secret = get_secret(&provider_secret_key(&id)).ok().flatten();
    Ok(test_provider_connection(&state.http, &provider, secret.as_deref()).await)
}

#[tauri::command(rename_all = "snake_case")]
async fn get_provider_credits(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<ProviderCreditsInfo, String> {
    let (provider, local_take_count, local_total_sec) = {
        let db = state.db.lock().map_err(|_| "DB lock")?;
        let provider = db.get_provider(&provider_id)?.ok_or("Provider nenalezen.")?;
        let (cnt, dur) = db.provider_usage_stats(&provider_id).unwrap_or((0, 0));
        (provider, cnt, dur)
    };
    let secret = get_secret(&provider_secret_key(&provider_id)).ok().flatten();
    let cloud_token = if matches!(provider.kind, ProviderKind::LocaliosoundCloud) {
        get_valid_access_token(&state.http, &state.cloud_url).await.ok()
    } else {
        None
    };
    Ok(fetch_provider_credits(
        &state.http,
        &provider,
        secret.as_deref(),
        cloud_token.as_deref(),
        local_take_count,
        local_total_sec,
    )
    .await)
}

#[tauri::command]
fn set_provider_secret(id: String, secret: String) -> Result<SecretStatus, String> {
    let key = provider_secret_key(&id);
    set_secret(&key, &secret)?;
    Ok(secret_status(&key))
}

#[tauri::command]
fn delete_provider_secret(id: String) -> Result<SecretStatus, String> {
    let key = provider_secret_key(&id);
    delete_secret(&key)?;
    Ok(secret_status(&key))
}

#[tauri::command]
fn export_provider_blueprint(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let p = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_provider(&id)?
        .ok_or("Provider nenalezen.")?;
    let blueprint = ProviderBlueprint {
        schema_version: 1,
        kind: p.kind,
        name: p.name,
        base_url: p.base_url,
        model_id: p.model_id,
        endpoint_id: p.endpoint_id,
        distribution_rights: p.distribution_rights,
        config_json: p.config_json,
        capabilities: p.capabilities,
    };
    serde_json::to_string_pretty(&blueprint).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn import_provider_blueprint(state: State<'_, AppState>, blueprint_json: String) -> Result<ProviderView, String> {
    let bp: ProviderBlueprint = serde_json::from_str(&blueprint_json)
        .map_err(|e| format!("Neplatný Blueprint JSON: {e}"))?;
    if bp.kind == ProviderKind::LocalCli || bp.kind == ProviderKind::LocaliosoundCloud {
        return Err("Imported blueprints cannot use Local CLI or impersonate LocalioSound Cloud.".to_string());
    }
    let now = Utc::now().to_rfc3339();
    let id = format!("prov_{}", Uuid::new_v4());
    let record = ProviderConfigRecord {
        id: id.clone(),
        kind: bp.kind,
        name: bp.name,
        enabled: true,
        is_default: false,
        allowed_host: extract_host(bp.base_url.as_deref()),
        base_url: bp.base_url,
        model_id: bp.model_id,
        endpoint_id: bp.endpoint_id,
        distribution_rights: "private_library_only".to_string(),
        config_json: bp.config_json,
        capabilities: bp.capabilities,
        created_at: now.clone(),
        updated_at: now,
    };
    state.db.lock().map_err(|_| "DB lock")?.save_provider(&record)?;
    Ok(ProviderView {
        config: record,
        secret_status: secret_status(&provider_secret_key(&id)),
    })
}

// ---------- LLMs & Co-pilot ----------

#[tauri::command]
fn list_llms(state: State<'_, AppState>) -> Result<Vec<LlmView>, String> {
    let list = state.db.lock().map_err(|_| "DB lock")?.list_llms()?;
    Ok(list
        .into_iter()
        .map(|config| LlmView {
            secret_status: secret_status(&llm_secret_key(&config.id)),
            config,
        })
        .collect())
}

#[tauri::command]
fn save_llm(state: State<'_, AppState>, input: SaveLlmInput) -> Result<LlmView, String> {
    let now = Utc::now().to_rfc3339();
    let id = input.id.unwrap_or_else(|| format!("llm_{}", Uuid::new_v4()));
    let record = LlmConfigRecord {
        id: id.clone(),
        kind: input.kind,
        name: input.name,
        enabled: input.enabled.unwrap_or(true),
        is_default: input.is_default.unwrap_or(false),
        allowed_host: extract_host(input.base_url.as_deref()),
        base_url: input.base_url,
        model_id: input.model_id,
        created_at: now.clone(),
        updated_at: now,
    };
    if let Some(key) = input.api_key.as_deref().filter(|s| !s.trim().is_empty()) {
        set_secret(&llm_secret_key(&id), key)?;
    }
    state.db.lock().map_err(|_| "DB lock")?.save_llm(&record)?;
    Ok(LlmView {
        secret_status: secret_status(&llm_secret_key(&id)),
        config: record,
    })
}

#[tauri::command]
fn delete_llm(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = delete_secret(&llm_secret_key(&id));
    state.db.lock().map_err(|_| "DB lock")?.delete_llm(&id)
}

#[tauri::command]
async fn test_llm(state: State<'_, AppState>, id: String) -> Result<ConnectionTestResult, String> {
    let cfg = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .list_llms()?
        .into_iter()
        .find(|l| l.id == id)
        .ok_or("LLM profil nenalezen.")?;
    let secret = get_secret(&llm_secret_key(&id)).ok().flatten();
    Ok(test_llm_connection(&state.http, &cfg, secret.as_deref()).await)
}

#[tauri::command(rename_all = "snake_case")]
async fn copilot_enhance_prompt(
    state: State<'_, AppState>,
    llm_id: Option<String>,
    session_id: Option<String>,
    prompt: String,
    genre: String,
    mood: String,
    bpm: i32,
    duration_sec: i32,
) -> Result<String, String> {
    let (cfg, style_ctx) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let list = guard.list_llms()?;
        let found = match llm_id {
            Some(id) => list.into_iter().find(|l| l.id == id),
            None => list.into_iter().find(|l| l.is_default),
        }
        .ok_or("Přidejte nejprve LLM profil pro AI Co-pilota.")?;
        let ctx = session_id.and_then(|sid| {
            let (d, _, titles) = load_session_dna_and_anchor_path(&guard, &sid);
            d.filter(|x| x.enabled).map(|x| format_dna_for_copilot(&x, &titles))
        });
        (found, ctx)
    };
    let secret = get_secret(&llm_secret_key(&cfg.id)).ok().flatten();
    enhance_prompt(&state.http, &cfg, secret.as_deref(), &prompt, &genre, &mood, bpm, duration_sec, style_ctx.as_deref()).await
}

#[tauri::command(rename_all = "snake_case")]
async fn copilot_draft_lyrics(
    state: State<'_, AppState>,
    llm_id: Option<String>,
    session_id: Option<String>,
    prompt: String,
    duration_sec: i32,
    language: String,
) -> Result<String, String> {
    let (cfg, style_ctx) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let list = guard.list_llms()?;
        let found = match llm_id {
            Some(id) => list.into_iter().find(|l| l.id == id),
            None => list.into_iter().find(|l| l.is_default),
        }
        .ok_or("Přidejte nejprve LLM profil pro AI Co-pilota.")?;
        let ctx = session_id.and_then(|sid| {
            let (d, _, titles) = load_session_dna_and_anchor_path(&guard, &sid);
            d.filter(|x| x.enabled).map(|x| format_dna_for_copilot(&x, &titles))
        });
        (found, ctx)
    };
    let secret = get_secret(&llm_secret_key(&cfg.id)).ok().flatten();
    draft_lyrics(&state.http, &cfg, secret.as_deref(), &prompt, duration_sec, &language, style_ctx.as_deref()).await
}

#[tauri::command(rename_all = "snake_case")]
async fn copilot_suggest_metadata(
    state: State<'_, AppState>,
    llm_id: Option<String>,
    session_id: Option<String>,
    prompt: String,
    genre: String,
    mood: String,
) -> Result<SuggestedMetadata, String> {
    let (cfg, style_ctx) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let list = guard.list_llms()?;
        let found = match llm_id {
            Some(id) => list.into_iter().find(|l| l.id == id),
            None => list.into_iter().find(|l| l.is_default),
        }
        .ok_or("Přidejte nejprve LLM profil pro AI Co-pilota.")?;
        let ctx = session_id.and_then(|sid| {
            let (d, _, titles) = load_session_dna_and_anchor_path(&guard, &sid);
            d.filter(|x| x.enabled).map(|x| format_dna_for_copilot(&x, &titles))
        });
        (found, ctx)
    };
    let secret = get_secret(&llm_secret_key(&cfg.id)).ok().flatten();
    suggest_metadata(&state.http, &cfg, secret.as_deref(), &prompt, &genre, &mood, style_ctx.as_deref()).await
}

// ---------- Cloud Auth, Publish & Curator ----------

#[tauri::command]
async fn auth_begin_pkce(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    lang: Option<String>,
) -> Result<PkceStartInfo, String> {
    let effective_lang = lang.unwrap_or_else(|| "cs".to_string());
    let app_handle = app.clone();
    Ok(begin_pkce_auth_loopback(
        state.http.clone(),
        state.cloud_url.clone(),
        effective_lang,
        move |ok, error| {
            let _ = app_handle.emit(
                "desktop-auth-complete",
                serde_json::json!({ "ok": ok, "error": error }),
            );
            if ok {
                if let Some(win) = app_handle.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
        },
    )
    .await)
}

#[tauri::command]
fn get_cloud_url(state: State<'_, AppState>) -> String {
    state.cloud_url.clone()
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    open_system_browser(&url)
}

#[tauri::command]
async fn list_desktop_devices(state: State<'_, AppState>) -> Result<Value, String> {
    fetch_desktop_devices(&state.http, &state.cloud_url).await
}

#[tauri::command(rename_all = "snake_case")]
async fn revoke_desktop_device_cmd(state: State<'_, AppState>, device_id: String) -> Result<Value, String> {
    revoke_desktop_device(&state.http, &state.cloud_url, &device_id).await
}

#[tauri::command]
async fn fetch_my_desktop_tracks_cmd(state: State<'_, AppState>) -> Result<Value, String> {
    fetch_my_desktop_tracks(&state.http, &state.cloud_url).await
}

#[tauri::command(rename_all = "snake_case")]
async fn download_authed_audio(
    state: State<'_, AppState>,
    cache_id: String,
    audio_path: String,
) -> Result<String, String> {
    download_authenticated_audio_to_temp(&state.http, &state.cloud_url, &state.media_dir, &cache_id, &audio_path).await
}

#[tauri::command]
async fn retry_upload_item(state: State<'_, AppState>, id: String) -> Result<PublishResult, String> {
    let item = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .list_upload_queue()?
        .into_iter()
        .find(|q| q.id == id)
        .ok_or("Položka ve frontě nebyla nalezena.")?;
    publish_to_library(
        &state.http,
        &state.cloud_url,
        &state.db,
        &item.take_id,
        item.cut_id.as_deref(),
        &item.target_visibility,
        &PublishAttestations {
            attest_ai_generated: true,
            attest_no_third_party_copyright: true,
            attest_license_grant: item.target_visibility == "social_library",
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn auth_exchange_code(
    state: State<'_, AppState>,
    code: String,
    code_verifier: String,
    redirect_uri: String,
    device_name: Option<String>,
) -> Result<Value, String> {
    exchange_pkce_code(
        &state.http,
        &state.cloud_url,
        &code,
        &code_verifier,
        &redirect_uri,
        device_name.as_deref().unwrap_or(&default_device_name()),
    )
    .await
}

#[tauri::command]
async fn auth_logout(state: State<'_, AppState>) -> Result<(), String> {
    logout_desktop_account(&state.http, &state.cloud_url).await
}

#[tauri::command]
async fn account_me(state: State<'_, AppState>) -> Result<Value, String> {
    fetch_account_me(&state.http, &state.cloud_url).await
}

#[tauri::command(rename_all = "snake_case")]
async fn publish_track(
    state: State<'_, AppState>,
    take_id: String,
    cut_id: Option<String>,
    target_visibility: String,
    attestations: PublishAttestations,
) -> Result<PublishResult, String> {
    publish_to_library(
        &state.http,
        &state.cloud_url,
        &state.db,
        &take_id,
        cut_id.as_deref(),
        &target_visibility,
        &attestations,
    )
    .await
}

#[tauri::command]
fn list_upload_queue(state: State<'_, AppState>) -> Result<Vec<UploadQueueRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_upload_queue()
}

#[tauri::command(rename_all = "snake_case")]
async fn fetch_cloud_library_cmd(
    state: State<'_, AppState>,
    genre: Option<String>,
    vocal: Option<String>,
    duration_bucket: Option<String>,
    q: Option<String>,
) -> Result<Value, String> {
    fetch_cloud_library(
        &state.http,
        &state.cloud_url,
        genre.as_deref(),
        vocal.as_deref(),
        duration_bucket.as_deref(),
        q.as_deref(),
    )
    .await
}

#[tauri::command]
async fn curator_list_queue(state: State<'_, AppState>) -> Result<Value, String> {
    fetch_curator_queue(&state.http, &state.cloud_url).await
}

#[tauri::command(rename_all = "snake_case")]
async fn curator_review_track(
    state: State<'_, AppState>,
    track_id: String,
    payload: Value,
) -> Result<Value, String> {
    submit_curator_review(&state.http, &state.cloud_url, &track_id, payload).await
}

#[tauri::command(rename_all = "snake_case")]
async fn curator_revoke_track(
    state: State<'_, AppState>,
    track_id: String,
    payload: Value,
) -> Result<Value, String> {
    revoke_curator_track(&state.http, &state.cloud_url, &track_id, payload).await
}

// ---------- Media & Offline Video Mix ----------

#[derive(Deserialize)]
struct RenderMixInput {
    video_path: String,
    take_id: String,
    output_path: Option<String>,
    music_offset_sec: Option<f64>,
    fade_in_sec: Option<f64>,
    fade_out_sec: Option<f64>,
    short_music_mode: Option<String>,
    ducking_mode: Option<String>,
    ducking_db: Option<f64>,
    loudness_preset: Option<String>,
    video_mode: Option<String>,
}

#[tauri::command]
fn check_media_tools(state: State<'_, AppState>) -> MediaToolsStatus {
    let guard = state.db.lock().ok();
    let custom_ff = guard.as_ref().and_then(|d| d.get_setting("ffmpeg_path").ok().flatten());
    let custom_fp = guard.as_ref().and_then(|d| d.get_setting("ffprobe_path").ok().flatten());
    detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
fn probe_local_video(state: State<'_, AppState>, video_path: String) -> Result<VideoProbeResult, String> {
    let tools = check_media_tools(state);
    let fp = tools
        .ffprobe_path
        .ok_or_else(|| "ffprobe nebyl nalezen. Nainstalujte FFmpeg ('brew install ffmpeg').".to_string())?;
    probe_video(std::path::Path::new(&fp), std::path::Path::new(&video_path))
}

#[tauri::command]
fn pick_local_video() -> Result<Option<String>, String> {
    pick_local_video_file()
}

#[tauri::command]
fn render_offline_video_mix(state: State<'_, AppState>, input: RenderMixInput) -> Result<VideoMixResult, String> {
    let (take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard.get_take(&input.take_id)?.ok_or("Vybraná skladba nebyla nalezena.")?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };
    let music_path = take.file_path.ok_or("Skladba nemá lokální audio soubor.")?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let video_mode = input.video_mode.unwrap_or_else(|| "copy".to_string());
    let out_path = input.output_path.unwrap_or_else(|| {
        default_video_output_path(std::path::Path::new(&input.video_path), video_mode == "audio_only_wav")
            .to_string_lossy()
            .to_string()
    });

    execute_offline_video_mix(
        &tools,
        VideoMixCommandOptions {
            video_path: input.video_path,
            music_path,
            output_path: out_path,
            video_duration_sec: 0.0,
            music_duration_sec: take.duration_sec as f64,
            source_has_audio: true,
            music_offset_sec: input.music_offset_sec.unwrap_or(0.0),
            fade_in_sec: input.fade_in_sec.unwrap_or(0.25),
            fade_out_sec: input.fade_out_sec.unwrap_or(1.2),
            short_music_mode: input.short_music_mode.unwrap_or_else(|| "seamless_loop".to_string()),
            ducking_mode: input.ducking_mode.unwrap_or_else(|| "adaptive_sidechain".to_string()),
            ducking_db: input.ducking_db.unwrap_or(-14.0),
            loudness_preset: input.loudness_preset.unwrap_or_else(|| "social".to_string()),
            video_mode,
            hw_encoder: tools.recommended_video_encoder.clone(),
            model_revision: take.model_revision,
            take_id: take.id,
        },
    )
}

#[tauri::command]
fn reveal_in_finder(path: String) -> Result<(), String> {
    do_reveal_in_finder(&path)
}

#[tauri::command(rename_all = "snake_case")]
fn export_take_copy(state: State<'_, AppState>, take_id: String) -> Result<String, String> {
    let take = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_take(&take_id)?
        .ok_or("Skladba nenalezena.")?;
    let src = take.file_path.ok_or("Skladba nemá lokální soubor.")?;
    let ext = if take.audio_format == "flac" { "flac" } else { "wav" };
    let fname = format!("{}.{ext}", take.title_en.replace(' ', "-").to_lowercase());
    let (dst, _sha) = do_export_take_copy(&src, &fname, &take.model_revision, &take.id)?;
    Ok(dst)
}

// ---------- Storage & Settings ----------

#[tauri::command]
fn get_storage_stats(state: State<'_, AppState>) -> Result<StorageStats, String> {
    state.db.lock().map_err(|_| "DB lock")?.storage_stats()
}

#[tauri::command]
fn cleanup_unapproved_takes(state: State<'_, AppState>) -> Result<usize, String> {
    let (count, paths) = state.db.lock().map_err(|_| "DB lock")?.cleanup_unapproved_takes()?;
    for p in paths {
        let _ = fs::remove_file(p);
    }
    Ok(count)
}

#[tauri::command]
fn get_app_setting(state: State<'_, AppState>, key: String) -> Result<Option<String>, String> {
    state.db.lock().map_err(|_| "DB lock")?.get_setting(&key)
}

#[tauri::command(rename_all = "snake_case")]
fn set_app_setting(state: State<'_, AppState>, key: String, value_json: String) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.set_setting(&key, &value_json)
}

// ---------- Project Style DNA, Studio DSP & Sound Pack ----------

#[tauri::command(rename_all = "snake_case")]
fn get_session_style_dna(state: State<'_, AppState>, session_id: String) -> Result<SessionStyleDna, String> {
    let raw = state.db.lock().map_err(|_| "DB lock")?.get_session_style_dna(&session_id)?;
    Ok(raw
        .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
        .unwrap_or_default())
}

fn recompute_session_style_matches(guard: &StudioDb, session_id: &str, dna: &SessionStyleDna) {
    if !dna.enabled {
        return;
    }
    let (_, anchor_path, _) = load_session_dna_and_anchor_path(guard, session_id);
    if let Ok(takes) = guard.list_takes(Some(session_id)) {
        for t in takes {
            if let Some(fp) = t.file_path.as_deref() {
                if let Ok(bytes) = fs::read(fp) {
                    if let Some(sm) = compute_and_format_style_match(&bytes, t.bpm, Some(dna), anchor_path.as_deref()) {
                        let _ = guard.update_take_style_match(&t.id, &sm);
                    }
                }
            }
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
fn save_session_style_dna(
    state: State<'_, AppState>,
    session_id: String,
    mut dna: SessionStyleDna,
) -> Result<SessionStyleDna, String> {
    let min_b = dna.bpm_min.clamp(40, 240);
    let max_b = dna.bpm_max.clamp(40, 240);
    dna.bpm_min = min_b.min(max_b);
    dna.bpm_max = min_b.max(max_b);
    dna.style_strength = dna.style_strength.clamp(0, 100);

    let json_str = serde_json::to_string(&dna).map_err(|e| e.to_string())?;
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    guard.save_session_style_dna(&session_id, &json_str)?;
    recompute_session_style_matches(&guard, &session_id, &dna);
    Ok(dna)
}

#[tauri::command(rename_all = "snake_case")]
fn extract_style_dna_from_take(state: State<'_, AppState>, take_id: String) -> Result<SessionStyleDna, String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    let take = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
    let mut dna = guard
        .get_session_style_dna(&take.session_id)?
        .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
        .unwrap_or_default();

    let detected_key = take
        .file_path
        .as_deref()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| extract_audio_fingerprint(&b))
        .map(|fp| fp.estimated_key)
        .unwrap_or_else(|| dna.musical_key.clone());

    dna.enabled = true;
    dna.genre = take.genre.clone();
    dna.mood = take.mood.clone();
    dna.musical_key = detected_key;
    dna.bpm_min = (take.bpm - 8).max(40);
    dna.bpm_max = (take.bpm + 8).min(240);
    dna.vocal_persona = take.vocal_mode.clone();
    dna.vocal_language = take.vocal_language.clone();
    if !dna.anchor_take_ids.contains(&take.id) {
        dna.anchor_take_ids.insert(0, take.id.clone());
        dna.anchor_take_ids.truncate(3);
    }

    let json_str = serde_json::to_string(&dna).map_err(|e| e.to_string())?;
    guard.save_session_style_dna(&take.session_id, &json_str)?;
    recompute_session_style_matches(&guard, &take.session_id, &dna);
    Ok(dna)
}

#[tauri::command(rename_all = "snake_case")]
fn pin_style_anchor(
    state: State<'_, AppState>,
    session_id: String,
    take_id: String,
    pinned: bool,
) -> Result<SessionStyleDna, String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    let mut dna = guard
        .get_session_style_dna(&session_id)?
        .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
        .unwrap_or_default();

    if pinned {
        if !dna.anchor_take_ids.contains(&take_id) {
            dna.anchor_take_ids.push(take_id);
            if dna.anchor_take_ids.len() > 3 {
                dna.anchor_take_ids.remove(0);
            }
        }
        dna.enabled = true;
    } else {
        dna.anchor_take_ids.retain(|id| id != &take_id);
    }
    let json_str = serde_json::to_string(&dna).map_err(|e| e.to_string())?;
    guard.save_session_style_dna(&session_id, &json_str)?;
    recompute_session_style_matches(&guard, &session_id, &dna);
    Ok(dna)
}

fn insert_derived_take(
    state: &State<'_, AppState>,
    parent: &TakeRecord,
    title_suffix_en: &str,
    title_suffix_cs: &str,
    role: &str,
    out: audio::TrimmedCutOutput,
    new_seed: i64,
    note_prompt: &str,
) -> Result<TakeRecord, String> {
    let new_id = format!("take_{}", Uuid::new_v4());
    let now = Utc::now().to_rfc3339();
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    let (dna, anchor_path, _) = load_session_dna_and_anchor_path(&guard, &parent.session_id);
    let style_match_json = fs::read(&out.file_path)
        .ok()
        .and_then(|b| compute_and_format_style_match(&b, parent.bpm, dna.as_ref(), anchor_path.as_deref()));

    let take = TakeRecord {
        id: new_id,
        session_id: parent.session_id.clone(),
        parent_take_id: Some(parent.id.clone()),
        title_en: format!("{} ({title_suffix_en})", parent.title_en),
        title_cs: format!("{} ({title_suffix_cs})", parent.title_cs),
        prompt: note_prompt.to_string(),
        lyrics: parent.lyrics.clone(),
        genre: parent.genre.clone(),
        mood: parent.mood.clone(),
        tags: parent.tags.clone(),
        bpm: parent.bpm,
        duration_sec: out.duration_sec,
        duration_bucket: out.duration_bucket,
        vocal_mode: parent.vocal_mode.clone(),
        vocal_language: parent.vocal_language.clone(),
        voiceover_safe: parent.voiceover_safe,
        seed: new_seed,
        provider_id: parent.provider_id.clone(),
        provider_origin: parent.provider_origin.clone(),
        model_revision: parent.model_revision.clone(),
        status: "ready".to_string(),
        progress_pct: 100,
        phase: "ready".to_string(),
        error_message: None,
        external_job_id: None,
        file_path: Some(out.file_path),
        audio_format: "wav".to_string(),
        file_bytes: out.file_bytes,
        sha256: Some(out.sha256),
        peaks_hex: Some(out.peaks_hex),
        qa_json: serde_json::to_string(&out.qa).ok(),
        approved: false,
        published_track_id: None,
        review_status: None,
        style_match_json,
        take_role: role.to_string(),
        created_at: now.clone(),
        updated_at: now,
    };
    guard.insert_take(&take)?;
    Ok(take)
}

#[tauri::command(rename_all = "snake_case")]
fn inpaint_take(
    state: State<'_, AppState>,
    take_id: String,
    start_sec: f64,
    end_sec: f64,
    prompt: String,
) -> Result<TakeRecord, String> {
    let (parent, musical_key) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let key = guard
            .get_session_style_dna(&p.session_id)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
            .map(|d| d.musical_key);
        (p, key)
    };
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let new_seed = (Uuid::new_v4().as_u128() % 900_000 + 100_000) as i64;
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_inp_{}.wav", Uuid::new_v4()));
    let out = inpaint_wav_native(
        std::path::Path::new(&src),
        &dst,
        start_sec,
        end_sec,
        &prompt,
        musical_key.as_deref(),
        parent.bpm,
        new_seed as u32,
        &parent.model_revision,
        &format!("inp_{}", Uuid::new_v4()),
    )?;
    insert_derived_take(
        &state,
        &parent,
        &format!("Inpaint {:.0}-{:.0}s", start_sec, end_sec),
        &format!("Přegenerováno {:.0}-{:.0}s", start_sec, end_sec),
        &parent.take_role,
        out,
        new_seed,
        &format!("Inpaint [{start_sec:.1}s–{end_sec:.1}s]: {prompt}"),
    )
}

#[tauri::command(rename_all = "snake_case")]
fn extend_take(
    state: State<'_, AppState>,
    take_id: String,
    add_sec: i32,
    outro_mode: bool,
    prompt: String,
) -> Result<TakeRecord, String> {
    let (parent, musical_key) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let key = guard
            .get_session_style_dna(&p.session_id)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
            .map(|d| d.musical_key);
        (p, key)
    };
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let new_seed = (Uuid::new_v4().as_u128() % 900_000 + 100_000) as i64;
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_ext_{}.wav", Uuid::new_v4()));
    let out = extend_wav_native(
        std::path::Path::new(&src),
        &dst,
        add_sec,
        outro_mode,
        &prompt,
        musical_key.as_deref(),
        parent.bpm,
        new_seed as u32,
        &parent.model_revision,
        &format!("ext_{}", Uuid::new_v4()),
    )?;
    let (en, cs, role) = if outro_mode {
        (format!("Outro +{add_sec}s"), format!("Outro +{add_sec}s"), "outro")
    } else {
        (format!("Extended +{add_sec}s"), format!("Prodlouženo +{add_sec}s"), parent.take_role.as_str())
    };
    insert_derived_take(&state, &parent, &en, &cs, role, out, new_seed, &prompt)
}

#[tauri::command(rename_all = "snake_case")]
fn create_seamless_loop(
    state: State<'_, AppState>,
    take_id: String,
    crossfade_sec: Option<f64>,
) -> Result<TakeRecord, String> {
    let parent = state.db.lock().map_err(|_| "DB lock")?.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let xfade = crossfade_sec.unwrap_or(1.5);
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_loop_{}.wav", Uuid::new_v4()));
    let out = make_seamless_loop_wav(
        std::path::Path::new(&src),
        &dst,
        xfade,
        &parent.model_revision,
        &format!("loop_{}", Uuid::new_v4()),
    )?;
    insert_derived_take(
        &state,
        &parent,
        "Seamless Loop",
        "Bezešvá smyčka",
        &parent.take_role,
        out,
        parent.seed,
        &parent.prompt,
    )
}

#[tauri::command(rename_all = "snake_case")]
fn apply_mastering_chain(
    state: State<'_, AppState>,
    take_id: String,
    target_lufs: f64,
    voiceover_pocket: bool,
    warmth_eq: bool,
    fade_in_sec: Option<f64>,
    fade_out_sec: Option<f64>,
) -> Result<TakeRecord, String> {
    let parent = state.db.lock().map_err(|_| "DB lock")?.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_mst_{}.wav", Uuid::new_v4()));
    let out = apply_mastering_chain_wav(
        std::path::Path::new(&src),
        &dst,
        target_lufs,
        voiceover_pocket,
        warmth_eq,
        fade_in_sec.unwrap_or(0.15),
        fade_out_sec.unwrap_or(0.8),
        &parent.model_revision,
        &format!("mst_{}", Uuid::new_v4()),
    )?;
    let label_en = if voiceover_pocket {
        format!("Master {target_lufs:.0} LUFS VO")
    } else {
        format!("Master {target_lufs:.0} LUFS")
    };
    insert_derived_take(&state, &parent, &label_en, &label_en, &parent.take_role, out, parent.seed, &parent.prompt)
}

#[tauri::command(rename_all = "snake_case")]
fn separate_take_stems(state: State<'_, AppState>, take_id: String) -> Result<Vec<StemFileOutput>, String> {
    let parent = state.db.lock().map_err(|_| "DB lock")?.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let stems_dir = state.media_dir.join(&parent.session_id).join("stems").join(&parent.id);
    separate_stems_wav(
        std::path::Path::new(&src),
        &stems_dir,
        &parent.model_revision,
        &format!("stems_{}", parent.id),
    )
}

#[tauri::command(rename_all = "snake_case")]
fn export_project_sound_pack(
    state: State<'_, AppState>,
    session_id: String,
    only_kept: bool,
    normalize_lufs: Option<f64>,
    voiceover_pocket: bool,
) -> Result<ProjectPackResult, String> {
    let (session, takes, dna) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let s = guard.get_session(&session_id)?.ok_or("Session nenalezena.")?;
        let t = guard.list_takes(Some(&session_id))?;
        let d: Option<SessionStyleDna> = s.style_dna_json.as_deref().and_then(|j| serde_json::from_str(j).ok());
        (s, t, d)
    };

    let selected: Vec<TakeRecord> = takes
        .into_iter()
        .filter(|t| t.file_path.is_some() && (!only_kept || t.approved))
        .collect();
    if selected.is_empty() {
        return Err("V projektu nejsou žádné odpovídající skladby k exportu.".to_string());
    }

    let safe_name: String = session
        .title
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let downloads = dirs::download_dir().unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")));
    let out_dir = downloads.join(format!("LocalioSound_Pack_{}_{}", safe_name.trim_matches('_'), &Utc::now().format("%Y%m%d_%H%M%S")));
    fs::create_dir_all(&out_dir).map_err(|e| format!("Nelze vytvořit exportní složku: {e}"))?;

    let mut manifest_tracks = Vec::new();
    for (idx, t) in selected.iter().enumerate() {
        let src = std::path::Path::new(t.file_path.as_ref().unwrap());
        let file_name = format!("{:02}_{}_{}.wav", idx + 1, t.take_role, &t.id[..t.id.len().min(10)]);
        let dst = out_dir.join(&file_name);
        if let Some(target_lufs) = normalize_lufs {
            let _ = apply_mastering_chain_wav(
                src,
                &dst,
                target_lufs,
                voiceover_pocket,
                false,
                0.05,
                0.35,
                &t.model_revision,
                &format!("pack_{}", t.id),
            )?;
        } else {
            fs::copy(src, &dst).map_err(|e| e.to_string())?;
        }
        manifest_tracks.push(serde_json::json!({
            "file": file_name,
            "id": t.id,
            "title_en": t.title_en,
            "title_cs": t.title_cs,
            "role": t.take_role,
            "bpm": t.bpm,
            "duration_sec": t.duration_sec,
            "seed": t.seed,
            "genre": t.genre,
            "mood": t.mood,
            "model_revision": t.model_revision,
            "ai_act_art50": true,
            "style_match": t.style_match_json.as_deref().and_then(|s| serde_json::from_str::<Value>(s).ok()),
        }));
    }

    let manifest_path = out_dir.join("manifest.json");
    let manifest = serde_json::json!({
        "schema_version": 1,
        "exported_at": Utc::now().to_rfc3339(),
        "session_title": session.title,
        "normalized_lufs": normalize_lufs,
        "voiceover_pocket": voiceover_pocket,
        "style_dna": dna,
        "tracks": manifest_tracks,
    });
    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    Ok(ProjectPackResult {
        output_dir: out_dir.to_string_lossy().to_string(),
        track_count: manifest_tracks.len(),
        manifest_path: manifest_path.to_string_lossy().to_string(),
    })
}

fn resolve_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("LocalioSound")
}

#[tauri::command(rename_all = "snake_case")]
fn get_app_update_info() -> Result<updater::AppUpdateCheckResult, String> {
    Ok(updater::current_update_info())
}

#[tauri::command(rename_all = "snake_case")]
async fn check_app_update(app: tauri::AppHandle) -> Result<updater::AppUpdateCheckResult, String> {
    updater::check_update(&app).await
}

#[tauri::command(rename_all = "snake_case")]
async fn install_app_update(app: tauri::AppHandle) -> Result<String, String> {
    updater::download_and_install_update(&app).await
}

fn main() {
    let data_dir = resolve_data_dir();
    let db_path = data_dir.join("studio.db");
    let media_dir = data_dir.join("media");
    let _ = fs::create_dir_all(&media_dir);

    let db = StudioDb::open(&db_path).expect("failed to initialize LocalioSound Studio SQLite database");
    let cloud_url = std::env::var("LOCALIOSOUND_CLOUD_URL")
        .unwrap_or_else(|_| DEFAULT_CLOUD_URL.to_string());

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            db: Mutex::new(db),
            http: build_safe_http_client(),
            media_dir,
            cloud_url,
        })
        .invoke_handler(tauri::generate_handler![
            list_sessions,
            create_session,
            update_session,
            delete_session,
            list_takes,
            generate_track,
            update_take,
            approve_take,
            delete_take,
            create_social_cut,
            delete_cut,
            list_cuts,
            list_providers,
            save_provider,
            delete_provider,
            test_provider,
            get_provider_credits,
            set_provider_secret,
            delete_provider_secret,
            export_provider_blueprint,
            import_provider_blueprint,
            list_llms,
            save_llm,
            delete_llm,
            test_llm,
            copilot_enhance_prompt,
            copilot_draft_lyrics,
            copilot_suggest_metadata,
            auth_begin_pkce,
            get_cloud_url,
            open_external_url,
            list_desktop_devices,
            revoke_desktop_device_cmd,
            fetch_my_desktop_tracks_cmd,
            download_authed_audio,
            retry_upload_item,
            auth_exchange_code,
            auth_logout,
            account_me,
            publish_track,
            list_upload_queue,
            fetch_cloud_library_cmd,
            curator_list_queue,
            curator_review_track,
            curator_revoke_track,
            get_storage_stats,
            cleanup_unapproved_takes,
            get_app_setting,
            set_app_setting,
            check_media_tools,
            probe_local_video,
            pick_local_video,
            render_offline_video_mix,
            reveal_in_finder,
            export_take_copy,
            get_session_style_dna,
            save_session_style_dna,
            extract_style_dna_from_take,
            pin_style_anchor,
            inpaint_take,
            extend_take,
            create_seamless_loop,
            apply_mastering_chain,
            separate_take_stems,
            export_project_sound_pack,
            get_app_update_info,
            check_app_update,
            install_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while building LocalioSound Studio desktop app");
}
