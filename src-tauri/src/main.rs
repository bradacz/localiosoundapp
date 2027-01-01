#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_assist;
#[cfg(test)]
mod audit_tests;
mod app_info;
mod audio;
mod backup;
mod colab;
mod db;
mod mcp;
mod media;
mod menu;
mod producer_agent;
mod prototypes;
mod providers;
mod secrets;
mod studio_audio;
mod style;
mod sync;
mod updater;
mod video_studio;
mod voice;
mod voice_commands;
mod voice_db;

use audio::{
    analyze_wav_qa, apply_mastering_chain_wav_with_provenance, classify_duration_bucket,
    compute_bytes_sha256, compute_file_sha256, ensure_wav_ai_act_metadata,
    extend_wav_native_with_provenance, extract_wav_peaks_hex, has_ai_act_marker,
    inpaint_wav_native_with_provenance, is_valid_pcm_wav,
    make_seamless_loop_wav_with_provenance, parse_wav_pcm_stereo_f64,
    separate_stems_wav_with_provenance, sniff_audio_format, trim_wav_cut_with_provenance,
    StemFileOutput, DEFAULT_WAVEFORM_PEAK_BINS,
};
use style::{
    compose_styled_prompt, compute_style_drift, extract_audio_fingerprint, format_dna_for_copilot,
    parse_musical_key, SessionStyleDna,
};
use chrono::Utc;
use ai_assist::{
    analyze_audio_structure, analyze_mastering_advice, analyze_wav_bytes, propose_smart_cuts,
    AudioAnalysisReport, MasteringAdvice, SmartCutCandidate,
};
use db::{
    CollectionRecord, DeleteImpact, DuplicateGroupRecord, GenerationJobRecord, LlmConfigRecord,
    ProductionAnalytics, PromptTemplateRecord, ProviderConfigRecord, SavedFilterRecord,
    SessionRecord, StorageStats, StudioDb, TakeCutRecord, TakeMetadataUpdate, TakeRecord,
    TrashOverview, UploadQueueRecord,
};
use media::{check_media_tools as detect_media_tools, decode_audio_to_pcm_wav_with_ffmpeg, default_video_output_path, execute_offline_video_mix, export_take_copy as do_export_take_copy, pick_local_audio_file, pick_local_video_file, probe_video, reveal_in_finder as do_reveal_in_finder, trim_audio_with_ffmpeg_with_provenance, MediaToolsStatus, VideoMixCommandOptions, VideoMixResult, VideoProbeResult};
use studio_audio::{
    execute_daw_export, import_audio_file, inspect_wav_samples, preview_daw_export,
    render_editor_state_wav, render_multitrack_mix_wav, DawExportOptions, DawExportPlanItem,
    DawExportResult, EditorState, MixerRenderResult, MixerState, WavSampleInfo,
};
use prototypes::{
    compare_backup_archive_with_session, export_localiobuzz_draft_bundle, inspect_local_hardware,
    preview_localiobuzz_draft, ArchiveSyncPreview, LocalHardwareReport, LocalioBuzzDraftPreview,
    LocalioBuzzDraftResult,
};
use video_studio::{
    analyze_video_local, build_video_music_plan, render_accurate_video_preview,
    render_multiclip_video_timeline, AccuratePreviewOptions, AccuratePreviewResult,
    MusicCueSuggestion, VideoAnalysisReport, VideoTimelineState,
};
use providers::custom_http::CustomHttpConfig;
use providers::drivers::{execute_generation, fetch_provider_credits, test_provider_connection};
use providers::llm::{
    detect_cli_agents, draft_lyrics, enhance_prompt, suggest_metadata, test_llm_connection,
    DetectedCliAgent, SuggestedMetadata,
};
use providers::security::{build_safe_http_client, validate_provider_url};
use providers::types::{
    default_distribution_rights, effective_capabilities_for_provider, is_vertex_lyria,
    provider_origin_tag, provider_sends_reference_audio, ConnectionTestResult,
    GenerateTrackRequest, ProviderBlueprint, ProviderCreditsInfo, ProviderKind,
};
use secrets::{get_secret, llm_secret_key, provider_secret_key, secret_status, set_secret, delete_secret, SecretStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use sync::{begin_pkce_auth_loopback, cleanup_staging_for_targets, default_device_name, download_authenticated_audio_to_temp, exchange_pkce_code, fetch_account_me, fetch_cloud_library, fetch_curator_queue, fetch_curator_recent_tracks, fetch_desktop_devices, fetch_my_desktop_tracks, fetch_my_desktop_tracks_by_ids, fetch_my_desktop_tracks_page, get_valid_access_token, logout_desktop_account, open_system_browser, prune_orphaned_upload_staging, publish_to_library, reconcile_local_published_statuses, revoke_curator_track, revoke_desktop_device, submit_curator_review, PkceStartInfo, PublishAttestations, PublishParams, PublishResult, StatusSyncReport};
use tauri::{Emitter, Manager, State};
use uuid::Uuid;

const DEFAULT_CLOUD_URL: &str = "https://localiosound.com";

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) db: std::sync::Arc<Mutex<StudioDb>>,
    pub(crate) http: reqwest::Client,
    pub(crate) media_dir: PathBuf,
    pub(crate) cloud_url: String,
    pub(crate) mcp: std::sync::Arc<mcp::McpRuntime>,
    pub(crate) app_handle: std::sync::Arc<Mutex<Option<tauri::AppHandle>>>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GenerateInput {
    pub(crate) session_id: String,
    pub(crate) parent_take_id: Option<String>,
    pub(crate) provider_id: String,
    pub(crate) title_en: Option<String>,
    pub(crate) title_cs: Option<String>,
    pub(crate) prompt: String,
    pub(crate) lyrics: Option<String>,
    pub(crate) negative_prompt: Option<String>,
    pub(crate) genre: String,
    pub(crate) mood: String,
    pub(crate) bpm: i32,
    pub(crate) duration_sec: i32,
    pub(crate) voice: String,
    pub(crate) vocal_language: String,
    pub(crate) voiceover_safe: bool,
    pub(crate) seed: Option<i64>,
    pub(crate) demo_fallback: Option<bool>,
    pub(crate) musical_key: Option<String>,
    pub(crate) sections_prompt: Option<String>,
    pub(crate) generation_mode: Option<String>,
    pub(crate) energy_level: Option<i32>,
    pub(crate) role_hint: Option<String>,
    pub(crate) seamless_loop: Option<bool>,
    #[serde(default)]
    pub(crate) revision_of_track_id: Option<String>,
    #[serde(default)]
    pub(crate) branch_name: Option<String>,
    #[serde(default)]
    pub(crate) reference_take_id: Option<String>,
    #[serde(default)]
    pub(crate) style_strength_override: Option<i32>,
    #[serde(default)]
    pub(crate) allow_custom_tempo: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SimilarStyleSeed {
    pub(crate) take_id: String,
    pub(crate) title_en: String,
    pub(crate) title_cs: String,
    pub(crate) is_imported: bool,
    pub(crate) source_duration_sec: i32,
    pub(crate) detected_bpm: i32,
    pub(crate) bpm_confidence: f64,
    pub(crate) detected_key: String,
    pub(crate) key_confidence: f64,
    pub(crate) estimated_lufs: f64,
    pub(crate) dynamic_range_db: f64,
    pub(crate) spectral_brightness_hz: f64,
    pub(crate) low_ratio: f64,
    pub(crate) mid_ratio: f64,
    pub(crate) high_ratio: f64,
    pub(crate) suggested_genre: String,
    pub(crate) suggested_mood: String,
    pub(crate) suggested_prompt: String,
    pub(crate) tonal_summary_en: String,
    pub(crate) tonal_summary_cs: String,
    pub(crate) has_audio_file: bool,
}

#[derive(Debug, Clone)]
struct ResolvedReferenceTake {
    file_path: Option<String>,
    is_imported: bool,
}

fn resolve_reference_take(
    db: &StudioDb,
    session_id: &str,
    provider_kind: &ProviderKind,
    provider_model_id: Option<&str>,
    provider_base_url: Option<&str>,
    reference_take_id: Option<&str>,
) -> Result<Option<ResolvedReferenceTake>, String> {
    let ref_id = match reference_take_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => id,
        None => return Ok(None),
    };
    let ref_take = db
        .get_take(ref_id)?
        .filter(|t| t.deleted_at.is_none())
        .ok_or_else(|| "Referenční skladba nebyla nalezena.".to_string())?;
    if ref_take.session_id != session_id {
        return Err(
            "REFERENCE_FOREIGN_SESSION: Referenční skladba nepatří do tohoto projektu.".to_string(),
        );
    }
    let file_path = ref_take.file_path.clone();
    if provider_sends_reference_audio(provider_kind, provider_model_id, provider_base_url) {
        let valid = file_path
            .as_deref()
            .map(|p| std::path::Path::new(p).exists())
            .unwrap_or(false);
        if !valid {
            return Err(
                "REFERENCE_MISSING_MEDIA: Audio soubor referenční skladby chybí na disku."
                    .to_string(),
            );
        }
    }
    let is_imported = ref_take.source_origin_kind == "imported"
        || ref_take.provider_origin.starts_with("import:");
    Ok(Some(ResolvedReferenceTake {
        file_path,
        is_imported,
    }))
}

fn compute_effective_generation_bpm_and_dna(
    requested_bpm: i32,
    requested_key: Option<&str>,
    dna: Option<&SessionStyleDna>,
    allow_custom_tempo: bool,
) -> (i32, Option<SessionStyleDna>) {
    let clamped_req = requested_bpm.clamp(40, 240);
    if !allow_custom_tempo {
        let bpm = if let Some(d) = dna.filter(|x| x.enabled) {
            let min_b = d.bpm_min.clamp(40, 240);
            let max_b = d.bpm_max.clamp(40, 240).max(min_b);
            clamped_req.clamp(min_b, max_b)
        } else {
            clamped_req
        };
        return (bpm, dna.cloned());
    }

    let adjusted_dna = dna.map(|d| {
        let mut cloned = d.clone();
        if cloned.enabled {
            cloned.bpm_min = clamped_req;
            cloned.bpm_max = clamped_req;
            if let Some(k) = requested_key.map(str::trim).filter(|s| !s.is_empty()) {
                cloned.musical_key = k.to_string();
            }
        }
        cloned
    });
    (clamped_req, adjusted_dna)
}

fn build_similar_style_seed_from_wav(
    take: &TakeRecord,
    wav_bytes: Option<&[u8]>,
) -> SimilarStyleSeed {
    let is_imported =
        take.source_origin_kind == "imported" || take.provider_origin.starts_with("import:");
    let analysis = wav_bytes.and_then(|b| analyze_wav_bytes(b).ok());
    let fp = wav_bytes.and_then(extract_audio_fingerprint);

    let (detected_bpm, bpm_confidence) = match analysis.as_ref() {
        Some(a) if a.bpm_confidence >= 0.25 && (40.0..=240.0).contains(&a.estimated_bpm) => {
            (a.estimated_bpm.round() as i32, a.bpm_confidence)
        }
        Some(a) => (take.bpm.clamp(40, 240), a.bpm_confidence),
        None => (take.bpm.clamp(40, 240), 0.0),
    };

    let (raw_key, key_confidence) = match (fp.as_ref(), analysis.as_ref()) {
        (Some(f), _) => (f.estimated_key.as_str(), f.key_confidence),
        (None, Some(a)) => (a.estimated_key.as_str(), a.key_confidence),
        (None, None) => ("Unknown", 0.0),
    };
    let detected_key = if key_confidence >= 0.25 && raw_key != "Unknown" && !raw_key.trim().is_empty()
    {
        raw_key.to_string()
    } else {
        String::new()
    };

    let estimated_lufs = fp.as_ref().map(|f| (f.estimated_lufs * 10.0).round() / 10.0).unwrap_or(-16.0);
    let dynamic_range_db = fp.as_ref().map(|f| (f.dynamic_range_db * 10.0).round() / 10.0).unwrap_or(8.0);
    let spectral_brightness_hz = fp.as_ref().map(|f| f.spectral_brightness_hz).unwrap_or(1100.0);
    let low_ratio = fp.as_ref().map(|f| (f.low_ratio * 100.0).round() / 100.0).unwrap_or(0.35);
    let mid_ratio = fp.as_ref().map(|f| (f.mid_ratio * 100.0).round() / 100.0).unwrap_or(0.45);
    let high_ratio = fp.as_ref().map(|f| (f.high_ratio * 100.0).round() / 100.0).unwrap_or(0.20);

    let (tone_en, tone_cs) = if low_ratio >= 0.45 && high_ratio < 0.20 {
        ("warm bass-heavy dark texture", "teplý basový a tmavší charakter")
    } else if high_ratio >= 0.26 || spectral_brightness_hz >= 1700.0 {
        ("bright crisp modern top-end", "jasný a konkrétní moderní zvuk")
    } else if mid_ratio >= 0.52 {
        ("focused mid-forward melodic balance", "středově čitelný melodický charakter")
    } else {
        ("balanced full-range studio mix", "vyvážený plnorozsahový studiový zvuk")
    };

    let (dyn_en, dyn_cs) = if dynamic_range_db >= 11.0 {
        ("expressive open dynamics", "otevřená živá dynamika")
    } else if dynamic_range_db <= 6.5 {
        ("tight punchy compression", "hutná moderní komprese")
    } else {
        ("smooth controlled dynamics", "plynulá vyrovnaná dynamika")
    };

    let tonal_summary_en = format!("{tone_en}, {dyn_en} ({estimated_lufs:.1} LUFS, DR {dynamic_range_db:.1} dB)");
    let tonal_summary_cs = format!("{tone_cs}, {dyn_cs} ({estimated_lufs:.1} LUFS, DR {dynamic_range_db:.1} dB)");

    let suggested_genre = if !is_imported && take.genre != "import" && !take.genre.trim().is_empty() {
        take.genre.clone()
    } else if detected_bpm <= 84 && dynamic_range_db >= 10.0 {
        "ambient".to_string()
    } else if detected_bpm <= 105 && low_ratio >= 0.40 && high_ratio < 0.22 {
        "lofi".to_string()
    } else if detected_bpm >= 118 && (high_ratio >= 0.25 || dynamic_range_db <= 7.0) {
        "electronic".to_string()
    } else {
        "cinematic".to_string()
    };

    let is_minor_key = if !detected_key.is_empty() {
        parse_musical_key(&detected_key).1
    } else {
        false
    };
    let suggested_mood = if !is_imported && take.mood != "neutral" && !take.mood.trim().is_empty() {
        take.mood.clone()
    } else if detected_bpm >= 122 && dynamic_range_db <= 7.5 {
        "energetic".to_string()
    } else if detected_bpm >= 112 {
        if is_minor_key { "driving".to_string() } else { "warm".to_string() }
    } else if is_minor_key {
        "moody".to_string()
    } else if detected_bpm <= 88 {
        "calm".to_string()
    } else {
        "warm".to_string()
    };

    let prompt_trimmed = take.prompt.trim();
    let is_import_boilerplate = prompt_trimmed.is_empty()
        || prompt_trimmed.to_ascii_lowercase().starts_with("imported local audio");
    let suggested_prompt = if is_imported || is_import_boilerplate {
        let key_clause = if !detected_key.is_empty() {
            format!(", harmonic feel inspired by {detected_key}")
        } else {
            String::new()
        };
        format!(
            "Original {suggested_genre} instrumental track with a {suggested_mood} atmosphere, {tone_en}, {dyn_en}{key_clause}, cohesive arrangement with a clean intro and decisive ending"
        )
    } else {
        let mut base = prompt_trimmed.to_string();
        let lower = base.to_ascii_lowercase();
        if !lower.contains("dynamics") && !lower.contains("texture") {
            base = format!("{base}, {tone_en}, {dyn_en}");
        }
        base
    };

    SimilarStyleSeed {
        take_id: take.id.clone(),
        title_en: take.title_en.clone(),
        title_cs: take.title_cs.clone(),
        is_imported,
        source_duration_sec: take.duration_sec,
        detected_bpm,
        bpm_confidence: (bpm_confidence * 100.0).round() / 100.0,
        detected_key,
        key_confidence: (key_confidence * 100.0).round() / 100.0,
        estimated_lufs,
        dynamic_range_db,
        spectral_brightness_hz,
        low_ratio,
        mid_ratio,
        high_ratio,
        suggested_genre,
        suggested_mood,
        suggested_prompt,
        tonal_summary_en,
        tonal_summary_cs,
        has_audio_file: take.file_path.as_deref().map(|p| std::path::Path::new(p).exists()).unwrap_or(false),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CostEstimate {
    provider_id: String,
    billing_mode: String,
    variants: i32,
    duration_sec: i32,
    amount_per_variant: Option<f64>,
    total_amount: Option<f64>,
    unit: String,
    source: String,
    estimated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
struct GenerateBatchInput {
    #[serde(flatten)]
    base: GenerateInput,
    variants: i32,
    matrix_mode: Option<String>,
    max_batch_credits: Option<f64>,
}

pub(crate) fn estimate_generation_cost(
    provider: &ProviderConfigRecord,
    variants: i32,
    duration_sec: i32,
) -> CostEstimate {
    let v = variants.max(1);
    let billing = provider.capabilities.billing_mode.as_str();
    let (per, total, unit, source) = match billing {
        "local_free" => (Some(0.0), Some(0.0), "local_free", "local_runtime"),
        "localiosound_credits" => (
            Some(1.0),
            Some(v as f64),
            "credits",
            "localiosound_credit_table",
        ),
        _ => (None, None, "unknown", "external_provider_unknown"),
    };
    CostEstimate {
        provider_id: provider.id.clone(),
        billing_mode: billing.to_string(),
        variants: v,
        duration_sec,
        amount_per_variant: per,
        total_amount: total,
        unit: unit.to_string(),
        source: source.to_string(),
        estimated_at: Utc::now().to_rfc3339(),
    }
}

#[derive(Serialize)]
struct ProjectPackResult {
    output_dir: String,
    track_count: usize,
    manifest_path: String,
}

#[derive(Deserialize)]
pub(crate) struct CreateCutInput {
    pub(crate) parent_take_id: String,
    pub(crate) label: String,
    pub(crate) start_sec: f64,
    pub(crate) duration_sec: i32,
    pub(crate) fade_in_sec: Option<f64>,
    pub(crate) fade_out_sec: Option<f64>,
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

#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "snake_case")]
fn update_session(
    state: State<'_, AppState>,
    id: String,
    title: Option<String>,
    description: Option<String>,
    active_provider_id: Option<Option<String>>,
    pinned_video_path: Option<Option<String>>,
    pinned_video_duration_sec: Option<Option<f64>>,
    clear_pinned_video: Option<bool>,
) -> Result<(), String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    if clear_pinned_video.unwrap_or(false)
        || matches!(pinned_video_path.as_ref(), Some(Some(s)) if s.trim().is_empty())
    {
        guard.clear_session_video(&id)?;
        guard.update_session(
            &id,
            title.as_deref(),
            description.as_deref(),
            active_provider_id.as_ref().map(|o| o.as_deref()),
            None,
            None,
        )
    } else {
        guard.update_session(
            &id,
            title.as_deref(),
            description.as_deref(),
            active_provider_id.as_ref().map(|o| o.as_deref()),
            pinned_video_path.as_ref().map(|o| o.as_deref()),
            pinned_video_duration_sec,
        )
    }
}

#[tauri::command]
fn delete_session(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let (paths_to_remove, staging_ids) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let mut paths = Vec::new();
        let mut target_ids = Vec::new();
        if let Ok(takes) = guard.list_takes(Some(&id)) {
            for t in takes {
                target_ids.push(t.id.clone());
                if let Some(fp) = t.file_path {
                    paths.push(fp);
                }
                if let Ok(cuts) = guard.list_cuts(&t.id) {
                    for c in cuts {
                        target_ids.push(c.id);
                        paths.push(c.file_path);
                    }
                }
            }
        }
        guard.delete_session(&id)?;
        (paths, target_ids)
    };
    for p in paths_to_remove {
        let _ = fs::remove_file(p);
    }
    cleanup_staging_for_targets(&state.media_dir, &staging_ids);
    let session_dir = state.media_dir.join(&id);
    if session_dir.exists() {
        let _ = fs::remove_dir_all(session_dir);
    }
    Ok(())
}

// ---------- Takes & Generation ----------

#[tauri::command(rename_all = "snake_case")]
fn list_takes(state: State<'_, AppState>, session_id: Option<String>) -> Result<Vec<TakeRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_takes(session_id.as_deref())
}

pub(crate) fn load_session_dna_and_anchor_path(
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

pub(crate) async fn execute_single_generation(
    state: &AppState,
    input: GenerateInput,
    idempotency_key: Option<String>,
) -> Result<TakeRecord, String> {
    let _session_lease = state.db.lock().map_err(|_| "DB lock")?
        .active_session_lease(&input.session_id)?;
    let (provider, dna, anchor_path, resolved_ref, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard
            .get_provider(&input.provider_id)?
            .ok_or_else(|| "Zvolený AI poskytovatel nebyl nalezen.".to_string())?;
        let (d, ap, _) = load_session_dna_and_anchor_path(&guard, &input.session_id);
        let r = resolve_reference_take(
            &guard,
            &input.session_id,
            &p.kind,
            p.model_id.as_deref(),
            p.base_url.as_deref(),
            input.reference_take_id.as_deref(),
        )?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (p, d, ap, r, ff, fp)
    };

    let take_id = format!("take_{}", Uuid::new_v4());
    let seed = input.seed.unwrap_or_else(|| (Uuid::new_v4().as_u128() % 900_000 + 100_000) as i64);
    let duration_sec = if provider.kind == ProviderKind::LocaliosoundCloud {
        input.duration_sec.clamp(5, 1800)
    } else {
        let min_d = provider.capabilities.min_duration_sec.max(5);
        let max_d = provider.capabilities.max_duration_sec.clamp(30, 1800).max(min_d);
        input.duration_sec.clamp(min_d, max_d)
    };
    let role_hint = input.role_hint.clone().unwrap_or_else(|| "main".to_string());
    let allow_custom_tempo = input.allow_custom_tempo.unwrap_or(false);
    let (bpm, dna_for_prompt) = compute_effective_generation_bpm_and_dna(
        input.bpm,
        input.musical_key.as_deref(),
        dna.as_ref(),
        allow_custom_tempo,
    );
    let effective_key = input
        .musical_key
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| dna.as_ref().filter(|d| d.enabled).map(|d| d.musical_key.clone()));

    let (mut effective_prompt, effective_negative) = compose_styled_prompt(
        &input.prompt,
        dna_for_prompt.as_ref(),
        Some(&role_hint),
        input.sections_prompt.as_deref(),
        input.negative_prompt.as_deref(),
    );

    let has_explicit_ref = resolved_ref.is_some();
    let ref_is_imported = resolved_ref.as_ref().map(|r| r.is_imported).unwrap_or(false);
    let effective_ref_path = resolved_ref
        .as_ref()
        .and_then(|r| r.file_path.clone())
        .or_else(|| {
            if dna.as_ref().map(|d| d.enabled).unwrap_or(false) {
                anchor_path.clone()
            } else {
                None
            }
        });
    let effective_style_strength = input
        .style_strength_override
        .map(|v| (v.clamp(0, 100) as f64) / 100.0)
        .or_else(|| {
            if has_explicit_ref {
                Some(0.65)
            } else {
                dna.as_ref().filter(|d| d.enabled).map(|d| (d.style_strength as f64) / 100.0)
            }
        });

    if has_explicit_ref && !dna_for_prompt.as_ref().map(|d| d.enabled).unwrap_or(false) {
        let lower_prompt = effective_prompt.to_ascii_lowercase();
        let mut hints = Vec::new();
        if !lower_prompt.contains("bpm") {
            hints.push(format!("{bpm} BPM"));
        }
        if let Some(k) = effective_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if !lower_prompt.contains(&k.to_ascii_lowercase()) {
                hints.push(format!("in {k}"));
            }
        }
        if !hints.is_empty() {
            effective_prompt = format!("{effective_prompt}. Target tempo/key: {}", hints.join(", "));
        }
    }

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
        reference_audio_path: effective_ref_path.clone(),
        style_strength: effective_style_strength,
        sections_prompt: input.sections_prompt.clone(),
        generation_mode,
        source_audio_path: None,
        inpaint_start_sec: None,
        inpaint_end_sec: None,
        energy_level: input.energy_level,
        role_hint: Some(role_hint.clone()),
        idempotency_key,
    };

    let output = execute_generation(
        &state.http,
        &provider,
        secret.as_deref(),
        cloud_token.as_deref(),
        &req,
    )
    .await?;

    // P0-5: Reject invalid / non-audio payloads (e.g. HTML error page returned with HTTP 200).
    let detected_fmt = sniff_audio_format(&output.bytes).ok_or_else(|| {
        "Provider returned invalid or unreadable audio data (not WAV/FLAC/MP3/OGG).".to_string()
    })?;

    let final_bytes = if detected_fmt == "wav" && is_valid_pcm_wav(&output.bytes) {
        ensure_wav_ai_act_metadata(&output.bytes, &output.model_revision, &take_id)
    } else {
        output.bytes
    };

    let session_dir = state.media_dir.join(&input.session_id);
    fs::create_dir_all(&session_dir).map_err(|e| format!("Cannot create session media dir: {e}"))?;
    let file_path = session_dir.join(format!("{take_id}.{detected_fmt}"));
    if let Err(e) = fs::write(&file_path, &final_bytes) {
        let _ = fs::remove_file(&file_path);
        return Err(format!("Cannot save audio file: {e}"));
    }

    // Decode non-PCM formats via FFmpeg when available so QA, peaks, and duration are genuinely measured.
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let mut temp_decode_path: Option<PathBuf> = None;
    let analysis_bytes = if detected_fmt == "wav" && is_valid_pcm_wav(&final_bytes) {
        final_bytes.clone()
    } else if let Some(ff_bin) = tools.ffmpeg_path.as_deref() {
        let tmp_wav = std::env::temp_dir().join(format!("ls_qa_{}.wav", Uuid::new_v4()));
        match decode_audio_to_pcm_wav_with_ffmpeg(std::path::Path::new(ff_bin), &file_path, &tmp_wav) {
            Ok(()) => {
                let decoded = fs::read(&tmp_wav).unwrap_or_default();
                temp_decode_path = Some(tmp_wav);
                decoded
            }
            Err(e) => {
                let _ = fs::remove_file(&file_path);
                let _ = fs::remove_file(&tmp_wav);
                return Err(format!("Generated audio failed decoding check: {e}"));
            }
        }
    } else {
        final_bytes.clone()
    };

    // R6: Reject empty/tiny (<0.5s) PCM results instead of falsely storing requested duration_sec.
    let pcm_dur_opt = parse_wav_pcm_stereo_f64(&analysis_bytes)
        .map(|(sr, l, _)| l.len() as f64 / sr as f64);
    if let Some(actual_dur_f64) = pcm_dur_opt {
        if actual_dur_f64 < 0.5 {
            let _ = fs::remove_file(&file_path);
            if let Some(tmp) = temp_decode_path {
                let _ = fs::remove_file(tmp);
            }
            return Err(format!(
                "Generated audio is too short or empty ({actual_dur_f64:.2}s). Minimum duration is 0.5s."
            ));
        }
    }

    let sha256 = compute_bytes_sha256(&final_bytes);
    let peaks_hex = extract_wav_peaks_hex(&analysis_bytes, DEFAULT_WAVEFORM_PEAK_BINS);
    let qa = analyze_wav_qa(&analysis_bytes, duration_sec);
    let style_match_json = compute_and_format_style_match(
        &analysis_bytes,
        bpm,
        dna.as_ref(),
        effective_ref_path.as_deref(),
    );
    if let Some(tmp) = temp_decode_path {
        let _ = fs::remove_file(tmp);
    }

    let measured_dur = pcm_dur_opt
        .map(|d| d.round().max(1.0) as i32)
        .unwrap_or_else(|| {
            if qa.duration_sec > 0.0 {
                qa.duration_sec.round().max(1.0) as i32
            } else {
                duration_sec
            }
        });
    let qa_json = serde_json::to_string(&qa).ok();

    let provider_origin = if output.is_demo {
        "demo:local-synth".to_string()
    } else if provider.distribution_rights == "private_library_only" {
        format!("private:{}", provider_origin_tag(&provider.kind))
    } else {
        provider_origin_tag(&provider.kind).to_string()
    };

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
        tags: {
            let mut tags = vec!["desktop".to_string()];
            if has_explicit_ref {
                tags.push("similar-style".to_string());
            }
            if ref_is_imported {
                tags.push("inspired-by-import".to_string());
            }
            tags
        },
        bpm,
        duration_sec: measured_dur,
        requested_duration_sec: Some(duration_sec),
        duration_bucket: classify_duration_bucket(measured_dur).to_string(),
        vocal_mode: if input.voice == "instrumental" { "instrumental" } else { "vocals" }.to_string(),
        vocal_language: input.vocal_language,
        voiceover_safe: input.voiceover_safe,
        seed,
        provider_id: provider.id,
        provider_origin,
        model_revision: output.model_revision,
        status: "ready".to_string(),
        progress_pct: 100,
        phase: "ready".to_string(),
        error_message: None,
        external_job_id: output.external_job_id,
        file_path: Some(file_path.to_string_lossy().to_string()),
        audio_format: detected_fmt.to_string(),
        file_bytes: final_bytes.len() as i64,
        sha256: Some(sha256),
        peaks_hex: Some(peaks_hex),
        qa_json,
        approved: false,
        published_track_id: None,
        review_status: None,
        published_visibility: None,
        review_note: None,
        reviewed_at: None,
        verified_at: None,
        verified_account_id: None,
        deleted_at: None,
        style_match_json,
        take_role: role_hint,
        branch_name: input.branch_name.filter(|s| !s.trim().is_empty()),
        user_notes: None,
        rating: None,
        color_label: None,
        revision_of_track_id: input.revision_of_track_id.filter(|s| !s.trim().is_empty()),
        original_file_path: None,
        mix_sources: vec![],
        source_origin_kind: "generated".to_string(),
        created_at: now.clone(),
        updated_at: now,
    };

    if let Err(e) = state.db.lock().map_err(|_| "DB lock".to_string())
        .and_then(|db| db.insert_take(&record))
    {
        let _ = fs::remove_file(&file_path);
        return Err(e);
    }
    Ok(record)
}

#[tauri::command]
async fn generate_track(state: State<'_, AppState>, input: GenerateInput) -> Result<TakeRecord, String> {
    execute_single_generation(&state, input, None).await
}

#[allow(clippy::too_many_arguments)]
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
    state.db.lock().map_err(|_| "DB lock")?.update_take_metadata(
        &id,
        TakeMetadataUpdate {
            title_en: &title_en,
            title_cs: &title_cs,
            genre: &genre,
            mood: &mood,
            tags: &tags,
            voiceover_safe,
        },
    )
}

#[tauri::command]
fn approve_take(state: State<'_, AppState>, id: String, approved: bool) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.set_take_approved(&id, approved)
}

#[tauri::command]
fn delete_take(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let (session_id, paths, staging_ids, updated_dna) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let mut target_ids = vec![id.clone()];
        if let Ok(cuts) = guard.list_cuts(&id) {
            for c in cuts {
                target_ids.push(c.id);
            }
        }
        let (sid, paths) = guard.delete_take_with_media(&id)?;
        let mut dna_opt: Option<SessionStyleDna> = None;
        if let Some(s) = sid.as_deref() {
            if let Ok(Some(raw_dna)) = guard.get_session_style_dna(s) {
                if let Ok(mut dna) = serde_json::from_str::<SessionStyleDna>(&raw_dna) {
                    let before = dna.anchor_take_ids.len();
                    dna.anchor_take_ids.retain(|aid| aid != &id);
                    if dna.anchor_take_ids.len() != before {
                        if let Ok(js) = serde_json::to_string(&dna) {
                            let _ = guard.save_session_style_dna(s, &js);
                        }
                        dna_opt = Some(dna);
                    }
                }
            }
        }
        (sid, paths, target_ids, dna_opt)
    };
    if let (Some(sid), Some(dna)) = (session_id.as_deref(), updated_dna.as_ref()) {
        recompute_session_style_matches(&state.db, sid, dna);
    }
    for path in paths {
        let _ = fs::remove_file(path);
    }
    cleanup_staging_for_targets(&state.media_dir, &staging_ids);
    if let Some(sid) = session_id {
        let stems_dir = state.media_dir.join(sid).join("stems").join(&id);
        if stems_dir.exists() {
            let _ = fs::remove_dir_all(stems_dir);
        }
    }
    Ok(())
}

// ---------- Social Cuts ----------

pub(crate) fn create_social_cut_core(state: &AppState, input: CreateCutInput) -> Result<TakeCutRecord, String> {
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

    let embed_ai_act =
        !parent.provider_origin.starts_with("import:") && parent.source_origin_kind != "imported";

    let trimmed = match trim_wav_cut_with_provenance(
        PathBuf::from(&source_path).as_path(),
        &target_path,
        input.start_sec,
        input.duration_sec,
        fade_in,
        fade_out,
        &parent.model_revision,
        &cut_id,
        embed_ai_act,
    ) {
        Ok(res) => res,
        Err(wav_err) => {
            let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
            let ff_bin = tools
                .ffmpeg_path
                .ok_or_else(|| format!("{wav_err} (Pro FLAC/MP3 výřez nainstalujte FFmpeg: brew install ffmpeg)"))?;
            trim_audio_with_ffmpeg_with_provenance(
                std::path::Path::new(&ff_bin),
                std::path::Path::new(&source_path),
                &target_path,
                input.start_sec,
                input.duration_sec,
                fade_in,
                fade_out,
                &parent.model_revision,
                &cut_id,
                embed_ai_act,
            )?;
            let out_bytes = fs::read(&target_path).map_err(|e| e.to_string())?;
            let actual_dur_f64 = match parse_wav_pcm_stereo_f64(&out_bytes) {
                Some((sr, l, _)) => l.len() as f64 / sr as f64,
                None => {
                    let _ = fs::remove_file(&target_path);
                    return Err("FFmpeg cut produced invalid or empty audio.".to_string());
                }
            };
            if actual_dur_f64 < 0.25 {
                let _ = fs::remove_file(&target_path);
                return Err("Selected cut range is empty or past the end of the source audio.".to_string());
            }
            let sha256 = compute_file_sha256(&target_path)?;
            let peaks_hex = extract_wav_peaks_hex(&out_bytes, DEFAULT_WAVEFORM_PEAK_BINS);
            let actual_dur_sec = actual_dur_f64.round().max(1.0) as i32;
            let qa = analyze_wav_qa(&out_bytes, actual_dur_sec);
            audio::TrimmedCutOutput {
                file_path: target_path.to_string_lossy().to_string(),
                file_bytes: out_bytes.len() as i64,
                sha256,
                peaks_hex,
                duration_sec: actual_dur_sec,
                duration_bucket: classify_duration_bucket(actual_dur_sec).to_string(),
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
        published_visibility: None,
        review_note: None,
        reviewed_at: None,
        verified_at: None,
        verified_account_id: None,
        deleted_at: None,
        created_at: Utc::now().to_rfc3339(),
    };
    state.db.lock().map_err(|_| "DB lock")?.insert_cut(&cut)?;
    Ok(cut)
}

#[tauri::command]
fn create_social_cut(state: State<'_, AppState>, input: CreateCutInput) -> Result<TakeCutRecord, String> {
    create_social_cut_core(state.inner(), input)
}

#[tauri::command]
fn delete_cut(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let fp = state.db.lock().map_err(|_| "DB lock")?.delete_cut(&id)?;
    if let Some(path) = fp {
        let _ = fs::remove_file(path);
    }
    cleanup_staging_for_targets(&state.media_dir, &[id]);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
fn list_cuts(state: State<'_, AppState>, parent_take_id: String) -> Result<Vec<TakeCutRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_cuts(&parent_take_id)
}

#[tauri::command]
fn list_all_cuts(state: State<'_, AppState>) -> Result<Vec<TakeCutRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_all_cuts()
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
    if matches!(input.kind, ProviderKind::CustomHttp | ProviderKind::SunoGateway) {
        let parsed_cfg: CustomHttpConfig = serde_json::from_str(&cfg_json)
            .map_err(|e| format!("Invalid Custom HTTP config JSON: {e}"))?;
        let is_local = parsed_cfg.is_local.unwrap_or(false);
        if let Some(sub) = parsed_cfg.submit_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let _ = validate_provider_url(sub, is_local, None)?;
        }
    }
    let (effective_base_url, allowed_host) = if id == "prov_localiosound_cloud" || input.kind == ProviderKind::LocaliosoundCloud {
        (Some(state.cloud_url.clone()), extract_host(Some(&state.cloud_url)))
    } else if input.kind == ProviderKind::GoogleLyria
        && !is_vertex_lyria(input.model_id.as_deref(), input.base_url.as_deref())
        && input.base_url.as_deref().map(str::trim).unwrap_or("").is_empty()
    {
        let gemini_url = "https://generativelanguage.googleapis.com".to_string();
        (Some(gemini_url), Some("generativelanguage.googleapis.com".to_string()))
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

    let capabilities = effective_capabilities_for_provider(
        &input.kind,
        input.model_id.as_deref(),
        effective_base_url.as_deref(),
        &cfg_json,
        None,
    );
    let record = ProviderConfigRecord {
        id: id.clone(),
        capabilities,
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

fn scrub_sensitive_json(v: &mut Value) {
    match v {
        Value::Object(map) => {
            map.retain(|k, _| {
                let lk = k.to_ascii_lowercase();
                !(lk.contains("key")
                    || lk.contains("secret")
                    || lk.contains("token")
                    || lk.contains("password")
                    || lk.contains("authorization"))
            });
            for val in map.values_mut() {
                scrub_sensitive_json(val);
            }
        }
        Value::Array(arr) => {
            for val in arr.iter_mut() {
                scrub_sensitive_json(val);
            }
        }
        _ => {}
    }
}

#[tauri::command]
fn export_provider_blueprint(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let p = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_provider(&id)?
        .ok_or("Provider nenalezen.")?;
    let scrubbed_config = match serde_json::from_str::<Value>(&p.config_json) {
        Ok(mut val) => {
            scrub_sensitive_json(&mut val);
            serde_json::to_string(&val).unwrap_or_else(|_| "{}".to_string())
        }
        Err(_) => "{}".to_string(),
    };
    let blueprint = ProviderBlueprint {
        schema_version: 1,
        kind: p.kind,
        name: p.name,
        base_url: p.base_url,
        model_id: p.model_id,
        endpoint_id: p.endpoint_id,
        distribution_rights: p.distribution_rights,
        config_json: scrubbed_config,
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
    let capabilities = effective_capabilities_for_provider(
        &bp.kind,
        bp.model_id.as_deref(),
        bp.base_url.as_deref(),
        &bp.config_json,
        Some(bp.capabilities),
    );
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
        capabilities,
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
async fn detect_cli_agents_cmd() -> Result<Vec<DetectedCliAgent>, String> {
    Ok(detect_cli_agents().await)
}

#[tauri::command(rename_all = "snake_case")]
fn export_voice_lora_colab_cmd(
    state: State<'_, AppState>,
    voice_profile_id: String,
) -> Result<colab::ColabExportResult, String> {
    let (profile, latest_job) = {
        let db = state.db.lock().map_err(|_| "DB lock")?;
        let profile = db
            .get_voice_profile(&voice_profile_id)?
            .ok_or_else(|| "Voice profile not found.".to_string())?;
        let latest_job = db
            .list_voice_training_jobs(Some(&voice_profile_id))?
            .into_iter()
            .next();
        (profile, latest_job)
    };
    let out_root = dirs::audio_dir()
        .or_else(dirs::download_dir)
        .unwrap_or_else(|| state.media_dir.clone())
        .join("LocalioSound Colab");
    colab::export_voice_lora_colab(&profile, latest_job.as_ref(), &out_root)
}

#[tauri::command(rename_all = "snake_case")]
fn pick_colab_file_cmd(mode: Option<String>) -> Result<Option<String>, String> {
    let is_checkpoint = mode.as_deref() == Some("checkpoint");
    #[cfg(target_os = "macos")]
    {
        let prompt = if is_checkpoint {
            "Select Colab Voice Checkpoint (.zip, .pt, .safetensors)"
        } else {
            "Select Colab rendered_segments.zip"
        };
        let types = if is_checkpoint {
            "{\"public.zip-archive\", \"zip\", \"pt\", \"pth\", \"safetensors\", \"ckpt\"}"
        } else {
            "{\"public.zip-archive\", \"zip\"}"
        };
        let script = format!("POSIX path of (choose file of type {types} with prompt \"{prompt}\")");
        let out = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Ok(None);
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Ok(if s.is_empty() { None } else { Some(s) });
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let filter = if is_checkpoint {
            "Colab Checkpoints (*.zip;*.pt;*.safetensors;*.ckpt)|*.zip;*.pt;*.safetensors;*.ckpt|All files (*.*)|*.*"
        } else {
            "Colab ZIP (*.zip)|*.zip|All files (*.*)|*.*"
        };
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Select Colab Output'; $d.Filter = '{filter}'; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.FileName }}"
        );
        let out = std::process::Command::new("powershell")
            .creation_flags(0x0800_0000)
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Ok(if s.is_empty() { None } else { Some(s) });
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let filter = if is_checkpoint {
            "--file-filter=*.zip *.pt *.safetensors *.ckpt"
        } else {
            "--file-filter=*.zip"
        };
        let out = std::process::Command::new("zenity")
            .args(["--file-selection", "--title=Select Colab Output", filter])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Ok(None);
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Ok(if s.is_empty() { None } else { Some(s) })
    }
}

#[tauri::command(rename_all = "snake_case")]
fn import_voice_colab_checkpoint_cmd(
    state: State<'_, AppState>,
    voice_profile_id: String,
    file_path: String,
) -> Result<colab::ColabCheckpointImportResult, String> {
    let db = state.db.lock().map_err(|_| "DB lock")?;
    colab::import_voice_colab_checkpoint(
        &db,
        &state.media_dir,
        &voice_profile_id,
        std::path::Path::new(&file_path),
    )
}

#[tauri::command(rename_all = "snake_case")]
fn export_audiobook_colab_cmd(
    state: State<'_, AppState>,
    project_id: String,
    engine_preset: Option<String>,
) -> Result<colab::ColabExportResult, String> {
    let (project, chapters, segments, profiles) = {
        let db = state.db.lock().map_err(|_| "DB lock")?;
        let project = db
            .get_speech_project(&project_id)?
            .ok_or_else(|| "Audiobook project not found.".to_string())?;
        let chapters = db.list_speech_chapters(&project_id)?;
        let segments = db.list_speech_segments(&project_id)?;
        let profiles = db.list_voice_profiles()?;
        (project, chapters, segments, profiles)
    };
    let out_root = dirs::audio_dir()
        .or_else(dirs::download_dir)
        .unwrap_or_else(|| state.media_dir.clone())
        .join("LocalioSound Colab");
    colab::export_audiobook_colab(
        &project,
        &chapters,
        &segments,
        &profiles,
        engine_preset.as_deref().unwrap_or("chatterbox"),
        &out_root,
    )
}

#[tauri::command(rename_all = "snake_case")]
fn import_audiobook_colab_wavs_cmd(
    state: State<'_, AppState>,
    project_id: String,
    archive_path: String,
) -> Result<colab::ColabAudiobookImportResult, String> {
    let db = state.db.lock().map_err(|_| "DB lock")?;
    colab::import_audiobook_colab_wavs(
        &db,
        &state.media_dir,
        &project_id,
        std::path::Path::new(&archive_path),
    )
}

#[tauri::command(rename_all = "snake_case")]
async fn producer_agent_chat_cmd(
    state: State<'_, AppState>,
    message: String,
    history: Vec<producer_agent::ProducerChatTurn>,
    llm_id: Option<String>,
    active_section: String,
    active_session_id: Option<String>,
    active_speech_project_id: Option<String>,
    lang: String,
) -> Result<producer_agent::ProducerChatResponse, String> {
    let (cfg, studio_context) = {
        let db = state.db.lock().map_err(|_| "DB lock")?;
        let list = db.list_llms()?;
        let found = match llm_id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(id) => list.into_iter().find(|l| l.id == id),
            None => list
                .iter()
                .find(|l| l.is_default && l.enabled)
                .or_else(|| list.iter().find(|l| l.enabled))
                .cloned(),
        }
        .ok_or_else(|| {
            "Configure a Co-pilot LLM or CLI Agent (Antigravity, Gemini CLI, Claude Code, Codex, Ollama) in AI Engine Hub first."
                .to_string()
        })?;
        let ctx = producer_agent::build_studio_context_summary(
            &db,
            &active_section,
            active_session_id.as_deref(),
            active_speech_project_id.as_deref(),
        );
        (found, ctx)
    };
    let secret = get_secret(&llm_secret_key(&cfg.id)).ok().flatten();
    producer_agent::run_producer_agent_chat(
        &state.http,
        &cfg,
        secret.as_deref(),
        &studio_context,
        &history,
        &message,
        &lang,
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn execute_producer_action_cmd(
    state: State<'_, AppState>,
    action: String,
    payload: serde_json::Value,
    llm_id: Option<String>,
) -> Result<producer_agent::ProducerActionExecutionResult, String> {
    let llm_opt = {
        let db = state.db.lock().map_err(|_| "DB lock")?;
        let list = db.list_llms()?;
        match llm_id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(id) => list.into_iter().find(|l| l.id == id),
            None => list
                .iter()
                .find(|l| l.is_default && l.enabled)
                .or_else(|| list.iter().find(|l| l.enabled))
                .cloned(),
        }
    };
    let secret = llm_opt
        .as_ref()
        .and_then(|c| get_secret(&llm_secret_key(&c.id)).ok().flatten());
    let llm_pair = llm_opt.as_ref().map(|c| (c, secret.as_deref()));
    producer_agent::execute_producer_action(
        &state.http,
        &state.db,
        &state.media_dir,
        llm_pair,
        &action,
        &payload,
    )
    .await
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

#[allow(clippy::too_many_arguments)]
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
    let mut val = fetch_my_desktop_tracks(&state.http, &state.cloud_url).await?;
    let mut synced_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    let missing_ids: Vec<String> = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        if let Some(items) = val["items"].as_array() {
            let _ = guard.sync_published_statuses_from_server_items(items);
            for item in items {
                if let Some(id) = item["id"].as_str().filter(|s| !s.is_empty()) {
                    synced_ids.insert(id.to_string());
                }
            }
        }
        guard
            .list_published_track_ids()
            .unwrap_or_default()
            .into_iter()
            .filter(|id| !synced_ids.contains(id))
            .collect()
    };

    if !missing_ids.is_empty() {
        if let Ok(extra_val) =
            fetch_my_desktop_tracks_by_ids(&state.http, &state.cloud_url, &missing_ids).await
        {
            if let Some(extra_items) = extra_val["items"].as_array() {
                if let Ok(guard) = state.db.lock() {
                    let _ = guard.sync_published_statuses_from_server_items(extra_items);
                }
                for item in extra_items {
                    if let Some(id) = item["id"].as_str().filter(|s| !s.is_empty()) {
                        synced_ids.insert(id.to_string());
                    }
                }
            }
        }
    }

    if let Some(obj) = val.as_object_mut() {
        let ids_vec: Vec<String> = synced_ids.into_iter().collect();
        obj.insert("synced_track_ids".to_string(), serde_json::json!(ids_vec));
    }
    Ok(val)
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
        .ok_or("Queue item was not found.")?;
    let account_id = item.account_id.as_deref().filter(|id| !id.trim().is_empty())
        .ok_or("This upload has no verified owner. Confirm rights again in the Inspector.")?;
    let (Some(attest_ai), Some(attest_cp), Some(attest_lic), Some(orig_sha)) = (
        item.attest_ai_generated,
        item.attest_no_third_party_copyright,
        item.attest_license_grant,
        item.original_source_sha256.as_deref(),
    ) else {
        return Err(
            "Saved rights attestations or source checksum are incomplete. Please re-confirm and publish from the Inspector."
                .to_string(),
        );
    };
    publish_to_library(
        &state.http,
        &state.cloud_url,
        &state.db,
        PublishParams {
            account_id,
            media_dir: &state.media_dir,
            take_id: &item.take_id,
            cut_id: item.cut_id.as_deref(),
            target_visibility: &item.target_visibility,
            attestations: &PublishAttestations {
                attest_ai_generated: attest_ai,
                attest_no_third_party_copyright: attest_cp,
                attest_license_grant: attest_lic,
            },
            expected_source_sha256: Some(orig_sha),
            retry_queue_id: Some(&item.id),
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
    account_id: String,
    take_id: String,
    cut_id: Option<String>,
    target_visibility: String,
    attestations: PublishAttestations,
    expected_source_sha256: Option<String>,
) -> Result<PublishResult, String> {
    publish_to_library(
        &state.http,
        &state.cloud_url,
        &state.db,
        PublishParams {
            account_id: &account_id,
            media_dir: &state.media_dir,
            take_id: &take_id,
            cut_id: cut_id.as_deref(),
            target_visibility: &target_visibility,
            attestations: &attestations,
            expected_source_sha256: expected_source_sha256.as_deref(),
            retry_queue_id: None,
        },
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
    cursor: Option<String>,
) -> Result<Value, String> {
    fetch_cloud_library(
        &state.http,
        &state.cloud_url,
        genre.as_deref(),
        vocal.as_deref(),
        duration_bucket.as_deref(),
        q.as_deref(),
        cursor.as_deref(),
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
async fn render_offline_video_mix(state: State<'_, AppState>, input: RenderMixInput) -> Result<VideoMixResult, String> {
    let (take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard.get_take(&input.take_id)?.ok_or("Vybraná skladba nebyla nalezena.")?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };
    let music_path = take.file_path.ok_or("Skladba nemá lokální audio soubor.")?;
    let video_mode = input.video_mode.unwrap_or_else(|| "copy".to_string());
    let out_path = input.output_path.unwrap_or_else(|| {
        default_video_output_path(std::path::Path::new(&input.video_path), video_mode == "audio_only_wav")
            .to_string_lossy()
            .to_string()
    });
    tokio::task::spawn_blocking(move || {
        let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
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
                embed_ai_act: !take.provider_origin.starts_with("import:") && take.source_origin_kind != "imported",
                model_revision: take.model_revision,
                take_id: take.id,
            },
        )
    })
    .await
    .map_err(|e| format!("Video mix task failed: {e}"))?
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
    let ext = fs::read(&src)
        .ok()
        .and_then(|b| sniff_audio_format(&b).map(String::from))
        .unwrap_or_else(|| take.audio_format.clone());
    let slug = take
        .title_en
        .trim()
        .replace(' ', "-")
        .to_lowercase();
    let short_id = take.id.chars().rev().take(6).collect::<String>().chars().rev().collect::<String>();
    let fname = format!("{slug}-{short_id}.{ext}");
    let (dst, _sha) = do_export_take_copy(&src, &fname, &take.model_revision, &take.id)?;
    Ok(dst)
}

// ---------- Storage & Settings ----------

fn dir_size_bytes(path: &std::path::Path) -> i64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut sum = 0i64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            sum += dir_size_bytes(&p);
        } else if let Ok(meta) = p.metadata() {
            sum += meta.len() as i64;
        }
    }
    sum
}

#[tauri::command]
fn get_storage_stats(state: State<'_, AppState>) -> Result<StorageStats, String> {
    let mut stats = state.db.lock().map_err(|_| "DB lock")?.storage_stats()?;
    if let Ok(entries) = fs::read_dir(&state.media_dir) {
        for entry in entries.flatten() {
            let stems_dir = entry.path().join("stems");
            if stems_dir.is_dir() {
                stats.total_bytes += dir_size_bytes(&stems_dir);
            }
        }
    }
    let staging_dir = state.media_dir.join("upload_staging");
    if staging_dir.is_dir() {
        stats.total_bytes += dir_size_bytes(&staging_dir);
    }
    Ok(stats)
}

#[tauri::command]
fn cleanup_unapproved_takes(state: State<'_, AppState>) -> Result<usize, String> {
    let (count, paths, stem_targets) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let out = guard.cleanup_unapproved_takes()?;
        prune_orphaned_upload_staging(&state.media_dir, &guard);
        out
    };
    for p in paths {
        let _ = fs::remove_file(p);
    }
    for (sid, tid) in stem_targets {
        let stems_dir = state.media_dir.join(sid).join("stems").join(tid);
        if stems_dir.exists() {
            let _ = fs::remove_dir_all(stems_dir);
        }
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

fn ensure_pcm_wav_source(src: &std::path::Path, tools: &MediaToolsStatus) -> Result<(PathBuf, Option<PathBuf>), String> {
    let raw = fs::read(src).map_err(|e| format!("Cannot read source audio: {e}"))?;
    if is_valid_pcm_wav(&raw) {
        return Ok((src.to_path_buf(), None));
    }
    let ff_bin = tools
        .ffmpeg_path
        .as_deref()
        .ok_or_else(|| "Source is not 16-bit PCM WAV. Install FFmpeg to decode FLAC/MP3/OGG.".to_string())?;
    let tmp = std::env::temp_dir().join(format!("ls_pcm_{}.wav", Uuid::new_v4()));
    decode_audio_to_pcm_wav_with_ffmpeg(std::path::Path::new(ff_bin), src, &tmp)?;
    Ok((tmp.clone(), Some(tmp)))
}

pub(crate) fn recompute_session_style_matches(db: &Mutex<StudioDb>, session_id: &str, dna: &SessionStyleDna) {
    if !dna.enabled {
        return;
    }
    // Snapshot under short lock, then read/analyze files lock-free, then write updates briefly.
    let (anchor_path, take_items) = {
        let Ok(guard) = db.lock() else {
            return;
        };
        let (_, ap, _) = load_session_dna_and_anchor_path(&guard, session_id);
        let items: Vec<(String, String, i32)> = guard
            .list_takes(Some(session_id))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|t| t.file_path.map(|fp| (t.id, fp, t.bpm)))
            .collect();
        (ap, items)
    };
    let mut updates = Vec::new();
    for (tid, fp, bpm) in take_items {
        if let Ok(bytes) = fs::read(&fp) {
            if let Some(sm) = compute_and_format_style_match(&bytes, bpm, Some(dna), anchor_path.as_deref()) {
                updates.push((tid, sm));
            }
        }
    }
    if let Ok(guard) = db.lock() {
        for (tid, sm) in updates {
            let _ = guard.update_take_style_match(&tid, &sm);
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
    state.db.lock().map_err(|_| "DB lock")?.save_session_style_dna(&session_id, &json_str)?;
    recompute_session_style_matches(&state.db, &session_id, &dna);
    Ok(dna)
}

#[tauri::command(rename_all = "snake_case")]
fn extract_style_dna_from_take(state: State<'_, AppState>, take_id: String) -> Result<SessionStyleDna, String> {
    let (take, mut dna, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let d = guard
            .get_session_style_dna(&t.session_id)?
            .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
            .unwrap_or_default();
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, d, ff, fp)
    };

    let (detected_key, detected_bpm_opt) = take
        .file_path
        .as_deref()
        .and_then(|p| {
            let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
            let (pcm_path, tmp) = ensure_pcm_wav_source(std::path::Path::new(p), &tools).ok()?;
            let res = fs::read(&pcm_path).ok().map(|b| {
                let key = extract_audio_fingerprint(&b).map(|fp| fp.estimated_key);
                let bpm_opt = if take.source_origin_kind == "imported" && take.bpm == 120 {
                    analyze_wav_bytes(&b).ok().and_then(|a| {
                        if a.bpm_confidence >= 0.25 && (40.0..=240.0).contains(&a.estimated_bpm) {
                            Some(a.estimated_bpm.round() as i32)
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };
                (key, bpm_opt)
            });
            if let Some(t) = tmp {
                let _ = fs::remove_file(t);
            }
            res
        })
        .map(|(k, b)| (k.unwrap_or_else(|| dna.musical_key.clone()), b))
        .unwrap_or_else(|| (dna.musical_key.clone(), None));

    let effective_bpm = detected_bpm_opt.unwrap_or(take.bpm);
    dna.enabled = true;
    dna.genre = take.genre.clone();
    dna.mood = take.mood.clone();
    dna.musical_key = detected_key;
    dna.bpm_min = (effective_bpm - 8).max(40);
    dna.bpm_max = (effective_bpm + 8).min(240);
    dna.vocal_persona = take.vocal_mode.clone();
    dna.vocal_language = take.vocal_language.clone();
    if !dna.anchor_take_ids.contains(&take.id) {
        dna.anchor_take_ids.insert(0, take.id.clone());
        dna.anchor_take_ids.truncate(3);
    }

    let json_str = serde_json::to_string(&dna).map_err(|e| e.to_string())?;
    state.db.lock().map_err(|_| "DB lock")?.save_session_style_dna(&take.session_id, &json_str)?;
    recompute_session_style_matches(&state.db, &take.session_id, &dna);
    Ok(dna)
}

#[tauri::command(rename_all = "snake_case")]
fn pin_style_anchor(
    state: State<'_, AppState>,
    session_id: String,
    take_id: String,
    pinned: bool,
) -> Result<SessionStyleDna, String> {
    let dna = {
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
        dna
    };
    recompute_session_style_matches(&state.db, &session_id, &dna);
    Ok(dna)
}

struct DerivedTakeSpec<'a> {
    title_suffix_en: &'a str,
    title_suffix_cs: &'a str,
    role: &'a str,
    out: audio::TrimmedCutOutput,
    new_seed: i64,
    note_prompt: &'a str,
    is_dsp_synth: bool,
    force_imported_origin: bool,
    mix_sources: Vec<db::MixSource>,
}

fn insert_derived_take(
    state: &AppState,
    parent: &TakeRecord,
    spec: DerivedTakeSpec<'_>,
) -> Result<TakeRecord, String> {
    let new_id = format!("take_{}", Uuid::new_v4());
    let now = Utc::now().to_rfc3339();
    let (dna, anchor_path) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let (d, ap, _) = load_session_dna_and_anchor_path(&guard, &parent.session_id);
        (d, ap)
    };
    let style_match_json = fs::read(&spec.out.file_path)
        .ok()
        .and_then(|b| compute_and_format_style_match(&b, parent.bpm, dna.as_ref(), anchor_path.as_deref()));

    let (provider_origin, model_revision) = if parent.provider_origin.starts_with("import:") {
        (parent.provider_origin.clone(), parent.model_revision.clone())
    } else if spec.force_imported_origin {
        ("import:mixed-source".to_string(), parent.model_revision.clone())
    } else if spec.mix_sources.iter().any(|source| !source.public_eligible) {
        ("private:multitrack-mix".to_string(), parent.model_revision.clone())
    } else if spec.is_dsp_synth {
        let origin = if parent.provider_origin.starts_with("demo:") {
            parent.provider_origin.clone()
        } else {
            "dsp:local-synth".to_string()
        };
        let rev = if parent.model_revision.contains("+dsp-synth") {
            parent.model_revision.clone()
        } else {
            format!("{}+dsp-synth", parent.model_revision)
        };
        (origin, rev)
    } else {
        (parent.provider_origin.clone(), parent.model_revision.clone())
    };

    let take = TakeRecord {
        id: new_id,
        session_id: parent.session_id.clone(),
        parent_take_id: Some(parent.id.clone()),
        title_en: format!("{} ({})", parent.title_en, spec.title_suffix_en),
        title_cs: format!("{} ({})", parent.title_cs, spec.title_suffix_cs),
        prompt: spec.note_prompt.to_string(),
        lyrics: parent.lyrics.clone(),
        genre: parent.genre.clone(),
        mood: parent.mood.clone(),
        tags: parent.tags.clone(),
        bpm: parent.bpm,
        duration_sec: spec.out.duration_sec,
        requested_duration_sec: Some(spec.out.duration_sec),
        duration_bucket: spec.out.duration_bucket,
        vocal_mode: parent.vocal_mode.clone(),
        vocal_language: parent.vocal_language.clone(),
        voiceover_safe: parent.voiceover_safe,
        seed: spec.new_seed,
        provider_id: parent.provider_id.clone(),
        provider_origin,
        model_revision,
        status: "ready".to_string(),
        progress_pct: 100,
        phase: "ready".to_string(),
        error_message: None,
        external_job_id: None,
        file_path: Some(spec.out.file_path),
        audio_format: "wav".to_string(),
        file_bytes: spec.out.file_bytes,
        sha256: Some(spec.out.sha256),
        peaks_hex: Some(spec.out.peaks_hex),
        qa_json: serde_json::to_string(&spec.out.qa).ok(),
        approved: false,
        published_track_id: None,
        review_status: None,
        published_visibility: None,
        review_note: None,
        reviewed_at: None,
        verified_at: None,
        verified_account_id: None,
        deleted_at: None,
        style_match_json,
        take_role: spec.role.to_string(),
        branch_name: None,
        user_notes: None,
        rating: None,
        color_label: None,
        revision_of_track_id: None,
        original_file_path: parent.original_file_path.clone(),
        mix_sources: spec.mix_sources,
        source_origin_kind: if spec.force_imported_origin || parent.provider_origin.starts_with("import:") {
            "imported".to_string()
        } else {
            parent.source_origin_kind.clone()
        },
        created_at: now.clone(),
        updated_at: now,
    };
    state.db.lock().map_err(|_| "DB lock")?.insert_take(&take)?;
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
    let (parent, musical_key, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let key = guard
            .get_session_style_dna(&p.session_id)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
            .map(|d| d.musical_key);
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (p, key, ff, fp)
    };
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&src), &tools)?;
    let new_seed = (Uuid::new_v4().as_u128() % 900_000 + 100_000) as i64;
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_inp_{}.wav", Uuid::new_v4()));
    let rev = if parent.model_revision.contains("+dsp-synth") {
        parent.model_revision.clone()
    } else {
        format!("{}+dsp-synth", parent.model_revision)
    };
    let embed_ai =
        !parent.provider_origin.starts_with("import:") && parent.source_origin_kind != "imported";
    let out = inpaint_wav_native_with_provenance(
        &pcm_src,
        &dst,
        start_sec,
        end_sec,
        &prompt,
        musical_key.as_deref(),
        parent.bpm,
        new_seed as u32,
        &rev,
        &format!("inp_{}", Uuid::new_v4()),
        embed_ai,
    );
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    let out = out?;
    insert_derived_take(
        &state,
        &parent,
        DerivedTakeSpec {
            title_suffix_en: &format!("DSP Inpaint {:.0}-{:.0}s", start_sec, end_sec),
            title_suffix_cs: &format!("DSP úprava {:.0}-{:.0}s", start_sec, end_sec),
            role: &parent.take_role,
            out,
            new_seed,
            note_prompt: &format!("DSP Inpaint [{start_sec:.1}s–{end_sec:.1}s]: {prompt}"),
            is_dsp_synth: true,
            force_imported_origin: false,
            mix_sources: parent.mix_sources.clone(),
        },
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
    let (parent, musical_key, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let key = guard
            .get_session_style_dna(&p.session_id)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
            .map(|d| d.musical_key);
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (p, key, ff, fp)
    };
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&src), &tools)?;
    let new_seed = (Uuid::new_v4().as_u128() % 900_000 + 100_000) as i64;
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_ext_{}.wav", Uuid::new_v4()));
    let rev = if parent.model_revision.contains("+dsp-synth") {
        parent.model_revision.clone()
    } else {
        format!("{}+dsp-synth", parent.model_revision)
    };
    let embed_ai =
        !parent.provider_origin.starts_with("import:") && parent.source_origin_kind != "imported";
    let out = extend_wav_native_with_provenance(
        &pcm_src,
        &dst,
        add_sec,
        outro_mode,
        &prompt,
        musical_key.as_deref(),
        parent.bpm,
        new_seed as u32,
        &rev,
        &format!("ext_{}", Uuid::new_v4()),
        embed_ai,
    );
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    let out = out?;
    let (en, cs, role) = if outro_mode {
        (format!("DSP Outro +{add_sec}s"), format!("DSP Outro +{add_sec}s"), "outro")
    } else {
        (format!("DSP Extend +{add_sec}s"), format!("DSP Prodlouženo +{add_sec}s"), parent.take_role.as_str())
    };
    insert_derived_take(
        &state,
        &parent,
        DerivedTakeSpec {
            title_suffix_en: &en,
            title_suffix_cs: &cs,
            role,
            out,
            new_seed,
            note_prompt: &prompt,
            is_dsp_synth: true,
            force_imported_origin: false,
            mix_sources: parent.mix_sources.clone(),
        },
    )
}

#[tauri::command(rename_all = "snake_case")]
fn create_seamless_loop(
    state: State<'_, AppState>,
    take_id: String,
    crossfade_sec: Option<f64>,
) -> Result<TakeRecord, String> {
    let (parent, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (p, ff, fp)
    };
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&src), &tools)?;
    let xfade = crossfade_sec.unwrap_or(1.5);
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_loop_{}.wav", Uuid::new_v4()));
    let embed_ai = !parent.provider_origin.starts_with("import:");
    let out = make_seamless_loop_wav_with_provenance(
        &pcm_src,
        &dst,
        xfade,
        &parent.model_revision,
        &format!("loop_{}", Uuid::new_v4()),
        embed_ai,
    );
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    let out = out?;
    insert_derived_take(
        &state,
        &parent,
        DerivedTakeSpec {
            title_suffix_en: "Seamless Loop",
            title_suffix_cs: "Bezešvá smyčka",
            role: &parent.take_role,
            out,
            new_seed: parent.seed,
            note_prompt: &parent.prompt,
            is_dsp_synth: false,
            force_imported_origin: false,
            mix_sources: parent.mix_sources.clone(),
        },
    )
}

pub(crate) fn apply_mastering_chain_core(
    state: &AppState,
    take_id: String,
    target_lufs: f64,
    voiceover_pocket: bool,
    warmth_eq: bool,
    fade_in_sec: Option<f64>,
    fade_out_sec: Option<f64>,
) -> Result<TakeRecord, String> {
    let (parent, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (p, ff, fp)
    };
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&src), &tools)?;
    let dst = state.media_dir.join(&parent.session_id).join(format!("take_mst_{}.wav", Uuid::new_v4()));
    let embed_ai = !parent.provider_origin.starts_with("import:");
    let out = apply_mastering_chain_wav_with_provenance(
        &pcm_src,
        &dst,
        target_lufs,
        voiceover_pocket,
        warmth_eq,
        fade_in_sec.unwrap_or(0.15),
        fade_out_sec.unwrap_or(0.8),
        &parent.model_revision,
        &format!("mst_{}", Uuid::new_v4()),
        embed_ai,
    );
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    let out = out?;
    let label_en = if voiceover_pocket {
        format!("Master {target_lufs:.0} LUFS VO")
    } else {
        format!("Master {target_lufs:.0} LUFS")
    };
    insert_derived_take(
        state,
        &parent,
        DerivedTakeSpec {
            title_suffix_en: &label_en,
            title_suffix_cs: &label_en,
            role: &parent.take_role,
            out,
            new_seed: parent.seed,
            note_prompt: &parent.prompt,
            is_dsp_synth: false,
            force_imported_origin: false,
            mix_sources: parent.mix_sources.clone(),
        },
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
    apply_mastering_chain_core(
        state.inner(),
        take_id,
        target_lufs,
        voiceover_pocket,
        warmth_eq,
        fade_in_sec,
        fade_out_sec,
    )
}

pub(crate) async fn separate_take_stems_core(
    state: &AppState,
    take_id: String,
) -> Result<Vec<StemFileOutput>, String> {
    let (parent, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let p = guard.get_take(&take_id)?.ok_or("Skladba nebyla nalezena.")?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (p, ff, fp)
    };
    let src = parent.file_path.clone().ok_or("Skladba nemá lokální audio soubor.")?;
    let stems_dir = state.media_dir.join(&parent.session_id).join("stems").join(&parent.id);
    let embed_ai =
        !parent.provider_origin.starts_with("import:") && parent.source_origin_kind != "imported";
    let stems = tokio::task::spawn_blocking(move || {
        let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
        let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&src), &tools)?;
        let res = separate_stems_wav_with_provenance(
            &pcm_src,
            &stems_dir,
            &parent.model_revision,
            &format!("stems_{}", parent.id),
            embed_ai,
        );
        if let Some(t) = tmp_src {
            let _ = fs::remove_file(t);
        }
        res
    })
    .await
    .map_err(|e| format!("Stem separation task failed: {e}"))??;
    for stem in &stems {
        let hash = compute_file_sha256(std::path::Path::new(&stem.file_path))?;
        state.db.lock().map_err(|_| "DB lock")?.record_stem_hash(&take_id, &hash)?;
    }
    Ok(stems)
}

#[tauri::command(rename_all = "snake_case")]
async fn separate_take_stems(state: State<'_, AppState>, take_id: String) -> Result<Vec<StemFileOutput>, String> {
    separate_take_stems_core(state.inner(), take_id).await
}

fn create_unique_dir(parent: &std::path::Path, base_name: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(parent).map_err(|e| format!("Cannot create parent export directory: {e}"))?;
    for idx in 1..=1000u32 {
        let name = if idx == 1 {
            base_name.to_string()
        } else {
            format!("{base_name}-{idx}")
        };
        let candidate = parent.join(name);
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Cannot create export directory: {e}")),
        }
    }
    Err("Too many sound pack directories created with the same timestamp.".to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn export_project_sound_pack(
    state: State<'_, AppState>,
    session_id: String,
    only_kept: bool,
    normalize_lufs: Option<f64>,
    voiceover_pocket: bool,
) -> Result<ProjectPackResult, String> {
    let (session, takes, dna, cuts_by_take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let s = guard.get_session(&session_id)?.ok_or("Session nenalezena.")?;
        let t = guard.list_takes(Some(&session_id))?;
        let d: Option<SessionStyleDna> = s.style_dna_json.as_deref().and_then(|j| serde_json::from_str(j).ok());
        let mut cbt = std::collections::HashMap::new();
        for tk in &t {
            if let Ok(cs) = guard.list_cuts(&tk.id) {
                cbt.insert(tk.id.clone(), cs);
            }
        }
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (s, t, d, cbt, ff, fp)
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
    let pack_prefix = format!(
        "LocalioSound_Pack_{}_{}",
        safe_name.trim_matches('_'),
        &Utc::now().format("%Y%m%d_%H%M%S")
    );
    let out_dir = create_unique_dir(&downloads, &pack_prefix)?;

    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let mut manifest_tracks = Vec::new();
    for (idx, t) in selected.iter().enumerate() {
        let src = std::path::Path::new(t.file_path.as_ref().unwrap());
        let raw_src = fs::read(src).map_err(|e| e.to_string())?;
        let true_ext = sniff_audio_format(&raw_src).unwrap_or(&t.audio_format);
        let (file_name, out_ext, exported_bytes) = if let Some(target_lufs) = normalize_lufs {
            let fname = format!("{:02}_{}_{}.wav", idx + 1, t.take_role, &t.id[..t.id.len().min(10)]);
            let dst = out_dir.join(&fname);
            let (pcm_src, tmp_src) = ensure_pcm_wav_source(src, &tools)?;
            let embed_ai = !t.provider_origin.starts_with("import:");
            let master_res = apply_mastering_chain_wav_with_provenance(
                &pcm_src,
                &dst,
                target_lufs,
                voiceover_pocket,
                false,
                0.05,
                0.35,
                &t.model_revision,
                &format!("pack_{}", t.id),
                embed_ai,
            );
            if let Some(tmp) = tmp_src {
                let _ = fs::remove_file(tmp);
            }
            let _ = master_res?;
            (fname, "wav".to_string(), fs::read(&dst).map_err(|e| e.to_string())?)
        } else {
            let fname = format!("{:02}_{}_{}.{}", idx + 1, t.take_role, &t.id[..t.id.len().min(10)], true_ext);
            let dst = out_dir.join(&fname);
            fs::copy(src, &dst).map_err(|e| e.to_string())?;
            (fname, true_ext.to_string(), raw_src)
        };

        let mut exported_cuts = Vec::new();
        if let Some(cuts) = cuts_by_take.get(&t.id) {
            for c in cuts {
                let csrc = std::path::Path::new(&c.file_path);
                if csrc.exists() {
                    let cdir = out_dir.join("cuts");
                    let _ = fs::create_dir_all(&cdir);
                    let cname = format!("{:02}_cut_{}.wav", idx + 1, &c.id[..c.id.len().min(10)]);
                    let cdst = cdir.join(&cname);
                    if fs::copy(csrc, &cdst).is_ok() {
                        exported_cuts.push(serde_json::json!({
                            "file": format!("cuts/{cname}"),
                            "label": c.label,
                            "duration_sec": c.duration_sec,
                        }));
                    }
                }
            }
        }

        let mut exported_stems = Vec::new();
        let stems_dir = state.media_dir.join(&session_id).join("stems").join(&t.id);
        if stems_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&stems_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("wav") {
                        let sdir = out_dir.join("stems");
                        let _ = fs::create_dir_all(&sdir);
                        let fname = format!("{:02}_{}_{}", idx + 1, &t.id[..t.id.len().min(10)], p.file_name().unwrap_or_default().to_string_lossy());
                        if fs::copy(&p, sdir.join(&fname)).is_ok() {
                            exported_stems.push(format!("stems/{fname}"));
                        }
                    }
                }
            }
        }

        manifest_tracks.push(serde_json::json!({
            "file": file_name,
            "format": out_ext,
            "sha256": compute_bytes_sha256(&exported_bytes),
            "id": t.id,
            "title_en": t.title_en,
            "title_cs": t.title_cs,
            "role": t.take_role,
            "bpm": t.bpm,
            "duration_sec": t.duration_sec,
            "seed": t.seed,
            "genre": t.genre,
            "mood": t.mood,
            "provider_origin": t.provider_origin,
            "model_revision": t.model_revision,
            "ai_act_art50": has_ai_act_marker(&exported_bytes),
            "cuts": exported_cuts,
            "stems": exported_stems,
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

#[tauri::command]
fn get_app_identity() -> app_info::AppIdentity {
    app_info::get_app_identity()
}

#[tauri::command]
fn get_safe_diagnostics(state: State<'_, AppState>, lang: Option<String>) -> app_info::DiagnosticsSnapshot {
    let (custom_ff, custom_fp, saved_lang) = {
        let guard = state.db.lock().ok();
        let ff = guard.as_ref().and_then(|g| g.get_setting("ffmpeg_path").ok().flatten());
        let fp = guard.as_ref().and_then(|g| g.get_setting("ffprobe_path").ok().flatten());
        let l = guard
            .as_ref()
            .and_then(|g| g.get_setting("lang").ok().flatten())
            .and_then(|raw| serde_json::from_str::<String>(&raw).ok());
        (ff, fp, l)
    };
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let effective_lang = lang
        .or(saved_lang)
        .unwrap_or_else(|| "cs".to_string());
    app_info::collect_safe_diagnostics(
        &effective_lang,
        tools.ffmpeg_path.is_some(),
        tools.ffprobe_path.is_some(),
    )
}

#[tauri::command(rename_all = "snake_case")]
async fn fetch_my_desktop_tracks_page_cmd(
    state: State<'_, AppState>,
    limit: Option<u32>,
    cursor: Option<String>,
) -> Result<Value, String> {
    fetch_my_desktop_tracks_page(
        &state.http,
        &state.cloud_url,
        limit.unwrap_or(25),
        cursor.as_deref(),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn sync_published_statuses_cmd(
    state: State<'_, AppState>,
    account_user_id: Option<String>,
) -> Result<StatusSyncReport, String> {
    reconcile_local_published_statuses(
        &state.http,
        &state.cloud_url,
        &state.db,
        account_user_id.as_deref(),
    )
    .await
}

#[tauri::command]
fn trash_session_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.trash_session(&id)
}

#[tauri::command]
fn trash_take_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.trash_take(&id)
}

#[tauri::command]
fn trash_cut_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.trash_cut(&id)
}

#[tauri::command(rename_all = "snake_case")]
fn restore_trash_item_cmd(state: State<'_, AppState>, kind: String, id: String) -> Result<(), String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    match kind.as_str() {
        "session" => guard.restore_session(&id),
        "take" => guard.restore_take(&id),
        "cut" => guard.restore_cut(&id),
        _ => Err(format!("Unknown trash item kind: {kind}")),
    }
}

#[tauri::command]
fn list_trash_cmd(state: State<'_, AppState>) -> Result<TrashOverview, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_trash()
}

#[tauri::command(rename_all = "snake_case")]
fn preview_delete_impact_cmd(
    state: State<'_, AppState>,
    kind: String,
    id: String,
) -> Result<DeleteImpact, String> {
    state.db.lock().map_err(|_| "DB lock")?.preview_delete_impact(&kind, &id)
}

#[tauri::command]
fn empty_trash_cmd(state: State<'_, AppState>) -> Result<usize, String> {
    let (count, paths, staging_ids, stem_targets) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let out = guard.empty_trash()?;
        prune_orphaned_upload_staging(&state.media_dir, &guard);
        out
    };
    for p in paths {
        let _ = fs::remove_file(p);
    }
    cleanup_staging_for_targets(&state.media_dir, &staging_ids);
    for (sid, tid) in stem_targets {
        let stems_dir = state.media_dir.join(sid).join("stems").join(tid);
        if stems_dir.exists() {
            let _ = fs::remove_dir_all(stems_dir);
        }
    }
    Ok(count)
}

#[tauri::command(rename_all = "snake_case")]
fn preview_project_backup(
    state: State<'_, AppState>,
    session_id: String,
    include_video: bool,
    include_voice_studio: Option<bool>,
) -> Result<backup::BackupPreview, String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    backup::preview_with_options(&guard, &state.media_dir, &session_id, include_video,
        include_voice_studio.unwrap_or(false))
}

#[tauri::command(rename_all = "snake_case")]
fn export_project_backup(
    state: State<'_, AppState>,
    session_id: String,
    include_video: bool,
    include_voice_studio: Option<bool>,
    preview_id: Option<String>,
    output_path: Option<String>,
) -> Result<backup::BackupExportResult, String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    let target_path = if let Some(p) = output_path.filter(|s| !s.trim().is_empty()) {
        PathBuf::from(p)
    } else {
        let sess = guard
            .get_session(&session_id)?
            .ok_or_else(|| "Projekt nebyl nalezen.".to_string())?;
        let safe: String = sess
            .title
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(40)
            .collect();
        let ts = Utc::now().format("%Y%m%d_%H%M%S");
        let base_dir = dirs::download_dir().unwrap_or_else(|| state.media_dir.clone());
        base_dir.join(format!("LocalioSound_Backup_{safe}_{ts}.lsstudio.tar"))
    };
    backup::export_with_options(&guard, &state.media_dir, &session_id, include_video,
        include_voice_studio.unwrap_or(false), preview_id.as_deref(), &target_path)
}

#[tauri::command]
fn pick_backup_archive() -> Result<Option<String>, String> {
    backup::pick_backup_archive_file()
}

#[tauri::command(rename_all = "snake_case")]
fn restore_project_backup(state: State<'_, AppState>, archive_path: String) -> Result<SessionRecord, String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    backup::restore_backup(&guard, &state.media_dir, std::path::Path::new(&archive_path))
}

#[tauri::command]
fn set_menu_language(app: tauri::AppHandle, lang: String) -> Result<(), String> {
    menu::apply_app_menu(&app, &lang)
}

// ---------- Stage 1.2 Tauri Commands ----------

#[tauri::command(rename_all = "snake_case")]
fn estimate_generation_cost_cmd(
    state: State<'_, AppState>,
    provider_id: String,
    variants: i32,
    duration_sec: i32,
) -> Result<CostEstimate, String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    let p = guard
        .get_provider(&provider_id)?
        .ok_or_else(|| "Zvolený AI poskytovatel nebyl nalezen.".to_string())?;
    Ok(estimate_generation_cost(&p, variants, duration_sec))
}

#[tauri::command]
fn enqueue_generation_batch(
    state: State<'_, AppState>,
    input: GenerateBatchInput,
) -> Result<Vec<GenerationJobRecord>, String> {
    let variants = input.variants.clamp(1, 8);
    let mode = input.matrix_mode.unwrap_or_else(|| "seed".to_string());
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    let _session_lease = guard.active_session_lease(&input.base.session_id)?;
    let provider = guard
        .get_provider(&input.base.provider_id)?
        .ok_or_else(|| "Zvolený AI poskytovatel nebyl nalezen.".to_string())?;
    let est = estimate_generation_cost(&provider, variants, input.base.duration_sec);
    if let (Some(limit), Some(total)) = (input.max_batch_credits, est.total_amount) {
        if est.unit == "credits" && total > limit {
            return Err(format!(
                "Batch estimate ({total:.0} credits) exceeds configured limit ({limit:.0} credits)."
            ));
        }
    }

    let batch_id = format!("bat_{}", Uuid::new_v4());
    let now = Utc::now().to_rfc3339();
    let base_seed = input
        .base
        .seed
        .unwrap_or_else(|| (Uuid::new_v4().as_u128() % 900_000 + 100_000) as i64);

    let mut created = Vec::with_capacity(variants as usize);
    for idx in 0..variants {
        let mut job_input = input.base.clone();
        let energy_val = if mode == "energy" {
            let step = if variants <= 1 { 0 } else { (idx * 60) / (variants - 1) };
            Some(25 + step)
        } else {
            job_input.energy_level
        };
        job_input.energy_level = energy_val;
        let seed = base_seed + (idx as i64) * 17;
        job_input.seed = Some(seed);
        if variants > 1 {
            let suffix_label = if mode == "energy" {
                format!("E{}%", energy_val.unwrap_or(50))
            } else {
                format!("v{}", idx + 1)
            };
            if let Some(ref b) = job_input.branch_name {
                job_input.branch_name = Some(format!("{b} ({suffix_label})"));
            }
        }
        let job_id = format!("gjob_{}", Uuid::new_v4());
        let idem_key = format!("gen_{}_{}", batch_id, idx + 1);
        let payload_json = serde_json::to_string(&job_input).map_err(|e| e.to_string())?;
        let job = GenerationJobRecord {
            id: job_id,
            batch_id: batch_id.clone(),
            session_id: job_input.session_id.clone(),
            parent_take_id: job_input.parent_take_id.clone(),
            revision_of_track_id: job_input.revision_of_track_id.clone(),
            provider_id: provider.id.clone(),
            provider_kind: format!("{:?}", provider.kind),
            billing_mode: provider.capabilities.billing_mode.clone(),
            model_revision: provider.model_id.clone(),
            prompt: job_input.prompt.clone(),
            payload_json,
            seed,
            variant_index: idx + 1,
            variant_total: variants,
            idempotency_key: idem_key,
            estimated_cost_amount: est.amount_per_variant,
            estimated_cost_unit: est.unit.clone(),
            estimated_cost_source: est.source.clone(),
            estimated_at: est.estimated_at.clone(),
            status: "queued".to_string(),
            progress_pct: 0,
            error_message: None,
            external_job_id: None,
            result_take_id: None,
            started_at: None,
            finished_at: None,
            duration_ms: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        guard.insert_generation_job(&job)?;
        created.push(job);
    }
    Ok(created)
}

fn classify_generation_error_status(err: &str) -> &'static str {
    if err.starts_with(providers::GENERATION_RESPONSE_ERROR) {
        return "unknown_outcome";
    }
    let lower = err.to_ascii_lowercase();
    // Ambiguous transport / connection / timeout / 5xx errors after dispatch:
    // check FIRST so e.g. "error sending request for url: connection closed" is
    // ALWAYS marked unknown_outcome to prevent duplicate paid generation.
    let ambiguous_indicators = [
        "error sending request",
        "connection closed",
        "connection reset",
        "reset by peer",
        "broken pipe",
        "timed out",
        "timeout",
        "unexpected eof",
        "eof",
        "http 500",
        "http 502",
        "http 503",
        "http 504",
        "cloud submit error",
        "http request failed",
    ];
    if ambiguous_indicators.iter().any(|pat| lower.contains(pat)) {
        return "unknown_outcome";
    }
    // Definite pre-flight / client rejections (safe to retry with a new key)
    let definite_rejections = [
        "http 400",
        "http 401",
        "http 402",
        "http 403",
        "http 404",
        "http 422",
        "please sign in",
        "nebyl nalezen",
        "missing api",
        "chybí",
        "invalid url",
        "unsafe url",
        "invalid",
        "neplatn",
        "api key",
        "job_cancelled",
    ];
    if definite_rejections.iter().any(|pat| lower.contains(pat)) {
        return "failed";
    }
    "failed"
}

fn validate_video_timeline_clips(
    db: &StudioDb,
    media_dir: &std::path::Path,
    session_id: &str,
    timeline: &VideoTimelineState,
    require_files_exist: bool,
) -> Result<(), String> {
    let own_media_dir = media_dir.join(session_id);
    for clip in &timeline.clips {
        let tid = clip.take_id.trim();
        if !tid.is_empty() {
            let take = db.get_take(tid)?.ok_or_else(|| {
                format!(
                    "TIMELINE_FOREIGN_CLIP: Clip '{}' references missing take '{}'.",
                    clip.label, tid
                )
            })?;
            if take.deleted_at.is_some() || take.session_id != session_id {
                return Err(format!(
                    "TIMELINE_FOREIGN_CLIP: Clip '{}' belongs to another project or is in Trash.",
                    clip.label
                ));
            }
            if !clip.file_path.trim().is_empty() {
                let fp = std::path::Path::new(&clip.file_path);
                let matches_take = take.file_path.as_deref() == Some(clip.file_path.as_str());
                let in_own_dir = fp.starts_with(&own_media_dir);
                if !matches_take && !in_own_dir && fp.starts_with(media_dir) {
                    return Err(format!(
                        "TIMELINE_FOREIGN_CLIP: Clip '{}' points to media from another project.",
                        clip.label
                    ));
                }
            }
        } else if !clip.file_path.trim().is_empty() {
            let fp = std::path::Path::new(&clip.file_path);
            if fp.starts_with(media_dir) && !fp.starts_with(&own_media_dir) {
                return Err(format!(
                    "TIMELINE_FOREIGN_CLIP: Clip '{}' points to media from another project.",
                    clip.label
                ));
            }
        }
        if require_files_exist && !std::path::Path::new(&clip.file_path).is_file() {
            return Err(format!(
                "TIMELINE_MISSING_MEDIA: Clip '{}' audio file is missing: {}",
                clip.label, clip.file_path
            ));
        }
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
async fn run_generation_job(
    state: State<'_, AppState>,
    job_id: String,
    confirm_unknown_retry: Option<bool>,
    only_if_queued: Option<bool>,
) -> Result<TakeRecord, String> {
    let job = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        guard
            .get_generation_job(&job_id)?
            .ok_or_else(|| "Generation job not found.".to_string())?
    };

    if only_if_queued.unwrap_or(false) && job.status != "queued" {
        return Err("JOB_NOT_QUEUED: This job is no longer waiting to start.".to_string());
    }
    if job.status == "completed" {
        if let Some(ref tid) = job.result_take_id {
            let guard = state.db.lock().map_err(|_| "DB lock")?;
            if let Some(existing) = guard.get_take(tid)? {
                return Ok(existing);
            }
        }
    }
    if job.status == "cancelled" {
        return Err("JOB_CANCELLED: Generation job was cancelled.".to_string());
    }
    if job.status == "running" {
        return Err("JOB_ALREADY_RUNNING: Generation job is already running.".to_string());
    }
    if job.status == "unknown_outcome" && !confirm_unknown_retry.unwrap_or(false) {
        return Err(
            "This paid generation job has an unknown outcome. Confirm explicitly before retrying to avoid duplicate charges."
                .to_string(),
        );
    }
    let effective_idem_key = if job.status == "unknown_outcome" {
        // Preserve original idempotency key so the provider can deduplicate retries
        let preserved = job.idempotency_key.clone();
        let ok = state
            .db
            .lock()
            .map_err(|_| "DB lock")?
            .reset_generation_job_for_retry(&job_id, &preserved)?;
        if !ok {
            return Err("JOB_STATE_CONFLICT: Generation job could not transition to queued.".to_string());
        }
        preserved
    } else if job.status == "failed" {
        let new_idem = format!("gen_retry_{}", Uuid::new_v4());
        let ok = state
            .db
            .lock()
            .map_err(|_| "DB lock")?
            .reset_generation_job_for_retry(&job_id, &new_idem)?;
        if !ok {
            return Err("JOB_STATE_CONFLICT: Generation job could not transition to queued.".to_string());
        }
        new_idem
    } else {
        job.idempotency_key.clone()
    };

    let payload: GenerateInput = serde_json::from_str(&job.payload_json)
        .map_err(|e| format!("Invalid stored job payload: {e}"))?;
    if payload.session_id != job.session_id {
        return Err("Stored generation payload belongs to another project.".into());
    }

    {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        if let Some(fresh) = guard.get_generation_job(&job_id)? {
            if fresh.status == "cancelled" {
                return Err("JOB_CANCELLED: Generation job was cancelled.".to_string());
            }
            if fresh.status == "running" {
                return Err("JOB_ALREADY_RUNNING: Generation job is already running.".to_string());
            }
        }
        let acquired = guard.update_generation_job_running(&job_id)?;
        if !acquired {
            return Err("JOB_STATE_CONFLICT: Generation job is no longer queued.".to_string());
        }
    }

    let started = std::time::Instant::now();
    match execute_single_generation(&state, payload, Some(effective_idem_key)).await {
        Ok(take) => {
            let elapsed_ms = started.elapsed().as_millis() as i64;
            let _ = state.db.lock().map(|g| {
                g.update_generation_job_completed(
                    &job_id,
                    &take.id,
                    take.external_job_id.as_deref(),
                    elapsed_ms,
                )
            });
            Ok(take)
        }
        Err(err) => {
            let next_status = classify_generation_error_status(&err);
            let _ = state
                .db
                .lock()
                .map(|g| g.update_generation_job_failed(&job_id, next_status, &err));
            Err(err)
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
fn list_generation_queue(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<GenerationJobRecord>, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .list_generation_jobs(limit.unwrap_or(200))
}

#[tauri::command(rename_all = "snake_case")]
fn cancel_generation_job(state: State<'_, AppState>, job_id: String) -> Result<bool, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .cancel_generation_job(&job_id)
}

#[tauri::command]
fn clear_finished_generation_jobs(state: State<'_, AppState>) -> Result<usize, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .clear_finished_generation_jobs()
}

#[tauri::command(rename_all = "snake_case")]
fn update_take_annotations_cmd(
    state: State<'_, AppState>,
    id: String,
    branch_name: Option<String>,
    user_notes: Option<String>,
    rating: Option<i32>,
    color_label: Option<String>,
) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.update_take_annotations(
        &id,
        branch_name.as_deref(),
        user_notes.as_deref(),
        rating,
        color_label.as_deref(),
    )
}

#[tauri::command]
fn list_collections_cmd(state: State<'_, AppState>) -> Result<Vec<CollectionRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_collections()
}

#[tauri::command(rename_all = "snake_case")]
fn create_collection_cmd(
    state: State<'_, AppState>,
    name: String,
    color: Option<String>,
) -> Result<CollectionRecord, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .create_collection(&name, color.as_deref().unwrap_or("#FF5A36"))
}

#[tauri::command(rename_all = "snake_case")]
fn delete_collection_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.delete_collection(&id)
}

#[tauri::command(rename_all = "snake_case")]
fn toggle_take_collection_cmd(
    state: State<'_, AppState>,
    collection_id: String,
    take_id: String,
    included: bool,
) -> Result<(), String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .toggle_take_collection(&collection_id, &take_id, included)
}

#[tauri::command]
fn list_saved_filters_cmd(state: State<'_, AppState>) -> Result<Vec<SavedFilterRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_saved_filters()
}

#[tauri::command(rename_all = "snake_case")]
fn save_filter_cmd(
    state: State<'_, AppState>,
    name: String,
    filter_json: String,
) -> Result<SavedFilterRecord, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .save_filter(&name, &filter_json)
}

#[tauri::command(rename_all = "snake_case")]
fn delete_saved_filter_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.lock().map_err(|_| "DB lock")?.delete_saved_filter(&id)
}

#[tauri::command(rename_all = "snake_case")]
fn bulk_update_take_tags_cmd(
    state: State<'_, AppState>,
    take_ids: Vec<String>,
    add_tags: Vec<String>,
    remove_tags: Vec<String>,
) -> Result<usize, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .bulk_update_take_tags(&take_ids, &add_tags, &remove_tags)
}

#[tauri::command]
fn find_duplicate_takes_cmd(
    state: State<'_, AppState>,
) -> Result<Vec<DuplicateGroupRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.find_duplicate_takes()
}

#[tauri::command(rename_all = "snake_case")]
fn get_production_analytics_cmd(
    state: State<'_, AppState>,
    period_days: Option<i64>,
    session_id: Option<String>,
) -> Result<ProductionAnalytics, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_production_analytics(period_days, session_id.as_deref())
}

#[tauri::command]
async fn fetch_curator_recent_tracks_cmd(state: State<'_, AppState>) -> Result<Value, String> {
    fetch_curator_recent_tracks(&state.http, &state.cloud_url).await
}

// ---------- Stage 1.3 Audio Studio Tauri Commands ----------

#[tauri::command]
fn pick_local_audio_cmd() -> Result<Option<String>, String> {
    pick_local_audio_file()
}

pub(crate) fn import_local_audio_core(
    state: &AppState,
    session_id: String,
    file_path: String,
    title_cs: Option<String>,
    title_en: Option<String>,
    bpm: Option<i32>,
) -> Result<TakeRecord, String> {
    let custom_ff = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_setting("ffmpeg_path")
        .ok()
        .flatten();
    let custom_fp = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_setting("ffprobe_path")
        .ok()
        .flatten();
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let ff_path = tools.ffmpeg_path.as_deref().map(std::path::Path::new);

    let take_id = format!("take_{}", Uuid::new_v4());
    let session_dir = state.media_dir.join(&session_id);
    let src_path = std::path::Path::new(&file_path);
    let imp = import_audio_file(src_path, &session_dir, &take_id, ff_path)?;

    let auto_analysis = fs::read(&imp.working_wav_path)
        .ok()
        .and_then(|bytes| analyze_wav_bytes(&bytes).ok());
    let resolved_bpm = if let Some(b) = bpm {
        b.clamp(40, 240)
    } else if let Some(a) = auto_analysis.as_ref() {
        if a.bpm_confidence >= 0.25 && (40.0..=240.0).contains(&a.estimated_bpm) {
            a.estimated_bpm.round() as i32
        } else {
            120
        }
    } else {
        120
    };

    let stem_title = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Import {}", &take_id[5..9]));
    let dur_sec = imp.duration_sec.round().max(1.0) as i32;
    let now = Utc::now().to_rfc3339();

    let take = TakeRecord {
        id: take_id,
        session_id,
        parent_take_id: None,
        title_en: title_en.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| stem_title.clone()),
        title_cs: title_cs.filter(|s| !s.trim().is_empty()).unwrap_or(stem_title),
        prompt: format!("Imported local audio ({})", imp.detected_format.to_uppercase()),
        lyrics: None,
        genre: "import".to_string(),
        mood: "neutral".to_string(),
        tags: vec!["import".to_string(), imp.detected_format.clone()],
        bpm: resolved_bpm,
        duration_sec: dur_sec,
        requested_duration_sec: Some(dur_sec),
        duration_bucket: classify_duration_bucket(dur_sec).to_string(),
        vocal_mode: "instrumental".to_string(),
        vocal_language: "en".to_string(),
        voiceover_safe: false,
        seed: 0,
        provider_id: "import_local".to_string(),
        provider_origin: "import:local-file".to_string(),
        model_revision: format!("import-{}", imp.detected_format),
        status: "ready".to_string(),
        progress_pct: 100,
        phase: "ready".to_string(),
        error_message: None,
        external_job_id: None,
        file_path: Some(imp.working_wav_path),
        audio_format: "wav".to_string(),
        file_bytes: imp.file_bytes,
        sha256: Some(imp.working_sha256),
        peaks_hex: Some(imp.peaks_hex),
        qa_json: serde_json::to_string(&imp.qa).ok(),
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
        take_role: "import".to_string(),
        branch_name: Some("Import".to_string()),
        user_notes: None,
        rating: None,
        color_label: None,
        revision_of_track_id: None,
        original_file_path: Some(imp.original_path),
        mix_sources: vec![],
        source_origin_kind: "imported".to_string(),
        created_at: now.clone(),
        updated_at: now,
    };

    let guard = state.db.lock().map_err(|_| "DB lock")?;
    guard.insert_take(&take)?;
    if let Some(a) = auto_analysis.as_ref() {
        if let Ok(json_str) = serde_json::to_string(a) {
            let _ = guard.save_take_analysis(&take.id, &json_str);
        }
    }
    Ok(take)
}

#[tauri::command(rename_all = "snake_case")]
fn import_local_audio_cmd(
    state: State<'_, AppState>,
    session_id: String,
    file_path: String,
    title_cs: Option<String>,
    title_en: Option<String>,
    bpm: Option<i32>,
) -> Result<TakeRecord, String> {
    import_local_audio_core(state.inner(), session_id, file_path, title_cs, title_en, bpm)
}

pub(crate) fn build_similar_style_seed_core(
    state: &AppState,
    take_id: String,
) -> Result<SimilarStyleSeed, String> {
    let (take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard
            .get_take(&take_id)?
            .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };

    let mut analysis_to_save: Option<AudioAnalysisReport> = None;
    let seed = if let Some(fp_str) = take.file_path.as_deref() {
        let src_path = std::path::Path::new(fp_str);
        if src_path.exists() {
            let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
            match ensure_pcm_wav_source(src_path, &tools) {
                Ok((pcm_src, tmp_src)) => {
                    let bytes = fs::read(&pcm_src).ok();
                    if let Some(t) = tmp_src {
                        let _ = fs::remove_file(t);
                    }
                    if let Some(ref b) = bytes {
                        analysis_to_save = analyze_wav_bytes(b).ok();
                    }
                    build_similar_style_seed_from_wav(&take, bytes.as_deref())
                }
                Err(_) => build_similar_style_seed_from_wav(&take, None),
            }
        } else {
            build_similar_style_seed_from_wav(&take, None)
        }
    } else {
        build_similar_style_seed_from_wav(&take, None)
    };

    if let Some(a) = analysis_to_save.as_ref() {
        if let Ok(json_str) = serde_json::to_string(a) {
            if let Ok(guard) = state.db.lock() {
                let _ = guard.save_take_analysis(&take.id, &json_str);
            }
        }
    }

    Ok(seed)
}

#[tauri::command(rename_all = "snake_case")]
fn build_similar_style_seed_cmd(
    state: State<'_, AppState>,
    take_id: String,
) -> Result<SimilarStyleSeed, String> {
    build_similar_style_seed_core(state.inner(), take_id)
}

#[tauri::command(rename_all = "snake_case")]
fn inspect_wav_samples_cmd(state: State<'_, AppState>, take_id: String) -> Result<WavSampleInfo, String> {
    let (take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard
            .get_take(&take_id)?
            .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };
    let fp = take.file_path.ok_or_else(|| "Skladba nemá audio soubor.".to_string())?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&fp), &tools)?;
    let res = inspect_wav_samples(&pcm_src);
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    res
}

#[tauri::command(rename_all = "snake_case")]
fn get_take_edit_state_cmd(state: State<'_, AppState>, take_id: String) -> Result<Option<String>, String> {
    state.db.lock().map_err(|_| "DB lock")?.get_take_edit_state(&take_id)
}

#[tauri::command(rename_all = "snake_case")]
fn save_take_edit_state_cmd(
    state: State<'_, AppState>,
    take_id: String,
    state_json: String,
) -> Result<(), String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .save_take_edit_state(&take_id, &state_json)
}

#[tauri::command(rename_all = "snake_case")]
fn render_edited_take_cmd(
    state: State<'_, AppState>,
    take_id: String,
    editor_state: EditorState,
    title_suffix: Option<String>,
) -> Result<TakeRecord, String> {
    let (parent, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard
            .get_take(&take_id)?
            .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };
    let src_fp = parent
        .file_path
        .clone()
        .ok_or_else(|| "Skladba nemá audio soubor.".to_string())?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&src_fp), &tools)?;
    let embed_ai =
        !parent.provider_origin.starts_with("import:") && parent.source_origin_kind != "imported";
    let out_dir = state.media_dir.join(&parent.session_id);
    let out_path = out_dir.join(format!("edit_{}.wav", Uuid::new_v4()));
    let job_id = format!("edit_{}", Uuid::new_v4());
    let rendered = render_editor_state_wav(
        &pcm_src,
        &out_path,
        &editor_state,
        embed_ai,
        &parent.model_revision,
        &job_id,
    );
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    let rendered = rendered?;
    let suffix = title_suffix
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Edit".to_string());
    insert_derived_take(
        &state,
        &parent,
        DerivedTakeSpec {
            title_suffix_en: &suffix,
            title_suffix_cs: &suffix,
            role: "edit",
            out: rendered,
            new_seed: parent.seed,
            note_prompt: &parent.prompt,
            is_dsp_synth: false,
            force_imported_origin: false,
            mix_sources: parent.mix_sources.clone(),
        },
    )
}

#[tauri::command(rename_all = "snake_case")]
fn get_mixer_state_cmd(
    state: State<'_, AppState>,
    session_id: String,
    take_id: Option<String>,
) -> Result<Option<String>, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_mixer_state(&session_id, take_id.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
fn save_mixer_state_cmd(
    state: State<'_, AppState>,
    session_id: String,
    take_id: Option<String>,
    state_json: String,
) -> Result<(), String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .save_mixer_state(&session_id, take_id.as_deref(), &state_json)
}

#[tauri::command(rename_all = "snake_case")]
fn render_mixer_take_cmd(
    state: State<'_, AppState>,
    session_id: String,
    parent_take_id: Option<String>,
    mixer_state: MixerState,
    title_suffix: Option<String>,
) -> Result<(TakeRecord, MixerRenderResult), String> {
    render_mixer_take(state.inner(), session_id, parent_take_id, mixer_state, title_suffix)
}

fn render_mixer_take(
    state: &AppState,
    session_id: String,
    parent_take_id: Option<String>,
    mixer_state: MixerState,
    title_suffix: Option<String>,
) -> Result<(TakeRecord, MixerRenderResult), String> {
    let takes = {
        let db = state.db.lock().map_err(|_| "DB lock")?;
        db.get_session(&session_id)?.filter(|s| s.deleted_at.is_none())
            .ok_or("Mixer project does not exist.")?;
        db.list_takes(Some(&session_id))?
    };
    let parent_opt = parent_take_id.as_ref().map(|pid|
        takes.iter().find(|t| t.id == *pid).ok_or("Mixer parent not in this project.")
    ).transpose()?;
    let out_dir = state.media_dir.join(&session_id);
    let stems_dir = out_dir.join("stems");
    // Match real files to this project's records, never to client labels or channel IDs.
    let mut tracks = std::collections::HashMap::new();
    for t in &takes {
        if let Some(path) = t.file_path.as_ref().and_then(|p| fs::canonicalize(p).ok()) {
            tracks.entry(path).and_modify(|v| *v = None).or_insert(Some(t));
        }
    }
    let inputs: Vec<_> = mixer_state.active_channels().into_iter().map(|ch| {
        let path = fs::canonicalize(&ch.file_path).ok()?;
        if let Some(owner) = tracks.get(&path) {
            return owner.map(|t| (t, false));
        }
        let rel = path.strip_prefix(fs::canonicalize(&stems_dir).ok()?).ok()?;
        let id = rel.components().next()?.as_os_str().to_str()?;
        takes.iter().find(|t| t.id == id).map(|t| (t, true))
    }).collect();
    let imported = |t: &TakeRecord| t.provider_origin.starts_with("import:") || t.source_origin_kind == "imported";
    let has_import = inputs.iter().any(|input| input.is_none_or(|(t, _)| imported(t)));
    let embed_ai = parent_opt.is_some_and(|t| !imported(t)) && !has_import;
    let out_path = out_dir.join(format!("mix_{}.wav", Uuid::new_v4()));
    let job_id = format!("mix_{}", Uuid::new_v4());
    let model_rev = parent_opt
        .as_ref()
        .map(|p| p.model_revision.as_str())
        .unwrap_or("multitrack-mix");
    let mut res = render_multitrack_mix_wav(&mixer_state, &out_path, embed_ai, model_rev, &job_id)?;
    res.any_imported |= has_import;
    let mut mix_sources = Vec::with_capacity(inputs.len());
    {
        let db = state.db.lock().map_err(|_| "DB lock")?;
        for (input, hash) in inputs.into_iter().zip(&res.channel_hashes) {
            let public_eligible = if let Some((t, is_stem)) = input {
                let verified = if is_stem {
                    db.is_known_stem(&t.id, hash)?
                } else {
                    t.sha256.as_ref() == Some(hash)
                };
                verified && sync::check_public_eligibility_chain(&db, t).is_ok()
            } else {
                false
            };
            mix_sources.push(db::MixSource {
                take_id: input.map(|(t, _)| t.id.clone()),
                provider_origin: input.map(|(t, _)| t.provider_origin.clone())
                    .unwrap_or_else(|| "import:unknown".into()),
                sha256: hash.clone(),
                public_eligible,
            });
        }
    }
    let suffix = title_suffix
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Mix".to_string());

    let take = if let Some(parent) = parent_opt {
        insert_derived_take(
            state,
            parent,
            DerivedTakeSpec {
                title_suffix_en: &suffix,
                title_suffix_cs: &suffix,
                role: "mix",
                out: res.output.clone(),
                new_seed: parent.seed,
                note_prompt: &parent.prompt,
                is_dsp_synth: false,
                force_imported_origin: res.any_imported,
                mix_sources,
            },
        )?
    } else {
        let now = Utc::now().to_rfc3339();
        let tid = format!("take_{}", Uuid::new_v4());
        let origin = if res.any_imported {
            "import:mixed-source".to_string()
        } else {
            "private:multitrack-mix".to_string()
        };
        let t = TakeRecord {
            id: tid,
            session_id,
            parent_take_id: None,
            title_en: format!("Multitrack {suffix}"),
            title_cs: format!("Multitrack {suffix}"),
            prompt: "Multitrack mixer bounce".to_string(),
            lyrics: None,
            genre: "mix".to_string(),
            mood: "neutral".to_string(),
            tags: vec!["mix".to_string()],
            bpm: 120,
            duration_sec: res.output.duration_sec,
            requested_duration_sec: Some(res.output.duration_sec),
            duration_bucket: res.output.duration_bucket.clone(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: false,
            seed: 0,
            provider_id: "mixer_local".to_string(),
            provider_origin: origin,
            model_revision: "multitrack-mix".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some(res.output.file_path.clone()),
            audio_format: "wav".to_string(),
            file_bytes: res.output.file_bytes,
            sha256: Some(res.output.sha256.clone()),
            peaks_hex: Some(res.output.peaks_hex.clone()),
            qa_json: serde_json::to_string(&res.output.qa).ok(),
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
            take_role: "mix".to_string(),
            branch_name: Some(suffix),
            user_notes: None,
            rating: None,
            color_label: None,
            revision_of_track_id: None,
            original_file_path: None,
            mix_sources,
            source_origin_kind: if res.any_imported { "imported" } else { "generated" }.to_string(),
            created_at: now.clone(),
            updated_at: now,
        };
        state.db.lock().map_err(|_| "DB lock")?.insert_take(&t)?;
        t
    };
    Ok((take, res))
}

#[tauri::command(rename_all = "snake_case")]
fn preview_daw_export_cmd(opts: DawExportOptions) -> Result<Vec<DawExportPlanItem>, String> {
    let mut normalized = opts;
    if normalized.output_dir.trim().is_empty() {
        let base = dirs::desktop_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        normalized.output_dir = base
            .join("LocalioSound_DAW_Export")
            .to_string_lossy()
            .to_string();
    }
    preview_daw_export(&normalized)
}

#[tauri::command(rename_all = "snake_case")]
fn execute_daw_export_cmd(opts: DawExportOptions) -> Result<DawExportResult, String> {
    let mut normalized = opts;
    if normalized.output_dir.trim().is_empty() {
        let base = dirs::desktop_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        normalized.output_dir = base
            .join("LocalioSound_DAW_Export")
            .to_string_lossy()
            .to_string();
    }
    execute_daw_export(&normalized)
}

// ---------- Stage 1.4 Optional AI Assistance Commands ----------

pub(crate) fn analyze_take_audio_core(
    state: &AppState,
    take_id: String,
    force_recompute: bool,
) -> Result<AudioAnalysisReport, String> {
    let (take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        if !force_recompute {
            if let Some(raw) = guard.get_take_analysis(&take_id)? {
                if let Ok(parsed) = serde_json::from_str::<AudioAnalysisReport>(&raw) {
                    return Ok(parsed);
                }
            }
        }
        let t = guard
            .get_take(&take_id)?
            .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };
    let fp = take.file_path.ok_or_else(|| "Skladba nemá audio soubor.".to_string())?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&fp), &tools)?;
    let report = analyze_audio_structure(&pcm_src);
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    let report = report?;
    if let Ok(js) = serde_json::to_string(&report) {
        let _ = state
            .db
            .lock()
            .map(|g| g.save_take_analysis(&take_id, &js));
    }
    Ok(report)
}

#[tauri::command(rename_all = "snake_case")]
fn analyze_take_audio_cmd(
    state: State<'_, AppState>,
    take_id: String,
    force_recompute: Option<bool>,
) -> Result<AudioAnalysisReport, String> {
    analyze_take_audio_core(state.inner(), take_id, force_recompute.unwrap_or(false))
}

#[tauri::command(rename_all = "snake_case")]
fn save_take_analysis_cmd(
    state: State<'_, AppState>,
    take_id: String,
    analysis: AudioAnalysisReport,
) -> Result<(), String> {
    let js = serde_json::to_string(&analysis).map_err(|e| e.to_string())?;
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .save_take_analysis(&take_id, &js)
}

#[tauri::command(rename_all = "snake_case")]
fn propose_smart_cuts_cmd(
    state: State<'_, AppState>,
    take_id: String,
    target_sec: i32,
) -> Result<Vec<SmartCutCandidate>, String> {
    let report = analyze_take_audio_cmd(state, take_id, Some(false))?;
    Ok(propose_smart_cuts(&report, target_sec))
}

#[tauri::command(rename_all = "snake_case")]
fn analyze_mastering_advice_cmd(
    state: State<'_, AppState>,
    take_id: String,
    target_lufs: Option<f64>,
) -> Result<MasteringAdvice, String> {
    let (take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard
            .get_take(&take_id)?
            .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };
    let fp = take.file_path.ok_or_else(|| "Skladba nemá audio soubor.".to_string())?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&fp), &tools)?;
    let res = analyze_mastering_advice(&pcm_src, target_lufs.unwrap_or(-16.0));
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    res
}

fn valid_preview_path(media_dir: &std::path::Path, path: &std::path::Path) -> bool {
    path.parent().is_some_and(|p| p == media_dir.join("mastering_previews"))
        && path.extension().is_some_and(|e| e == "wav")
        && path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| Uuid::parse_str(s).is_ok())
}

fn prune_mastering_previews(media_dir: &std::path::Path) {
    // The modal normally releases each file immediately. Sweep abandoned renders
    // after a crash, allowing other running windows to finish their comparison.
    let Ok(files) = fs::read_dir(media_dir.join("mastering_previews")) else { return; };
    for file in files.flatten() {
        let age = file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|d| d.as_secs() > 86400) && valid_preview_path(media_dir, &file.path()) {
            let _ = fs::remove_file(file.path());
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
fn discard_mastering_preview_cmd(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !valid_preview_path(&state.media_dir, &path) {
        return Err("Invalid mastering preview path.".into());
    }
    match fs::remove_file(path) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.to_string()),
        _ => Ok(()),
    }
}

#[tauri::command(rename_all = "snake_case")]
fn render_mastering_preview_cmd(
    state: State<'_, AppState>,
    take_id: String,
    target_lufs: f64,
    voiceover_pocket: bool,
    warmth_eq: bool,
    fade_in_sec: f64,
    fade_out_sec: f64,
) -> Result<String, String> {
    let (take, custom_ff, custom_fp) = {
        let guard = state.db.lock().map_err(|_| "DB lock")?;
        let t = guard
            .get_take(&take_id)?
            .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
        let ff = guard.get_setting("ffmpeg_path").ok().flatten();
        let fp = guard.get_setting("ffprobe_path").ok().flatten();
        (t, ff, fp)
    };
    let fp = take.file_path.ok_or_else(|| "Skladba nemá audio soubor.".to_string())?;
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let preview_dir = state.media_dir.join("mastering_previews");
    fs::create_dir_all(&preview_dir).map_err(|e| e.to_string())?;
    let preview_path = preview_dir.join(format!("{}.wav", Uuid::new_v4()));
    let (pcm_src, tmp_src) = ensure_pcm_wav_source(std::path::Path::new(&fp), &tools)?;
    let embed_ai =
        !take.provider_origin.starts_with("import:") && take.source_origin_kind != "imported";
    let out = apply_mastering_chain_wav_with_provenance(
        &pcm_src,
        &preview_path,
        target_lufs,
        voiceover_pocket,
        warmth_eq,
        fade_in_sec,
        fade_out_sec,
        &take.model_revision,
        &format!("prev_{}", take.id),
        embed_ai,
    );
    if let Some(t) = tmp_src {
        let _ = fs::remove_file(t);
    }
    if out.is_err() {
        let _ = fs::remove_file(&preview_path);
    }
    Ok(out?.file_path)
}

#[tauri::command]
fn list_prompt_templates_cmd(state: State<'_, AppState>) -> Result<Vec<PromptTemplateRecord>, String> {
    state.db.lock().map_err(|_| "DB lock")?.list_prompt_templates()
}

#[tauri::command]
fn save_prompt_template_cmd(
    state: State<'_, AppState>,
    template: PromptTemplateRecord,
) -> Result<PromptTemplateRecord, String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .save_prompt_template(&template)
}

#[tauri::command(rename_all = "snake_case")]
fn delete_prompt_template_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .delete_prompt_template(&id)
}

#[tauri::command]
fn export_prompt_templates_json_cmd(state: State<'_, AppState>) -> Result<String, String> {
    let items = state.db.lock().map_err(|_| "DB lock")?.list_prompt_templates()?;
    let payload = serde_json::json!({
        "format": "localiosound-prompt-templates-v1",
        "templates": items,
    });
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
fn import_prompt_templates_json_cmd(
    state: State<'_, AppState>,
    json_str: String,
) -> Result<usize, String> {
    let val: Value = serde_json::from_str(&json_str).map_err(|e| format!("Invalid template JSON: {e}"))?;
    let arr = val["templates"]
        .as_array()
        .ok_or_else(|| "Missing 'templates' array in JSON.".to_string())?;
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    let mut count = 0usize;
    for entry in arr {
        let name = entry["name"].as_str().unwrap_or("").trim();
        let prompt = entry["prompt"].as_str().unwrap_or("").trim();
        if name.is_empty() || prompt.is_empty() {
            continue;
        }
        let rec = PromptTemplateRecord {
            id: String::new(),
            name: name.to_string(),
            category: entry["category"].as_str().unwrap_or("general").to_string(),
            prompt: prompt.to_string(),
            negative_prompt: entry["negative_prompt"].as_str().map(String::from),
            genre: entry["genre"].as_str().unwrap_or("cinematic").to_string(),
            mood: entry["mood"].as_str().unwrap_or("warm").to_string(),
            bpm: entry["bpm"].as_i64().unwrap_or(110) as i32,
            duration_sec: entry["duration_sec"].as_i64().unwrap_or(30) as i32,
            sections_json: entry["sections_json"].as_str().map(String::from),
            voice: entry["voice"].as_str().unwrap_or("instrumental").to_string(),
            vocal_language: entry["vocal_language"].as_str().unwrap_or("en").to_string(),
            voiceover_safe: entry["voiceover_safe"].as_bool().unwrap_or(true),
            notes: entry["notes"].as_str().map(String::from),
            created_at: String::new(),
        };
        guard.save_prompt_template(&rec)?;
        count += 1;
    }
    Ok(count)
}

// ---------- Stage 1.5 Video Studio Commands ----------

#[tauri::command(rename_all = "snake_case")]
fn render_accurate_video_preview_cmd(
    state: State<'_, AppState>,
    opts: AccuratePreviewOptions,
) -> Result<AccuratePreviewResult, String> {
    let (custom_ff, custom_fp) = {
        let g = state.db.lock().map_err(|_| "DB lock")?;
        (
            g.get_setting("ffmpeg_path").ok().flatten(),
            g.get_setting("ffprobe_path").ok().flatten(),
        )
    };
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let ff = tools
        .ffmpeg_path
        .ok_or_else(|| "FFMPEG_REQUIRED: FFmpeg není nalezen. Otevřete Nápovědu -> Video mix.".to_string())?;
    let cache_dir = state.media_dir.join("video_preview_cache");
    render_accurate_video_preview(std::path::Path::new(&ff), &opts, &cache_dir)
}

pub(crate) fn analyze_video_core(
    state: &AppState,
    video_path: String,
    detect_scenes: bool,
    detect_speech: bool,
) -> Result<VideoAnalysisReport, String> {
    let (custom_ff, custom_fp) = {
        let g = state.db.lock().map_err(|_| "DB lock")?;
        (
            g.get_setting("ffmpeg_path").ok().flatten(),
            g.get_setting("ffprobe_path").ok().flatten(),
        )
    };
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let ff = tools
        .ffmpeg_path
        .ok_or_else(|| "FFMPEG_REQUIRED: FFmpeg není nalezen. Otevřete Nápovědu -> Video mix.".to_string())?;
    let fp = tools
        .ffprobe_path
        .ok_or_else(|| "FFMPEG_REQUIRED: FFprobe není nalezen.".to_string())?;
    analyze_video_local(
        std::path::Path::new(&ff),
        std::path::Path::new(&fp),
        std::path::Path::new(&video_path),
        detect_scenes,
        detect_speech,
    )
}

#[tauri::command(rename_all = "snake_case")]
fn analyze_video_local_cmd(
    state: State<'_, AppState>,
    video_path: String,
    detect_scenes: bool,
    detect_speech: bool,
) -> Result<VideoAnalysisReport, String> {
    analyze_video_core(state.inner(), video_path, detect_scenes, detect_speech)
}

#[tauri::command(rename_all = "snake_case")]
fn build_video_music_plan_cmd(
    state: State<'_, AppState>,
    session_id: String,
    analysis: VideoAnalysisReport,
) -> Result<Vec<MusicCueSuggestion>, String> {
    let takes = state.db.lock().map_err(|_| "DB lock")?.list_takes(Some(&session_id))?;
    Ok(build_video_music_plan(&analysis, &takes))
}

#[tauri::command(rename_all = "snake_case")]
fn get_video_timeline_cmd(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Option<String>, String> {
    state.db.lock().map_err(|_| "DB lock")?.get_video_timeline(&session_id)
}

#[tauri::command(rename_all = "snake_case")]
fn save_video_timeline_cmd(
    state: State<'_, AppState>,
    session_id: String,
    state_json: String,
) -> Result<(), String> {
    let parsed: VideoTimelineState = serde_json::from_str(&state_json)
        .map_err(|e| format!("Invalid video timeline JSON: {e}"))?;
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    validate_video_timeline_clips(&guard, &state.media_dir, &session_id, &parsed, false)?;
    guard.save_video_timeline(&session_id, &state_json)
}

#[tauri::command(rename_all = "snake_case")]
fn render_multiclip_video_timeline_cmd(
    state: State<'_, AppState>,
    timeline: VideoTimelineState,
    output_path: Option<String>,
    session_id: Option<String>,
) -> Result<VideoMixResult, String> {
    let (custom_ff, custom_fp) = {
        let g = state.db.lock().map_err(|_| "DB lock")?;
        if let Some(ref sid) = session_id {
            validate_video_timeline_clips(&g, &state.media_dir, sid, &timeline, true)?;
        } else {
            for clip in &timeline.clips {
                if !std::path::Path::new(&clip.file_path).is_file() {
                    return Err(format!(
                        "TIMELINE_MISSING_MEDIA: Clip '{}' audio file is missing: {}",
                        clip.label, clip.file_path
                    ));
                }
            }
        }
        (
            g.get_setting("ffmpeg_path").ok().flatten(),
            g.get_setting("ffprobe_path").ok().flatten(),
        )
    };
    let tools = detect_media_tools(custom_ff.as_deref(), custom_fp.as_deref());
    let ff = tools
        .ffmpeg_path
        .ok_or_else(|| "FFMPEG_REQUIRED: FFmpeg není nalezen. Otevřete Nápovědu -> Video mix.".to_string())?;
    let mut effective_timeline = timeline;
    if let Some(ref fp) = tools.ffprobe_path {
        let vpath = std::path::Path::new(&effective_timeline.video_path);
        if vpath.is_file() {
            if let Ok(probe) = probe_video(std::path::Path::new(fp), vpath) {
                effective_timeline.has_audio = probe.has_audio;
                if probe.duration_sec.is_finite() && probe.duration_sec > 0.5 {
                    effective_timeline.video_duration_sec = probe.duration_sec;
                }
            }
        }
    }
    let dst = match output_path.filter(|s| !s.trim().is_empty()) {
        Some(p) => PathBuf::from(p),
        None => default_video_output_path(
            std::path::Path::new(&effective_timeline.video_path),
            effective_timeline.video_mode == "audio_only_wav",
        ),
    };
    render_multiclip_video_timeline(
        std::path::Path::new(&ff),
        &effective_timeline,
        &dst,
        &tools.recommended_video_encoder,
    )
}

// ---------- Stage 2.0 Feasibility Prototype Commands ----------

#[tauri::command]
fn inspect_local_hardware_cmd() -> LocalHardwareReport {
    inspect_local_hardware()
}

#[tauri::command(rename_all = "snake_case")]
fn compare_backup_with_session_cmd(
    state: State<'_, AppState>,
    session_id: String,
    archive_path: String,
) -> Result<ArchiveSyncPreview, String> {
    let guard = state.db.lock().map_err(|_| "DB lock")?;
    compare_backup_archive_with_session(&guard, &session_id, std::path::Path::new(&archive_path))
}

#[tauri::command(rename_all = "snake_case")]
fn preview_localiobuzz_draft_cmd(
    state: State<'_, AppState>,
    take_id: String,
    description: String,
    tags: Vec<String>,
    output_dir: Option<String>,
) -> Result<LocalioBuzzDraftPreview, String> {
    let take = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_take(&take_id)?
        .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
    let dir = output_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::desktop_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("LocalioBuzz_Drafts")
        });
    Ok(preview_localiobuzz_draft(&take, &description, &tags, &dir))
}

#[tauri::command(rename_all = "snake_case")]
fn export_localiobuzz_draft_cmd(
    state: State<'_, AppState>,
    take_id: String,
    description: String,
    tags: Vec<String>,
    output_dir: Option<String>,
) -> Result<LocalioBuzzDraftResult, String> {
    let take = state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .get_take(&take_id)?
        .ok_or_else(|| "Skladba nebyla nalezena.".to_string())?;
    let dir = output_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::desktop_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("LocalioBuzz_Drafts")
        });
    export_localiobuzz_draft_bundle(&take, &description, &tags, &dir)
}

#[tauri::command]
async fn get_mcp_status(state: State<'_, AppState>) -> Result<mcp::McpStatusSnapshot, String> {
    Ok(mcp::get_status_snapshot(state.inner()))
}

#[tauri::command(rename_all = "snake_case")]
async fn update_mcp_settings(
    state: State<'_, AppState>,
    settings: mcp::McpSettings,
) -> Result<mcp::McpStatusSnapshot, String> {
    mcp::update_settings_and_apply(state.inner(), settings).await
}

#[tauri::command]
async fn regenerate_mcp_token(state: State<'_, AppState>) -> Result<mcp::McpStatusSnapshot, String> {
    let token = mcp::regenerate_mcp_token()?;
    state.mcp.set_runtime_token(token);
    Ok(mcp::get_status_snapshot(state.inner()))
}

#[tauri::command(rename_all = "snake_case")]
async fn get_mcp_client_config(
    state: State<'_, AppState>,
    client_id: String,
) -> Result<mcp::McpClientSnippet, String> {
    mcp::get_client_config_with_secret(state.inner(), &client_id)
}

fn main() {
    let data_dir = resolve_data_dir();
    let db_path = data_dir.join("studio.db");
    let media_dir = data_dir.join("media");
    let _ = fs::create_dir_all(&media_dir);

    let stdio = std::env::args().any(|a| a == "--mcp");
    let db = if stdio { StudioDb::open_for_mcp(&db_path) } else { StudioDb::open(&db_path) }
        .expect("failed to initialize LocalioSound Studio SQLite database");
    if db.recovered_queues {
        prune_orphaned_upload_staging(&media_dir, &db);
    prune_mastering_previews(&media_dir);
    }
    let cloud_url = std::env::var("LOCALIOSOUND_CLOUD_URL")
        .unwrap_or_else(|_| DEFAULT_CLOUD_URL.to_string());

    let app_state = AppState {
        db: std::sync::Arc::new(Mutex::new(db)),
        http: build_safe_http_client(),
        media_dir,
        cloud_url,
        mcp: std::sync::Arc::new(mcp::McpRuntime::new()),
        app_handle: std::sync::Arc::new(Mutex::new(None)),
    };

    if stdio {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to initialize tokio runtime for MCP stdio mode");
        let res = rt.block_on(mcp::run_mcp_stdio(app_state));
        if let Err(err) = res {
            eprintln!("LocalioSound Studio MCP stdio error: {err}");
            std::process::exit(1);
        }
        return;
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let st = app.state::<AppState>().inner().clone();
            if let Ok(mut slot) = st.app_handle.lock() {
                *slot = Some(app.handle().clone());
            }
            let initial_lang = st
                .db
                .lock()
                .ok()
                .and_then(|g| g.get_setting("lang").ok().flatten())
                .and_then(|raw| serde_json::from_str::<String>(&raw).ok())
                .unwrap_or_else(|| "cs".to_string());
            let _ = menu::apply_app_menu(app.handle(), &initial_lang);
            mcp::auto_start_if_enabled(st);
            Ok(())
        })
        .on_menu_event(|app_handle, event| {
            let id = event.id().as_ref().to_string();
            let _ = app_handle.emit_to("main", menu::STUDIO_MENU_ACTION_EVENT, serde_json::json!({ "action": id }));
        })
        .manage(app_state)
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
            list_all_cuts,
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
            detect_cli_agents_cmd,
            export_voice_lora_colab_cmd,
            pick_colab_file_cmd,
            import_voice_colab_checkpoint_cmd,
            export_audiobook_colab_cmd,
            import_audiobook_colab_wavs_cmd,
            producer_agent_chat_cmd,
            execute_producer_action_cmd,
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
            get_app_identity,
            get_safe_diagnostics,
            set_menu_language,
            fetch_my_desktop_tracks_page_cmd,
            sync_published_statuses_cmd,
            trash_session_cmd,
            trash_take_cmd,
            trash_cut_cmd,
            restore_trash_item_cmd,
            list_trash_cmd,
            preview_delete_impact_cmd,
            empty_trash_cmd,
            preview_project_backup,
            export_project_backup,
            pick_backup_archive,
            restore_project_backup,
            estimate_generation_cost_cmd,
            enqueue_generation_batch,
            run_generation_job,
            list_generation_queue,
            cancel_generation_job,
            clear_finished_generation_jobs,
            update_take_annotations_cmd,
            list_collections_cmd,
            create_collection_cmd,
            delete_collection_cmd,
            toggle_take_collection_cmd,
            list_saved_filters_cmd,
            save_filter_cmd,
            delete_saved_filter_cmd,
            bulk_update_take_tags_cmd,
            find_duplicate_takes_cmd,
            get_production_analytics_cmd,
            fetch_curator_recent_tracks_cmd,
            pick_local_audio_cmd,
            import_local_audio_cmd,
            build_similar_style_seed_cmd,
            inspect_wav_samples_cmd,
            get_take_edit_state_cmd,
            save_take_edit_state_cmd,
            render_edited_take_cmd,
            get_mixer_state_cmd,
            save_mixer_state_cmd,
            render_mixer_take_cmd,
            preview_daw_export_cmd,
            execute_daw_export_cmd,
            analyze_take_audio_cmd,
            save_take_analysis_cmd,
            propose_smart_cuts_cmd,
            analyze_mastering_advice_cmd,
            render_mastering_preview_cmd,
            discard_mastering_preview_cmd,
            list_prompt_templates_cmd,
            save_prompt_template_cmd,
            delete_prompt_template_cmd,
            export_prompt_templates_json_cmd,
            import_prompt_templates_json_cmd,
            render_accurate_video_preview_cmd,
            analyze_video_local_cmd,
            build_video_music_plan_cmd,
            get_video_timeline_cmd,
            save_video_timeline_cmd,
            render_multiclip_video_timeline_cmd,
            inspect_local_hardware_cmd,
            compare_backup_with_session_cmd,
            preview_localiobuzz_draft_cmd,
            export_localiobuzz_draft_cmd,
            get_mcp_status,
            update_mcp_settings,
            regenerate_mcp_token,
            get_mcp_client_config,
            voice_commands::list_voice_engines_cmd,
            voice_commands::save_voice_engine_cmd,
            voice_commands::delete_voice_engine_cmd,
            voice_commands::test_voice_engine_cmd,
            voice_commands::list_voice_profiles_cmd,
            voice_commands::prepare_voice_sample_cmd,
            voice_commands::save_recorded_voice_sample_cmd,
            voice_commands::save_voice_profile_cmd,
            voice_commands::delete_voice_profile_cmd,
            voice_commands::synthesize_voice_clip_cmd,
            voice_commands::send_voice_clip_to_session_cmd,
            voice_commands::list_pronunciation_rules_cmd,
            voice_commands::save_pronunciation_rule_cmd,
            voice_commands::delete_pronunciation_rule_cmd,
            voice_commands::list_speech_projects_cmd,
            voice_commands::create_speech_project_cmd,
            voice_commands::delete_speech_project_cmd,
            voice_commands::get_speech_project_detail_cmd,
            voice_commands::pick_audiobook_file_cmd,
            voice_commands::import_audiobook_source_cmd,
            voice_commands::update_speech_segment_cmd,
            voice_commands::generate_speech_segment_cmd,
            voice_commands::verify_speech_segment_qa_cmd,
            voice_commands::auto_cast_audiobook_llm_cmd,
            voice_commands::export_audiobook_cmd,
            voice_commands::prepare_video_dub_cmd,
            voice_commands::transcribe_video_dub_cmd,
            voice_commands::fit_dub_cue_isochrony_llm_cmd,
            voice_commands::extract_speaker_clone_from_dub_cmd,
            voice_commands::render_video_dub_mp4_cmd,
            voice_commands::add_speech_segment_cmd,
            voice_commands::delete_speech_segment_cmd,
            voice_commands::render_dub_preview_audio_cmd,
            voice_commands::clone_voice_to_elevenlabs_cmd,
            voice_commands::list_voice_training_jobs_cmd,
            voice_commands::build_voice_training_dataset_cmd,
            voice_commands::preview_normalized_text_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while building LocalioSound Studio desktop app");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::types::default_capabilities;

    #[test]
    fn create_unique_dir_never_reuses_existing_pack_folder() {
        let root = std::env::temp_dir().join(format!("ls_pack_uniq_{}", Uuid::new_v4()));
        let d1 = create_unique_dir(&root, "LocalioSound_Pack_test_20261225_220000").unwrap();
        let d2 = create_unique_dir(&root, "LocalioSound_Pack_test_20261225_220000").unwrap();
        assert_ne!(d1, d2);
        assert!(d1.is_dir());
        assert!(d2.is_dir());
        assert!(d2.to_string_lossy().ends_with("-2"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cost_estimator_separates_local_credits_and_unknown_byok() {
        let now = Utc::now().to_rfc3339();
        let mk_prov = |id: &str, kind: ProviderKind| ProviderConfigRecord {
            id: id.to_string(),
            kind: kind.clone(),
            name: id.to_string(),
            enabled: true,
            is_default: false,
            base_url: None,
            model_id: None,
            endpoint_id: None,
            distribution_rights: default_distribution_rights(&kind).to_string(),
            allowed_host: None,
            config_json: "{}".to_string(),
            capabilities: default_capabilities(&kind),
            created_at: now.clone(),
            updated_at: now.clone(),
        };

        let local_est = estimate_generation_cost(&mk_prov("p_loc", ProviderKind::LocalAcestep), 3, 30);
        assert_eq!(local_est.unit, "local_free");
        assert_eq!(local_est.total_amount, Some(0.0));

        let cloud_est = estimate_generation_cost(&mk_prov("p_cld", ProviderKind::LocaliosoundCloud), 4, 30);
        assert_eq!(cloud_est.unit, "credits");
        assert_eq!(cloud_est.amount_per_variant, Some(1.0));
        assert_eq!(cloud_est.total_amount, Some(4.0));

        let byok_est = estimate_generation_cost(&mk_prov("p_byok", ProviderKind::FalAi), 2, 30);
        assert_eq!(byok_est.unit, "unknown");
        assert_eq!(byok_est.amount_per_variant, None);
        assert_eq!(byok_est.total_amount, None);
    }

    #[test]
    fn classify_generation_error_separates_definite_rejections_from_ambiguous_failures() {
        assert_eq!(classify_generation_error_status("LocalioSound Cloud HTTP 400: bad input"), "failed");
        assert_eq!(classify_generation_error_status("Please sign in to your LocalioSound account."), "failed");
        assert_eq!(classify_generation_error_status("Provider HTTP 422 invalid duration"), "failed");
        assert_eq!(classify_generation_error_status("error sending request for url: connection closed"), "unknown_outcome");
        assert_eq!(classify_generation_error_status("request timed out"), "unknown_outcome");
        assert_eq!(classify_generation_error_status("LocalioSound Cloud HTTP 502 Bad Gateway"), "unknown_outcome");
        assert_eq!(
            classify_generation_error_status("GENERATION_RESPONSE_UNKNOWN: Could not read the generation response: error decoding response body"),
            "unknown_outcome",
        );
    }

    #[test]
    fn similar_style_seed_extracts_measurements_and_avoids_import_boilerplate() {
        let wav = audio::synthesize_demo_wav_styled(
            &audio::SynthStyleParams {
                prompt: "warm cinematic piano pulse",
                bpm: 124,
                seed: 77,
                musical_key: Some("A minor"),
                energy_level: 4,
                role_hint: Some("main"),
                outro_resolve: false,
            },
            10,
            &audio::AudioProvenance {
                model_revision: "test-synth",
                job_id: "job_sim_seed",
            },
        );
        let now = Utc::now().to_rfc3339();
        let take = TakeRecord {
            id: "take_imp_seed".to_string(),
            session_id: "sess_imp".to_string(),
            parent_take_id: None,
            title_en: "My Track".to_string(),
            title_cs: "Moje skladba".to_string(),
            prompt: "Imported local audio (WAV)".to_string(),
            lyrics: None,
            genre: "import".to_string(),
            mood: "neutral".to_string(),
            tags: vec!["import".to_string()],
            bpm: 120,
            duration_sec: 10,
            requested_duration_sec: Some(10),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: false,
            seed: 0,
            provider_id: "import_local".to_string(),
            provider_origin: "import:local-file".to_string(),
            model_revision: "import-wav".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: None,
            audio_format: "wav".to_string(),
            file_bytes: wav.len() as i64,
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
            take_role: "import".to_string(),
            branch_name: Some("Import".to_string()),
            user_notes: None,
            rating: None,
            color_label: None,
            revision_of_track_id: None,
            original_file_path: None,
            mix_sources: vec![],
            source_origin_kind: "imported".to_string(),
            created_at: now.clone(),
            updated_at: now,
        };

        let seed = build_similar_style_seed_from_wav(&take, Some(&wav));
        assert!(seed.is_imported);
        assert!(!seed.suggested_prompt.contains("Imported local audio"));
        assert!((40..=240).contains(&seed.detected_bpm));
        assert!(!seed.tonal_summary_cs.is_empty());
        assert!(!seed.tonal_summary_en.is_empty());
        assert_ne!(seed.suggested_genre, "import");
    }

    #[test]
    fn custom_tempo_bypasses_style_dna_bpm_clamp_and_prompt_range() {
        let dna = SessionStyleDna {
            enabled: true,
            musical_key: "A minor".to_string(),
            bpm_min: 90,
            bpm_max: 106,
            ..Default::default()
        };

        let (clamped_bpm, clamped_dna) =
            compute_effective_generation_bpm_and_dna(136, Some("C major"), Some(&dna), false);
        assert_eq!(clamped_bpm, 106);
        let (clamped_prompt, _) =
            compose_styled_prompt("energetic groove", clamped_dna.as_ref(), None, None, None);
        assert!(clamped_prompt.contains("90–106 BPM range"));

        let (free_bpm, free_dna) =
            compute_effective_generation_bpm_and_dna(136, Some("C major"), Some(&dna), true);
        assert_eq!(free_bpm, 136);
        let (free_prompt, _) =
            compose_styled_prompt("energetic groove", free_dna.as_ref(), None, None, None);
        assert!(free_prompt.contains("136–136 BPM range"));
        assert!(!free_prompt.contains("90–106"));
        assert!(free_prompt.contains("C major"));
    }

    pub(super) fn sample_take(session_id: &str) -> TakeRecord {
        let now = Utc::now().to_rfc3339();
        TakeRecord {
            id: "take_a_ref".to_string(),
            session_id: session_id.into(),
            parent_take_id: None,
            title_en: "A".to_string(),
            title_cs: "A".to_string(),
            prompt: "test".to_string(),
            lyrics: None,
            genre: "cinematic".to_string(),
            mood: "warm".to_string(),
            tags: vec![],
            bpm: 110,
            duration_sec: 15,
            requested_duration_sec: Some(15),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: false,
            seed: 1,
            provider_id: "prov_local_acestep".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "m1".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: None,
            audio_format: "wav".to_string(),
            file_bytes: 0,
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
            updated_at: now,
        }
    }

    #[test]
    fn resolve_reference_take_rejects_foreign_session() {
        let db_path = std::env::temp_dir().join(format!("ls_ref_iso_{}.sqlite", Uuid::new_v4()));
        let db = StudioDb::open(&db_path).expect("open db");
        let sess_a = db.create_session("Session A", "", None).expect("sess a");
        let sess_b = db.create_session("Session B", "", None).expect("sess b");
        let take_a = sample_take(&sess_a.id);
        db.insert_take(&take_a).expect("insert take a");

        let err = resolve_reference_take(
            &db,
            &sess_b.id,
            &ProviderKind::LocaliosoundCloud,
            None,
            None,
            Some(&take_a.id),
        )
        .expect_err("must reject foreign session reference");
        assert!(err.contains("REFERENCE_FOREIGN_SESSION"), "got: {err}");

        let ok = resolve_reference_take(
            &db,
            &sess_a.id,
            &ProviderKind::LocaliosoundCloud,
            None,
            None,
            Some(&take_a.id),
        )
        .expect("same session ok");
        assert!(ok.is_some());
        let _ = fs::remove_file(&db_path);
    }
}
