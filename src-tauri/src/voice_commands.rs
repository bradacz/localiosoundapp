use crate::audio::{analyze_wav_qa, compute_bytes_sha256, extract_wav_peaks_hex, DEFAULT_WAVEFORM_PEAK_BINS};
use crate::db::TakeRecord;
use crate::providers::types::ConnectionTestResult;
use crate::secrets::{
    delete_secret, get_secret, llm_secret_key, provider_secret_key, secret_status, set_secret,
    voice_engine_secret_key, SecretStatus,
};
use crate::voice::{
    build_voice_training_dataset, clone_voice_to_elevenlabs, compute_timing_fit_ratio, compute_wer,
    extract_speaker_sample_slice, llm_auto_cast_segments, llm_fit_dub_cue_isochrony,
    normalize_speech_text, parse_audiobook_file, parse_markdown_or_text_book,
    prepare_video_dub_stems, prepare_voice_sample_wav, render_audiobook_export,
    render_dub_preview_wav, render_dubbed_video_mp4, synthesize_voice_wav, test_voice_engine,
    transcribe_audio_stt, AudiobookExportResult, PreparedVoiceSample, SpeechTakeHistoryEntry,
    SynthesizeVoiceParams, VideoDubRenderResult, VideoDubStemsResult,
};
use crate::voice_db::{
    PronunciationRuleRecord, SpeechChapterRecord, SpeechProjectRecord, SpeechSegmentRecord,
    VoiceEngineRecord, VoiceProfileRecord, VoiceTrainingJobRecord,
};
use crate::AppState;
use base64::Engine as _;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct VoiceEngineView {
    #[serde(flatten)]
    pub engine: VoiceEngineRecord,
    pub secret_status: SecretStatus,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveVoiceEngineInput {
    pub id: Option<String>,
    pub kind: String,
    pub domain: String,
    pub name: String,
    pub base_url: Option<String>,
    pub model_id: Option<String>,
    pub is_default: Option<bool>,
    pub supported_languages: Option<Vec<String>>,
    pub supports_cloning: Option<bool>,
    pub config_json: Option<String>,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveVoiceProfileInput {
    pub id: Option<String>,
    pub name: String,
    pub language: Option<String>,
    pub kind: Option<String>,
    pub color: Option<String>,
    pub prepared_ref_wav_path: Option<String>,
    pub sample_duration_sec: Option<f64>,
    pub default_engine_id: Option<String>,
    pub remote_voice_id: Option<String>,
    pub consent_confirmed: bool,
    pub consent_note: Option<String>,
    pub qa_json: Option<String>,
    pub peaks_hex: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceSynthesizeClipResult {
    pub audio_path: String,
    pub duration_sec: f64,
    pub peaks_hex: String,
    pub normalized_text: String,
    pub engine_name: String,
    pub adapter_applied: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateSpeechSegmentInput {
    pub id: String,
    pub speaker_label: Option<String>,
    pub voice_profile_id: Option<String>,
    pub target_text: Option<String>,
    pub emotion_hint: Option<String>,
    pub speed_ratio: Option<f64>,
    pub pause_after_ms: Option<i32>,
    pub active_take_index: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeechProjectDetail {
    pub project: SpeechProjectRecord,
    pub chapters: Vec<SpeechChapterRecord>,
    pub segments: Vec<SpeechSegmentRecord>,
}

fn resolve_custom_ffmpeg(state: &AppState) -> Option<String> {
    state
        .db
        .lock()
        .ok()
        .and_then(|g| g.get_setting("ffmpeg_path").ok().flatten())
        .and_then(|raw| serde_json::from_str::<String>(&raw).ok())
}

fn resolve_voice_engine_secret(engine: &VoiceEngineRecord) -> Option<String> {
    if let Ok(Some(k)) = get_secret(&voice_engine_secret_key(&engine.id)) {
        return Some(k);
    }
    // Convenience: if ElevenLabs Voice has no dedicated key yet, reuse existing ElevenLabs Music key!
    if engine.kind == "elevenlabs_voice" {
        if let Ok(Some(k)) = get_secret(&provider_secret_key("prov_elevenlabs_music")) {
            return Some(k);
        }
    }
    None
}

// =============================================================================
// Voice Engines CRUD + Test
// =============================================================================

#[tauri::command(rename_all = "snake_case")]
pub fn list_voice_engines_cmd(state: State<'_, AppState>) -> Result<Vec<VoiceEngineView>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let engines = db.list_voice_engines()?;
    Ok(engines
        .into_iter()
        .map(|engine| {
            let mut st = secret_status(&voice_engine_secret_key(&engine.id));
            if !st.configured && engine.kind == "elevenlabs_voice" {
                st = secret_status(&provider_secret_key("prov_elevenlabs_music"));
            }
            VoiceEngineView { engine, secret_status: st }
        })
        .collect())
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_voice_engine_cmd(
    state: State<'_, AppState>,
    input: SaveVoiceEngineInput,
) -> Result<VoiceEngineView, String> {
    let now = Utc::now().to_rfc3339();
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("ve_{}", Uuid::new_v4().simple()));
    let host = input
        .base_url
        .as_deref()
        .and_then(|u| url::Url::parse(u).ok())
        .and_then(|u| u.host_str().map(str::to_string));

    let rec = VoiceEngineRecord {
        id: id.clone(),
        kind: input.kind,
        domain: input.domain,
        name: input.name.trim().to_string(),
        base_url: input.base_url,
        model_id: input.model_id,
        enabled: true,
        is_default: input.is_default.unwrap_or(false),
        allowed_host: host,
        config_json: input.config_json.unwrap_or_else(|| "{}".into()),
        supported_languages: input.supported_languages.unwrap_or_else(|| vec!["en".into()]),
        supports_cloning: input.supports_cloning.unwrap_or(false),
        created_at: now.clone(),
        updated_at: now,
    };

    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.upsert_voice_engine(&rec)?;
    }
    if let Some(key) = input.api_key.filter(|k| !k.trim().is_empty()) {
        set_secret(&voice_engine_secret_key(&id), &key)?;
    }
    let st = secret_status(&voice_engine_secret_key(&id));
    Ok(VoiceEngineView { engine: rec, secret_status: st })
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_voice_engine_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = delete_secret(&voice_engine_secret_key(&id));
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_voice_engine(&id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn test_voice_engine_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<ConnectionTestResult, String> {
    let engine = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_voice_engine(&id)?
            .ok_or_else(|| format!("Voice engine '{id}' not found."))?
    };
    let secret = resolve_voice_engine_secret(&engine);
    Ok(test_voice_engine(&state.http, &engine, secret.as_deref()).await)
}

// =============================================================================
// Voice Profiles + Sample Prep + Mic Recording Save + Quick Test Synthesis
// =============================================================================

#[tauri::command(rename_all = "snake_case")]
pub fn list_voice_profiles_cmd(state: State<'_, AppState>) -> Result<Vec<VoiceProfileRecord>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_voice_profiles()
}

#[tauri::command(rename_all = "snake_case")]
pub fn prepare_voice_sample_cmd(
    state: State<'_, AppState>,
    source_path: String,
) -> Result<PreparedVoiceSample, String> {
    let voices_dir = state.media_dir.join("voices");
    let temp_id = format!("vp_{}", Uuid::new_v4().simple());
    let ffmpeg = resolve_custom_ffmpeg(&state);
    prepare_voice_sample_wav(Path::new(&source_path), &voices_dir, &temp_id, ffmpeg.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_recorded_voice_sample_cmd(
    state: State<'_, AppState>,
    audio_base64: String,
    file_ext: Option<String>,
) -> Result<PreparedVoiceSample, String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(audio_base64.trim())
        .map_err(|e| format!("Invalid recorded audio base64: {e}"))?;
    if raw.len() < 1024 {
        return Err("Recorded audio sample is empty or too short.".to_string());
    }
    let voices_dir = state.media_dir.join("voices");
    fs::create_dir_all(&voices_dir).map_err(|e| e.to_string())?;
    let ext = file_ext
        .as_deref()
        .unwrap_or("webm")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>();
    let raw_id = format!("rec_{}", Uuid::new_v4().simple());
    let tmp_path = voices_dir.join(format!("{raw_id}.{}", if ext.is_empty() { "webm" } else { &ext }));
    fs::write(&tmp_path, &raw).map_err(|e| e.to_string())?;
    let ffmpeg = resolve_custom_ffmpeg(&state);
    let prepared = prepare_voice_sample_wav(&tmp_path, &voices_dir, &raw_id, ffmpeg.as_deref());
    let _ = fs::remove_file(&tmp_path);
    prepared
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_voice_profile_cmd(
    state: State<'_, AppState>,
    input: SaveVoiceProfileInput,
) -> Result<VoiceProfileRecord, String> {
    let kind = input.kind.unwrap_or_else(|| "zero_shot_clone".into());
    if kind != "preset" && !input.consent_confirmed {
        return Err("CONSENT_REQUIRED: You must confirm voice owner consent before saving a cloned voice.".to_string());
    }
    let now = Utc::now().to_rfc3339();
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("vp_{}", Uuid::new_v4().simple()));
    let sample_paths_json = input
        .prepared_ref_wav_path
        .as_ref()
        .map(|p| serde_json::to_string(&vec![p]).unwrap_or_else(|_| "[]".into()))
        .unwrap_or_else(|| "[]".into());

    let rec = VoiceProfileRecord {
        id,
        name: input.name.trim().to_string(),
        language: input.language.unwrap_or_else(|| "en".into()),
        kind,
        color: input.color.unwrap_or_else(|| "#14B8A6".into()),
        sample_paths_json,
        prepared_ref_wav_path: input.prepared_ref_wav_path,
        sample_duration_sec: input.sample_duration_sec.unwrap_or(0.0),
        default_engine_id: input.default_engine_id,
        remote_voice_id: input.remote_voice_id,
        checkpoint_path: None,
        consent_confirmed: input.consent_confirmed,
        consent_at: if input.consent_confirmed { Some(now.clone()) } else { None },
        consent_note: input.consent_note,
        qa_json: input.qa_json,
        peaks_hex: input.peaks_hex,
        notes: input.notes.unwrap_or_default(),
        created_at: now.clone(),
        updated_at: now,
        deleted_at: None,
    };

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.upsert_voice_profile(&rec)?;
    Ok(rec)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_voice_profile_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.soft_delete_voice_profile(&id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn synthesize_voice_clip_cmd(
    state: State<'_, AppState>,
    voice_profile_id: String,
    text: String,
    engine_id: Option<String>,
    language: Option<String>,
    speed: Option<f64>,
    expressiveness: Option<f64>,
    emotion_hint: Option<String>,
) -> Result<VoiceSynthesizeClipResult, String> {
    let (profile, engine, rules) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let profile = db
            .get_voice_profile(&voice_profile_id)?
            .ok_or_else(|| "Voice profile not found.".to_string())?;
        let chosen_engine_id = engine_id
            .or_else(|| profile.default_engine_id.clone())
            .unwrap_or_default();
        let engine = if !chosen_engine_id.is_empty() {
            db.get_voice_engine(&chosen_engine_id)?
        } else {
            None
        }
        .or(db.get_default_voice_engine("voice_tts")?)
        .ok_or_else(|| "No enabled Voice TTS engine configured.".to_string())?;
        let rules = db.list_pronunciation_rules(None)?;
        (profile, engine, rules)
    };

    let lang = language.unwrap_or_else(|| profile.language.clone());
    let normalized = normalize_speech_text(&text, &lang, &rules);
    let secret = resolve_voice_engine_secret(&engine);
    let job_id = format!("vc_{}", Uuid::new_v4().simple());
    let ffmpeg = resolve_custom_ffmpeg(&state);

    let (wav_bytes, adapter_applied) = crate::voice::synthesize_with_status(SynthesizeVoiceParams {
        engine: &engine,
        secret: secret.as_deref(),
        profile: &profile,
        text: &normalized,
        language: &lang,
        speed: speed.unwrap_or(1.0),
        expressiveness: expressiveness.unwrap_or(0.6),
        emotion_hint: emotion_hint.as_deref().unwrap_or("calm"),
        job_id: &job_id,
        custom_ffmpeg: ffmpeg.as_deref(),
    })
    .await?;

    let speech_dir = state.media_dir.join("speech").join("clips");
    fs::create_dir_all(&speech_dir).map_err(|e| e.to_string())?;
    let out_path = speech_dir.join(format!("{job_id}.wav"));
    fs::write(&out_path, &wav_bytes).map_err(|e| e.to_string())?;

    let qa = analyze_wav_qa(&wav_bytes, 10);
    let peaks_hex = extract_wav_peaks_hex(&wav_bytes, DEFAULT_WAVEFORM_PEAK_BINS);

    Ok(VoiceSynthesizeClipResult {
        adapter_applied,
        audio_path: out_path.to_string_lossy().to_string(),
        duration_sec: (qa.duration_sec * 10.0).round() / 10.0,
        peaks_hex,
        normalized_text: normalized,
        engine_name: engine.name,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn send_voice_clip_to_session_cmd(
    state: State<'_, AppState>,
    session_id: String,
    audio_path: String,
    title: String,
    prompt_text: String,
    language: Option<String>,
) -> Result<TakeRecord, String> {
    let bytes = fs::read(&audio_path).map_err(|e| format!("Cannot read voice clip: {e}"))?;
    let qa = analyze_wav_qa(&bytes, 15);
    let peaks = extract_wav_peaks_hex(&bytes, DEFAULT_WAVEFORM_PEAK_BINS);
    let sha = compute_bytes_sha256(&bytes);
    let now = Utc::now().to_rfc3339();
    let take_id = format!("tk_voice_{}", Uuid::new_v4().simple());
    let dest = state.media_dir.join(format!("{take_id}.wav"));
    fs::write(&dest, &bytes).map_err(|e| e.to_string())?;

    let take = TakeRecord {
        id: take_id,
        session_id,
        parent_take_id: None,
        title_en: title.clone(),
        title_cs: title,
        prompt: prompt_text,
        lyrics: None,
        genre: "voiceover".into(),
        mood: "calm".into(),
        tags: vec!["voice".into(), "private".into()],
        bpm: 100,
        duration_sec: qa.duration_sec.round().max(1.0) as i32,
        requested_duration_sec: None,
        duration_bucket: "full".into(),
        vocal_mode: "vocals".into(),
        vocal_language: language.unwrap_or_else(|| "en".into()),
        voiceover_safe: false,
        seed: 0,
        provider_id: "voice_studio".into(),
        provider_origin: "voice:local-speech".into(),
        model_revision: "voice-studio-v1".into(),
        status: "ready".into(),
        progress_pct: 100,
        phase: "ready".into(),
        error_message: None,
        external_job_id: None,
        file_path: Some(dest.to_string_lossy().to_string()),
        audio_format: "wav".into(),
        file_bytes: bytes.len() as i64,
        sha256: Some(sha),
        peaks_hex: Some(peaks),
        qa_json: serde_json::to_string(&qa).ok(),
        approved: false,
        published_track_id: None,
        review_status: None,
        published_visibility: Some("private".into()),
        review_note: None,
        reviewed_at: None,
        verified_at: None,
        verified_account_id: None,
        deleted_at: None,
        style_match_json: None,
        take_role: "voice".into(),
        branch_name: None,
        user_notes: Some("Generated in Voice Lab (private only)".into()),
        rating: None,
        color_label: Some("green".into()),
        revision_of_track_id: None,
        original_file_path: None,
        mix_sources: vec![],
        source_origin_kind: "voice_generated".into(),
        created_at: now.clone(),
        updated_at: now,
    };

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.insert_take(&take)?;
    Ok(take)
}

// =============================================================================
// Pronunciation Dictionary
// =============================================================================

#[tauri::command(rename_all = "snake_case")]
pub fn list_pronunciation_rules_cmd(
    state: State<'_, AppState>,
    project_id: Option<String>,
) -> Result<Vec<PronunciationRuleRecord>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_pronunciation_rules(project_id.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_pronunciation_rule_cmd(
    state: State<'_, AppState>,
    project_id: Option<String>,
    language: Option<String>,
    pattern: String,
    replacement: String,
) -> Result<PronunciationRuleRecord, String> {
    let rule = PronunciationRuleRecord {
        id: format!("pr_{}", Uuid::new_v4().simple()),
        project_id,
        language: language.unwrap_or_else(|| "en".into()),
        pattern: pattern.trim().to_string(),
        replacement: replacement.trim().to_string(),
        is_regex: false,
        enabled: true,
        created_at: Utc::now().to_rfc3339(),
    };
    if rule.pattern.is_empty() || rule.replacement.is_empty() {
        return Err("Pattern and replacement are both required.".to_string());
    }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.upsert_pronunciation_rule(&rule)?;
    Ok(rule)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_pronunciation_rule_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_pronunciation_rule(&id)
}

// =============================================================================
// Speech Projects (Audiobooks & Video Dubs)
// =============================================================================

#[tauri::command(rename_all = "snake_case")]
pub fn list_speech_projects_cmd(state: State<'_, AppState>) -> Result<Vec<SpeechProjectRecord>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_speech_projects()
}

#[tauri::command(rename_all = "snake_case")]
pub fn create_speech_project_cmd(
    state: State<'_, AppState>,
    kind: String,
    title: String,
    source_language: Option<String>,
    target_language: Option<String>,
    source_video_path: Option<String>,
    default_voice_profile_id: Option<String>,
) -> Result<SpeechProjectRecord, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.create_speech_project(
        &kind,
        title.trim(),
        source_language.as_deref().unwrap_or("en"),
        target_language.as_deref().unwrap_or("en"),
        source_video_path.as_deref(),
        default_voice_profile_id.as_deref(),
    )
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_speech_project_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_speech_project(&id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_speech_project_detail_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<SpeechProjectDetail, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let project = db
        .get_speech_project(&project_id)?
        .ok_or_else(|| "Speech project not found.".to_string())?;
    let chapters = db.list_speech_chapters(&project_id)?;
    let segments = db.list_speech_segments(&project_id)?;
    Ok(SpeechProjectDetail { project, chapters, segments })
}

#[tauri::command(rename_all = "snake_case")]
pub fn pick_audiobook_file_cmd() -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("osascript")
            .args([
                "-e",
                "POSIX path of (choose file of type {\"public.plain-text\", \"net.daringfireball.markdown\", \"org.idpf.epub-container\", \"txt\", \"md\", \"epub\"} with prompt \"Select Audiobook Text or EPUB\")",
            ])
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
        let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Select Audiobook (.txt, .md, .epub)'; $d.Filter = 'Books (*.txt;*.md;*.epub)|*.txt;*.md;*.epub|All files (*.*)|*.*'; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.FileName }";
        let out = Command::new("powershell")
            .creation_flags(0x0800_0000)
            .args(["-NoProfile", "-Command", script])
            .output()
            .map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Ok(if s.is_empty() { None } else { Some(s) });
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let out = Command::new("zenity")
            .args(["--file-selection", "--title=Select Audiobook (.txt, .md, .epub)", "--file-filter=*.txt *.md *.epub"])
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
pub fn import_audiobook_source_cmd(
    state: State<'_, AppState>,
    project_id: String,
    file_path: Option<String>,
    raw_text: Option<String>,
    replace_version: Option<String>,
) -> Result<SpeechProjectDetail, String> {
    let parsed = if let Some(path) = file_path.filter(|p| !p.trim().is_empty()) {
        parse_audiobook_file(Path::new(&path))?
    } else if let Some(txt) = raw_text.filter(|t| !t.trim().is_empty()) {
        parse_markdown_or_text_book(&txt, "Chapter 1")
    } else {
        return Err("Provide either a book file path or pasted text.".to_string());
    };

    if parsed.is_empty() {
        return Err("No readable chapters or sentences found.".to_string());
    }

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let project = db
        .get_speech_project(&project_id)?
        .ok_or_else(|| "Speech project not found.".to_string())?;
    let rules = db.list_pronunciation_rules(Some(&project_id))?;
    let mut chapters = Vec::new();
    let mut segments = Vec::new();

    let now = Utc::now().to_rfc3339();
    let mut global_order = 0i32;

    for (ch_idx, ch) in parsed.iter().enumerate() {
        let ch_id = format!("ch_{}", Uuid::new_v4().simple());
        chapters.push(SpeechChapterRecord {
            id: ch_id.clone(),
            project_id: project_id.clone(),
            order_index: ch_idx as i32,
            title: ch.title.clone(),
            pause_before_ms: 500,
            pause_after_ms: 1500,
            created_at: now.clone(),
        });
        for seg_text in &ch.segments {
            let norm = normalize_speech_text(seg_text, &project.target_language, &rules);
            segments.push(SpeechSegmentRecord {
                id: format!("seg_{}", Uuid::new_v4().simple()),
                project_id: project_id.clone(),
                chapter_id: Some(ch_id.clone()),
                order_index: global_order,
                speaker_label: "Narrator".into(),
                voice_profile_id: project.default_voice_profile_id.clone(),
                source_text: seg_text.clone(),
                target_text: seg_text.clone(),
                normalized_text: norm,
                emotion_hint: "calm".into(),
                speed_ratio: 1.0,
                pause_after_ms: 420,
                source_start_sec: None,
                source_end_sec: None,
                target_start_sec: None,
                target_end_sec: None,
                audio_path: None,
                audio_duration_sec: None,
                peaks_hex: None,
                take_count: 0,
                active_take_index: 0,
                take_history_json: "[]".into(),
                status: "draft".into(),
                qa_wer: None,
                qa_notes: None,
                spoken_transcript: None,
                created_at: now.clone(),
                updated_at: now.clone(),
            });
            global_order += 1;
        }
    }

    db.replace_speech_content(&project_id, replace_version.as_deref(), &chapters, &segments)?;
    let updated = db
        .get_speech_project(&project_id)?
        .ok_or_else(|| "Project missing after import".to_string())?;
    let chapters = db.list_speech_chapters(&project_id)?;
    let segments = db.list_speech_segments(&project_id)?;
    Ok(SpeechProjectDetail { project: updated, chapters, segments })
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_speech_segment_cmd(
    state: State<'_, AppState>,
    input: UpdateSpeechSegmentInput,
) -> Result<SpeechSegmentRecord, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut seg = db
        .get_speech_segment(&input.id)?
        .ok_or_else(|| "Speech segment not found.".to_string())?;
    let project = db.get_speech_project(&seg.project_id)?;
    let lang = project
        .as_ref()
        .map(|p| p.target_language.as_str())
        .unwrap_or("en");
    let rules = db.list_pronunciation_rules(Some(&seg.project_id))?;

    apply_segment_edit(&mut seg, input, lang, &rules)?;
    db.upsert_speech_segment(&seg)?;
    Ok(seg)
}

fn apply_segment_edit(
    seg: &mut SpeechSegmentRecord,
    input: UpdateSpeechSegmentInput,
    lang: &str,
    rules: &[PronunciationRuleRecord],
) -> Result<(), String> {
    let mut changed = false;
    if let Some(spk) = input.speaker_label {
        seg.speaker_label = spk;
    }
    if let Some(vp) = input.voice_profile_id {
        let voice_id = if vp.trim().is_empty() { None } else { Some(vp) };
        changed |= seg.voice_profile_id != voice_id;
        seg.voice_profile_id = voice_id;
    }
    if let Some(txt) = input.target_text {
        if txt.trim().is_empty() {
            return Err("Segment text cannot be empty.".into());
        }
        let normalized = normalize_speech_text(&txt, lang, rules);
        changed |= seg.target_text != txt || seg.normalized_text != normalized;
        seg.target_text = txt;
        seg.normalized_text = normalized;
    }
    if let Some(em) = input.emotion_hint {
        changed |= seg.emotion_hint != em;
        seg.emotion_hint = em;
    }
    if let Some(spd) = input.speed_ratio {
        let speed = spd.clamp(0.75, 1.35);
        changed |= seg.speed_ratio != speed;
        seg.speed_ratio = speed;
    }
    if let Some(pause) = input.pause_after_ms {
        seg.pause_after_ms = pause.clamp(0, 4000);
    }
    let selected_take = input.active_take_index.filter(|&index| seg.active_take_index != index);
    if changed || selected_take.is_some() {
        let mut history: Vec<SpeechTakeHistoryEntry> = serde_json::from_str(&seg.take_history_json)
            .map_err(|e| format!("Cannot read speech take history: {e}"))?;
        if changed {
            // Preserve even a legacy active recording with no history entry.
            if let Some(path) = seg.audio_path.take() {
                if !history.iter().any(|take| take.audio_path == path) {
                    let index = seg.active_take_index.max(1);
                    seg.take_count = seg.take_count.max(index);
                    history.push(SpeechTakeHistoryEntry {
                        stale: true, take_index: index, audio_path: path,
                        duration_sec: seg.audio_duration_sec.unwrap_or_default(),
                        peaks_hex: seg.peaks_hex.clone().unwrap_or_default(),
                        engine_name: "Previous take".into(), created_at: seg.updated_at.clone(),
                    });
                }
            }
            for take in &mut history {
                take.stale = true;
            }
            seg.take_history_json = serde_json::to_string(&history).map_err(|e| e.to_string())?;
            seg.active_take_index = 0;
            seg.audio_duration_sec = None;
            seg.peaks_hex = None;
            seg.status = "draft".into();
        } else if let Some(index) = selected_take {
            let found = history.iter().find(|h| h.take_index == index && !h.stale)
                .ok_or_else(|| "This take is missing or outdated. Generate a new take.".to_string())?;
            seg.active_take_index = found.take_index;
            seg.audio_path = Some(found.audio_path.clone());
            seg.audio_duration_sec = Some(found.duration_sec);
            seg.peaks_hex = Some(found.peaks_hex.clone());
            seg.status = "ready".into();
        }
        seg.qa_wer = None;
        seg.qa_notes = None;
        seg.spoken_transcript = None;
    } else if let Some(status) = input.status {
        if seg.audio_path.is_none() && matches!(status.as_str(), "ready" | "approved") {
            return Err("Generate a recording before marking this segment ready.".into());
        }
        seg.status = status;
    }
    seg.updated_at = Utc::now().to_rfc3339();
    Ok(())
}

// The DB mutex is released during external calls. Never reinstate a deleted or edited segment.
fn ensure_current_segment(db: &crate::db::StudioDb, seg: &SpeechSegmentRecord) -> Result<(), String> {
    if db.get_speech_segment(&seg.id)?.is_some_and(|s| s.updated_at == seg.updated_at) {
        Ok(())
    } else {
        Err("Segment changed during processing. Refresh and retry.".into())
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn generate_speech_segment_cmd(
    state: State<'_, AppState>,
    segment_id: String,
    engine_id: Option<String>,
) -> Result<SpeechSegmentRecord, String> {
    let (mut seg, project, profile, engine, rules) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let seg = db
            .get_speech_segment(&segment_id)?
            .ok_or_else(|| "Speech segment not found.".to_string())?;
        let project = db
            .get_speech_project(&seg.project_id)?
            .ok_or_else(|| "Speech project not found.".to_string())?;
        let vp_id = seg
            .voice_profile_id
            .clone()
            .or_else(|| project.default_voice_profile_id.clone())
            .or_else(|| db.list_voice_profiles().ok()?.into_iter().next().map(|v| v.id))
            .ok_or_else(|| "No voice profile available — create or select a voice first.".to_string())?;
        let profile = db
            .get_voice_profile(&vp_id)?
            .ok_or_else(|| "Assigned voice profile not found.".to_string())?;
        let eng_id = engine_id
            .or_else(|| profile.default_engine_id.clone())
            .unwrap_or_default();
        let engine = if !eng_id.is_empty() {
            db.get_voice_engine(&eng_id)?
        } else {
            None
        }
        .or(db.get_default_voice_engine("voice_tts")?)
        .ok_or_else(|| "No enabled Voice TTS engine configured.".to_string())?;
        let rules = db.list_pronunciation_rules(Some(&seg.project_id))?;
        (seg, project, profile, engine, rules)
    };

    let normalized = normalize_speech_text(&seg.target_text, &project.target_language, &rules);
    let secret = resolve_voice_engine_secret(&engine);
    let next_take_idx = seg.take_count + 1;
    let job_id = format!("{}_t{}", seg.id, next_take_idx);
    let ffmpeg = resolve_custom_ffmpeg(&state);

    let wav_bytes = synthesize_voice_wav(SynthesizeVoiceParams {
        engine: &engine,
        secret: secret.as_deref(),
        profile: &profile,
        text: &normalized,
        language: &project.target_language,
        speed: seg.speed_ratio,
        expressiveness: if seg.emotion_hint == "calm" { 0.45 } else { 0.72 },
        emotion_hint: &seg.emotion_hint,
        job_id: &job_id,
        custom_ffmpeg: ffmpeg.as_deref(),
    })
    .await?;

    let seg_dir = state.media_dir.join("speech").join(&project.id);
    fs::create_dir_all(&seg_dir).map_err(|e| e.to_string())?;
    let out_path = seg_dir.join(format!("{job_id}.wav"));

    let qa = analyze_wav_qa(&wav_bytes, 10);
    let peaks = extract_wav_peaks_hex(&wav_bytes, DEFAULT_WAVEFORM_PEAK_BINS);
    let now = Utc::now().to_rfc3339();

    let db = state.db.lock().map_err(|e| e.to_string())?;
    ensure_current_segment(&db, &seg)?;
    fs::write(&out_path, &wav_bytes).map_err(|e| e.to_string())?;
    seg.qa_wer = None;
    seg.spoken_transcript = None;
    let mut hist: Vec<SpeechTakeHistoryEntry> =
        serde_json::from_str(&seg.take_history_json).unwrap_or_default();
    hist.push(SpeechTakeHistoryEntry {
        stale: false,
        take_index: next_take_idx,
        audio_path: out_path.to_string_lossy().to_string(),
        duration_sec: (qa.duration_sec * 10.0).round() / 10.0,
        peaks_hex: peaks.clone(),
        engine_name: engine.name.clone(),
        created_at: now.clone(),
    });

    seg.normalized_text = normalized;
    seg.audio_path = Some(out_path.to_string_lossy().to_string());
    seg.audio_duration_sec = Some((qa.duration_sec * 10.0).round() / 10.0);
    seg.peaks_hex = Some(peaks);
    seg.take_count = next_take_idx;
    seg.active_take_index = next_take_idx;
    seg.take_history_json = serde_json::to_string(&hist).unwrap_or_else(|_| "[]".into());
    seg.updated_at = now;

    // Check DSP QA + Dubbing timing fit
    let mut warning: Option<String> = None;
    if qa.clipping_detected {
        warning = Some("Audio clipping detected in synthesized take.".into());
    } else if qa.total_silence_ratio > 0.55 {
        warning = Some("Unusually high silence detected in generated speech.".into());
    }
    if let (Some(s), Some(e)) = (seg.source_start_sec, seg.source_end_sec) {
        let (ratio, overflow) = compute_timing_fit_ratio(e - s, qa.duration_sec);
        if overflow {
            warning = Some(format!(
                "Timing overflow ({:.0}% of {:.1}s slot) — shorten text with AI.",
                ratio * 100.0,
                e - s
            ));
        }
    }

    if let Some(w) = warning {
        seg.status = "qa_warning".into();
        seg.qa_notes = Some(w);
    } else {
        seg.status = "ready".into();
        seg.qa_notes = Some(format!("DSP clean · {:.1} LUFS", qa.estimated_lufs));
    }

    db.upsert_speech_segment(&seg)?;
    Ok(seg)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn verify_speech_segment_qa_cmd(
    state: State<'_, AppState>,
    segment_id: String,
    stt_engine_id: Option<String>,
) -> Result<SpeechSegmentRecord, String> {
    let (mut seg, project, stt_engine) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let seg = db
            .get_speech_segment(&segment_id)?
            .ok_or_else(|| "Segment not found.".to_string())?;
        let project = db
            .get_speech_project(&seg.project_id)?
            .ok_or_else(|| "Project not found.".to_string())?;
        let stt = if let Some(id) = stt_engine_id.filter(|s| !s.trim().is_empty()) {
            db.get_voice_engine(&id)?
        } else {
            db.get_default_voice_engine("stt")?
        }
        .ok_or_else(|| "No enabled STT Whisper engine configured.".to_string())?;
        (seg, project, stt)
    };

    let audio_path = seg
        .audio_path
        .as_deref()
        .ok_or_else(|| "Generate audio for this segment before running Whisper QA.".to_string())?;
    let secret = resolve_voice_engine_secret(&stt_engine);
    let stt_res = transcribe_audio_stt(
        &state.http,
        &stt_engine,
        secret.as_deref(),
        Path::new(audio_path),
        &project.target_language,
        resolve_custom_ffmpeg(&state).as_deref(),
    )
    .await?;

    let ref_text = if seg.normalized_text.trim().is_empty() {
        &seg.target_text
    } else {
        &seg.normalized_text
    };
    let (wer, missing) = compute_wer(ref_text, &stt_res.text);
    seg.qa_wer = Some(wer);
    seg.spoken_transcript = Some(stt_res.text.clone());
    if wer > 0.12 {
        seg.status = "qa_warning".into();
        let miss_str = if missing.is_empty() {
            String::new()
        } else {
            format!(" · Missing: {}", missing.join(", "))
        };
        seg.qa_notes = Some(format!("Whisper QA mismatch ({:.0}% WER){miss_str}", wer * 100.0));
    } else {
        seg.status = "ready".into();
        seg.qa_notes = Some(format!("Whisper verified · {:.0}% match", (1.0 - wer).max(0.0) * 100.0));
    }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    ensure_current_segment(&db, &seg)?;
    seg.updated_at = Utc::now().to_rfc3339();
    db.upsert_speech_segment(&seg)?;
    Ok(seg)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn auto_cast_audiobook_llm_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<SpeechProjectDetail, String> {
    let (llm, segments, voices) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let llms = db.list_llms()?;
        let llm = llms
            .iter()
            .find(|l| l.is_default && l.enabled)
            .or_else(|| llms.iter().find(|l| l.enabled))
            .cloned()
            .ok_or_else(|| "Configure an LLM Co-pilot in AI Providers to use Auto-Cast.".to_string())?;
        let segments = db.list_speech_segments(&project_id)?;
        let voices = db.list_voice_profiles()?;
        (llm, segments, voices)
    };
    let secret = get_secret(&llm_secret_key(&llm.id)).ok().flatten();
    let pairs: Vec<(String, String)> = segments
        .iter()
        .take(40)
        .map(|s| (s.id.clone(), s.target_text.clone()))
        .collect();
    let suggestions = llm_auto_cast_segments(&state.http, &llm, secret.as_deref(), &pairs).await?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let tx = db.conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut speaker_map: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
    for sug in suggestions {
        if let Some(original) = segments.iter().take(40).find(|s| s.id == sug.segment_id) {
            ensure_current_segment(&db, original)?;
            let mut seg = original.clone();
            let assigned = speaker_map.entry(sug.speaker.clone()).or_insert_with(|| {
                let idx = speaker_map_idx(&voices, &sug.speaker);
                voices.get(idx).map(|v| v.id.clone())
            });
            apply_segment_edit(&mut seg, UpdateSpeechSegmentInput {
                speaker_label: Some(sug.speaker),
                emotion_hint: Some(sug.emotion),
                voice_profile_id: assigned.clone(),
                ..Default::default()
            }, "", &[])?;
            db.upsert_speech_segment(&seg)?;
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    let project = db
        .get_speech_project(&project_id)?
        .ok_or_else(|| "Project missing".to_string())?;
    let chapters = db.list_speech_chapters(&project_id)?;
    let segments = db.list_speech_segments(&project_id)?;
    Ok(SpeechProjectDetail { project, chapters, segments })
}

fn speaker_map_idx(voices: &[VoiceProfileRecord], speaker: &str) -> usize {
    if voices.is_empty() {
        return 0;
    }
    if speaker.eq_ignore_ascii_case("narrator") {
        return 0;
    }
    let hash: usize = speaker.bytes().fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    (hash % voices.len()).min(voices.len() - 1)
}

#[tauri::command(rename_all = "snake_case")]
pub fn export_audiobook_cmd(
    state: State<'_, AppState>,
    project_id: String,
    preset: String,
    author: Option<String>,
) -> Result<AudiobookExportResult, String> {
    let (project, chapters, segments) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let project = db
            .get_speech_project(&project_id)?
            .ok_or_else(|| "Project not found.".to_string())?;
        let chapters = db.list_speech_chapters(&project_id)?;
        let segments = db.list_speech_segments(&project_id)?;
        (project, chapters, segments)
    };

    let mut grouped: Vec<(String, Vec<&SpeechSegmentRecord>)> = Vec::new();
    if chapters.is_empty() {
        grouped.push((project.title.clone(), segments.iter().collect()));
    } else {
        for ch in &chapters {
            let ch_segs: Vec<&SpeechSegmentRecord> = segments
                .iter()
                .filter(|s| s.chapter_id.as_deref() == Some(ch.id.as_str()))
                .collect();
            grouped.push((ch.title.clone(), ch_segs));
        }
        if grouped.iter().map(|(_, segs)| segs.len()).sum::<usize>() != segments.len() {
            return Err("Some segments have no matching chapter. Correct their chapter assignment before export.".into());
        }
    }

    let out_dir = dirs::audio_dir()
        .or_else(dirs::download_dir)
        .unwrap_or_else(|| state.media_dir.clone())
        .join("LocalioSound Audiobooks");
    let ffmpeg = resolve_custom_ffmpeg(&state);
    render_audiobook_export(
        &project.title,
        author.as_deref().unwrap_or("LocalioSound Studio"),
        &grouped,
        &preset,
        &out_dir,
        ffmpeg.as_deref(),
    )
}

// =============================================================================
// Video Dubbing Pipeline Commands
// =============================================================================

#[tauri::command(rename_all = "snake_case")]
pub fn prepare_video_dub_cmd(
    state: State<'_, AppState>,
    project_id: String,
    video_path: String,
) -> Result<VideoDubStemsResult, String> {
    let out_dir = state.media_dir.join("speech").join(&project_id).join("stems");
    let ffmpeg = resolve_custom_ffmpeg(&state);
    let res = prepare_video_dub_stems(Path::new(&video_path), &out_dir, ffmpeg.as_deref())?;
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.update_speech_project_media(
        &project_id,
        Some(&video_path),
        Some(&res.vocals_path),
        Some(&res.me_background_path),
    )?;
    Ok(res)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn transcribe_video_dub_cmd(
    state: State<'_, AppState>,
    project_id: String,
    stt_engine_id: Option<String>,
    replace_version: Option<String>,
) -> Result<SpeechProjectDetail, String> {
    let (project, stt_engine, default_voice) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let project = db
            .get_speech_project(&project_id)?
            .ok_or_else(|| "Dubbing project not found.".to_string())?;
        let stt = if let Some(id) = stt_engine_id.filter(|s| !s.trim().is_empty()) {
            db.get_voice_engine(&id)?
        } else {
            db.get_default_voice_engine("stt")?
        }
        .ok_or_else(|| "No enabled Whisper STT engine configured.".to_string())?;
        let default_voice = project
            .default_voice_profile_id
            .clone()
            .or_else(|| db.list_voice_profiles().ok()?.into_iter().next().map(|v| v.id));
        (project, stt, default_voice)
    };

    let vocals_path = project
        .source_vocals_path
        .as_deref()
        .ok_or_else(|| "Run Step 1 (Prepare M&E) before transcribing.".to_string())?;
    let secret = resolve_voice_engine_secret(&stt_engine);
    let stt_res = transcribe_audio_stt(
        &state.http,
        &stt_engine,
        secret.as_deref(),
        Path::new(vocals_path),
        &project.source_language,
        resolve_custom_ffmpeg(&state).as_deref(),
    )
    .await?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let rules = db.list_pronunciation_rules(Some(&project_id))?;
    let mut segments = Vec::new();
    let now = Utc::now().to_rfc3339();

    for (idx, cue) in stt_res.cues.iter().enumerate() {
        let norm = normalize_speech_text(&cue.text, &project.target_language, &rules);
        segments.push(SpeechSegmentRecord {
            id: format!("cue_{}", Uuid::new_v4().simple()),
            project_id: project_id.clone(),
            chapter_id: None,
            order_index: idx as i32,
            speaker_label: cue.speaker.clone(),
            voice_profile_id: default_voice.clone(),
            source_text: cue.text.clone(),
            target_text: cue.text.clone(),
            normalized_text: norm,
            emotion_hint: "calm".into(),
            speed_ratio: 1.0,
            pause_after_ms: 0,
            source_start_sec: Some(cue.start_sec),
            source_end_sec: Some(cue.end_sec),
            target_start_sec: Some(cue.start_sec),
            target_end_sec: Some(cue.end_sec),
            audio_path: None,
            audio_duration_sec: None,
            peaks_hex: None,
            take_count: 0,
            active_take_index: 0,
            take_history_json: "[]".into(),
            status: "draft".into(),
            qa_wer: None,
            qa_notes: None,
            spoken_transcript: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        });
    }

    db.replace_speech_content(&project_id, replace_version.as_deref(), &[], &segments)?;
    let updated = db
        .get_speech_project(&project_id)?
        .ok_or_else(|| "Project missing".to_string())?;
    let chapters = db.list_speech_chapters(&project_id)?;
    let segments = db.list_speech_segments(&project_id)?;
    Ok(SpeechProjectDetail { project: updated, chapters, segments })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn fit_dub_cue_isochrony_llm_cmd(
    state: State<'_, AppState>,
    segment_id: String,
) -> Result<SpeechSegmentRecord, String> {
    let (mut seg, project, llm, rules) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let seg = db
            .get_speech_segment(&segment_id)?
            .ok_or_else(|| "Dub cue not found.".to_string())?;
        let project = db
            .get_speech_project(&seg.project_id)?
            .ok_or_else(|| "Project not found.".to_string())?;
        let llms = db.list_llms()?;
        let llm = llms
            .iter()
            .find(|l| l.is_default && l.enabled)
            .or_else(|| llms.iter().find(|l| l.enabled))
            .cloned()
            .ok_or_else(|| "Configure an LLM Co-pilot in AI Providers to shorten/translate cues.".to_string())?;
        let rules = db.list_pronunciation_rules(Some(&seg.project_id))?;
        (seg, project, llm, rules)
    };

    let slot = match (seg.source_start_sec, seg.source_end_sec) {
        (Some(s), Some(e)) if e > s => e - s,
        _ => 4.0,
    };
    let secret = get_secret(&llm_secret_key(&llm.id)).ok().flatten();
    let shortened = llm_fit_dub_cue_isochrony(
        &state.http,
        &llm,
        secret.as_deref(),
        &seg.source_text,
        &seg.target_text,
        &project.target_language,
        slot,
    )
    .await?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    ensure_current_segment(&db, &seg)?;
    apply_segment_edit(&mut seg, UpdateSpeechSegmentInput {
        target_text: Some(shortened),
        ..Default::default()
    }, &project.target_language, &rules)?;
    db.upsert_speech_segment(&seg)?;
    Ok(seg)
}

#[tauri::command(rename_all = "snake_case")]
pub fn extract_speaker_clone_from_dub_cmd(
    state: State<'_, AppState>,
    project_id: String,
    start_sec: f64,
    duration_sec: f64,
) -> Result<PreparedVoiceSample, String> {
    let vocals_path = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let proj = db
            .get_speech_project(&project_id)?
            .ok_or_else(|| "Project not found.".to_string())?;
        proj.source_vocals_path
            .ok_or_else(|| "Run Step 1 (Prepare M&E) first to separate vocals.".to_string())?
    };
    let voices_dir = state.media_dir.join("voices");
    fs::create_dir_all(&voices_dir).map_err(|e| e.to_string())?;
    let slice_id = format!("dubref_{}", Uuid::new_v4().simple());
    let raw_slice = voices_dir.join(format!("{slice_id}_raw.wav"));
    let ffmpeg = resolve_custom_ffmpeg(&state);
    extract_speaker_sample_slice(
        Path::new(&vocals_path),
        start_sec,
        duration_sec,
        &raw_slice,
        ffmpeg.as_deref(),
    )?;
    let prepared = prepare_voice_sample_wav(&raw_slice, &voices_dir, &slice_id, ffmpeg.as_deref());
    let _ = fs::remove_file(&raw_slice);
    prepared
}

#[tauri::command(rename_all = "snake_case")]
pub fn render_video_dub_mp4_cmd(
    state: State<'_, AppState>,
    project_id: String,
    dub_gain_db: Option<f64>,
    me_duck_db: Option<f64>,
) -> Result<VideoDubRenderResult, String> {
    let (project, cues) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let project = db
            .get_speech_project(&project_id)?
            .ok_or_else(|| "Dubbing project not found.".to_string())?;
        let cues = db.list_speech_segments(&project_id)?;
        (project, cues)
    };
    let video_path = project
        .source_video_path
        .as_deref()
        .ok_or_else(|| "No source video attached to this dubbing project.".to_string())?;
    let video_p = Path::new(video_path);
    let stem = video_p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dubbed_video");
    let out_dir = video_p
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| state.media_dir.clone());
    let out_path = out_dir.join(format!("{stem}_dub_{}.mp4", project.target_language));
    let me_path = project.source_me_path.as_deref().map(Path::new);
    let ffmpeg = resolve_custom_ffmpeg(&state);

    render_dubbed_video_mp4(
        video_p,
        me_path,
        &cues,
        dub_gain_db.unwrap_or(0.0),
        me_duck_db.unwrap_or(-6.0),
        &out_path,
        ffmpeg.as_deref(),
    )
}

#[tauri::command(rename_all = "snake_case")]
pub fn add_speech_segment_cmd(
    state: State<'_, AppState>,
    project_id: String,
    chapter_id: Option<String>,
    speaker_label: Option<String>,
    target_text: String,
) -> Result<SpeechSegmentRecord, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let project = db
        .get_speech_project(&project_id)?
        .ok_or_else(|| "Speech project not found.".to_string())?;
    let existing = db.list_speech_segments(&project_id)?;
    let next_order = existing.iter().map(|s| s.order_index).max().unwrap_or(-1) + 1;
    let rules = db.list_pronunciation_rules(Some(&project_id))?;
    let clean_text = target_text.trim().to_string();
    if clean_text.is_empty() {
        return Err("Segment text cannot be empty.".to_string());
    }
    let norm = normalize_speech_text(&clean_text, &project.target_language, &rules);
    let now = Utc::now().to_rfc3339();
    let seg = SpeechSegmentRecord {
        id: format!("seg_{}", Uuid::new_v4().simple()),
        project_id,
        chapter_id,
        order_index: next_order,
        speaker_label: speaker_label.unwrap_or_else(|| "Narrator".into()),
        voice_profile_id: project.default_voice_profile_id.clone(),
        source_text: clean_text.clone(),
        target_text: clean_text,
        normalized_text: norm,
        emotion_hint: "calm".into(),
        speed_ratio: 1.0,
        pause_after_ms: 420,
        source_start_sec: None,
        source_end_sec: None,
        target_start_sec: None,
        target_end_sec: None,
        audio_path: None,
        audio_duration_sec: None,
        peaks_hex: None,
        take_count: 0,
        active_take_index: 0,
        take_history_json: "[]".into(),
        status: "draft".into(),
        qa_wer: None,
        qa_notes: None,
        spoken_transcript: None,
        created_at: now.clone(),
        updated_at: now,
    };
    db.upsert_speech_segment(&seg)?;
    Ok(seg)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_speech_segment_cmd(state: State<'_, AppState>, segment_id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_speech_segment(&segment_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn render_dub_preview_audio_cmd(
    state: State<'_, AppState>,
    project_id: String,
    include_me: bool,
    dub_gain_db: Option<f64>,
    me_duck_db: Option<f64>,
) -> Result<String, String> {
    let (project, cues) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let project = db
            .get_speech_project(&project_id)?
            .ok_or_else(|| "Dubbing project not found.".to_string())?;
        let cues = db.list_speech_segments(&project_id)?;
        (project, cues)
    };
    let prev_dir = state.media_dir.join("speech").join(&project_id).join("preview");
    fs::create_dir_all(&prev_dir).map_err(|e| e.to_string())?;
    let suffix = if include_me { "mix" } else { "dub" };
    let out_wav = prev_dir.join(format!("preview_{suffix}_{}.wav", Uuid::new_v4().simple()));
    let me_path = project.source_me_path.as_deref().map(Path::new);
    let ffmpeg = resolve_custom_ffmpeg(&state);
    render_dub_preview_wav(
        me_path,
        &cues,
        include_me,
        dub_gain_db.unwrap_or(0.0),
        me_duck_db.unwrap_or(-6.0),
        &out_wav,
        ffmpeg.as_deref(),
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn clone_voice_to_elevenlabs_cmd(
    state: State<'_, AppState>,
    voice_profile_id: String,
) -> Result<VoiceProfileRecord, String> {
    let (mut profile, engine) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let profile = db
            .get_voice_profile(&voice_profile_id)?
            .ok_or_else(|| "Voice profile not found.".to_string())?;
        let engine = db
            .list_voice_engines()?
            .into_iter()
            .find(|e| e.kind == "elevenlabs_voice")
            .ok_or_else(|| "ElevenLabs Voice engine not found in AI Engine Hub.".to_string())?;
        (profile, engine)
    };
    let key = resolve_voice_engine_secret(&engine)
        .ok_or_else(|| "Add your ElevenLabs API key in AI Providers → Voice & STT first.".to_string())?;
    let remote_id = clone_voice_to_elevenlabs(&state.http, &profile, &key, engine.base_url.as_deref()).await?;
    profile.remote_voice_id = Some(remote_id);
    profile.default_engine_id = Some(engine.id);
    profile.updated_at = Utc::now().to_rfc3339();
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.upsert_voice_profile(&profile)?;
    Ok(profile)
}

#[tauri::command(rename_all = "snake_case")]
pub fn list_voice_training_jobs_cmd(
    state: State<'_, AppState>,
    voice_profile_id: Option<String>,
) -> Result<Vec<VoiceTrainingJobRecord>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_voice_training_jobs(voice_profile_id.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
pub fn build_voice_training_dataset_cmd(
    state: State<'_, AppState>,
    voice_profile_id: String,
    source_paths: Vec<String>,
) -> Result<VoiceTrainingJobRecord, String> {
    let profile = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.get_voice_profile(&voice_profile_id)?
            .ok_or_else(|| "Voice profile not found.".to_string())?
    };
    if !profile.consent_confirmed {
        return Err("CONSENT_REQUIRED: Confirm voice owner consent before preparing a fine-tuning dataset.".to_string());
    }
    let paths: Vec<PathBuf> = source_paths.into_iter().map(PathBuf::from).collect();
    let datasets_root = state.media_dir.join("voices").join("datasets");
    let ffmpeg = resolve_custom_ffmpeg(&state);
    let built = build_voice_training_dataset(
        &profile.id,
        &paths,
        &datasets_root,
        &profile.language,
        ffmpeg.as_deref(),
    )?;
    let now = Utc::now().to_rfc3339();
    let job = VoiceTrainingJobRecord {
        id: format!("vtj_{}", Uuid::new_v4().simple()),
        voice_profile_id: profile.id,
        dataset_dir: built.dataset_dir,
        clip_count: built.clip_count,
        total_audio_sec: built.total_audio_sec,
        status: "dataset_ready".into(),
        progress_pct: 100,
        steps_total: (((built.total_audio_sec / 60.0) * 120.0).round().clamp(200.0, 2000.0)) as i32,
        output_checkpoint_path: None,
        metrics_json: serde_json::json!({ "manifest_path": built.manifest_path }).to_string(),
        error_message: None,
        created_at: now.clone(),
        updated_at: now,
    };
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.upsert_voice_training_job(&job)?;
    Ok(job)
}

#[tauri::command(rename_all = "snake_case")]
pub fn preview_normalized_text_cmd(
    state: State<'_, AppState>,
    text: String,
    language: String,
    project_id: Option<String>,
) -> Result<String, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let rules = db.list_pronunciation_rules(project_id.as_deref())?;
    Ok(normalize_speech_text(&text, &language, &rules))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::StudioDb;

    fn recorded_segment() -> (StudioDb, SpeechProjectRecord, SpeechSegmentRecord) {
        let db = StudioDb::open_in_memory().unwrap();
        let project = db.create_speech_project("audiobook", "Kniha", "cs", "de", None, None).unwrap();
        db.conn.execute(
            "INSERT INTO speech_chapters (id, project_id, title, created_at) VALUES ('ch', ?1, 'Kapitola', '1')",
            [&project.id],
        ).unwrap();
        db.conn.execute(
            "INSERT INTO speech_segments (id, project_id, chapter_id, target_text, normalized_text,
                audio_path, audio_duration_sec, peaks_hex, take_count, active_take_index, status,
                qa_wer, qa_notes, spoken_transcript, created_at, updated_at)
             VALUES ('old', ?1, 'ch', 'Hallo', 'Hallo', 'old.wav', 2, 'ffaa', 1, 1, 'ready',
                0.1, 'checked', 'Hallo', '1', '1')",
            [&project.id],
        ).unwrap();
        let original = db.get_speech_segment("old").unwrap().unwrap();
        (db, project, original)
    }

    #[test]
    fn replacement_requires_confirmation_and_rolls_back_on_insert_error_or_no_cues() {
        let (db, project, mut next) = recorded_segment();
        let id = &project.id;
        let version = Some(project.updated_at.as_str());
        next.id = "new".into();
        next.chapter_id = None;
        next.updated_at = "2".into();
        let segments = [next];
        assert!(db.replace_speech_content(id, None, &[], &segments).is_err());
        assert!(db.replace_speech_content(id, Some("previous"), &[], &segments).is_err());
        assert!(db.replace_speech_content(id, version, &[], &[]).is_err());
        db.conn.execute_batch("CREATE TRIGGER stop_insert BEFORE INSERT ON speech_segments
            BEGIN SELECT RAISE(FAIL,'simulated write error'); END;").unwrap();
        let err = db.replace_speech_content(id, version, &[], &segments).unwrap_err();
        assert!(err.contains("simulated write error"));
        assert_eq!(db.list_speech_chapters(id).unwrap()[0].title, "Kapitola");
        assert_eq!(db.list_speech_segments(id).unwrap()[0].audio_path.as_deref(), Some("old.wav"));
        db.conn.execute_batch("DROP TRIGGER stop_insert").unwrap();
        db.replace_speech_content(id, version, &[], &segments).unwrap();
        assert!(db.list_speech_chapters(id).unwrap().is_empty());
        assert_eq!(db.list_speech_segments(id).unwrap()[0].id, "new");
        let project = db.get_speech_project(id).unwrap().unwrap();
        assert_eq!(project.source_language, "cs");
        assert_eq!(project.target_language, "de");
    }

    #[test]
    fn changed_delivery_invalidates_audio_history_and_qa_but_pause_does_not() {
        let (db, _, original) = recorded_segment();
        let mut seg = original.clone();
        let pause = UpdateSpeechSegmentInput { pause_after_ms: Some(50), ..Default::default() };
        apply_segment_edit(&mut seg, pause, "de", &[]).unwrap();
        assert_eq!(seg.qa_wer, Some(0.1));
        assert_eq!(seg.status, "ready");
        db.upsert_speech_segment(&seg).unwrap();
        assert!(ensure_current_segment(&db, &original).is_err());
        for change in [
            UpdateSpeechSegmentInput { target_text: Some("Grüße".into()), ..Default::default() },
            UpdateSpeechSegmentInput { voice_profile_id: Some("vp".into()), ..Default::default() },
            UpdateSpeechSegmentInput { emotion_hint: Some("happy".into()), ..Default::default() },
            UpdateSpeechSegmentInput { speed_ratio: Some(1.2), ..Default::default() },
        ] {
            let mut seg = original.clone();
            apply_segment_edit(&mut seg, change, "de", &[]).unwrap();
            assert_eq!(seg.status, "draft");
            assert!(seg.audio_path.is_none() && seg.audio_duration_sec.is_none() && seg.peaks_hex.is_none());
            assert!(seg.qa_wer.is_none() && seg.qa_notes.is_none() && seg.spoken_transcript.is_none());
            assert_eq!(seg.active_take_index, 0);
            let takes: Vec<SpeechTakeHistoryEntry> = serde_json::from_str(&seg.take_history_json).unwrap();
            assert!(takes[0].stale);
            assert_eq!(takes[0].audio_path, "old.wav");
            let pick = UpdateSpeechSegmentInput { active_take_index: Some(1), ..Default::default() };
            assert!(apply_segment_edit(&mut seg, pick, "de", &[]).is_err());
        }
    }
}
