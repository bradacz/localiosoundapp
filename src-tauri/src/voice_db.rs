use crate::db::StudioDb;
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceEngineRecord {
    pub id: String,
    pub kind: String,   // "local_voice_http" | "openai_compatible_tts" | "elevenlabs_voice" | "local_whisper" | "openai_whisper_api"
    pub domain: String, // "voice_tts" | "stt"
    pub name: String,
    pub base_url: Option<String>,
    pub model_id: Option<String>,
    pub enabled: bool,
    pub is_default: bool,
    pub allowed_host: Option<String>,
    pub config_json: String,
    pub supported_languages: Vec<String>,
    pub supports_cloning: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceProfileRecord {
    pub id: String,
    pub name: String,
    pub language: String,
    pub kind: String, // "preset" | "zero_shot_clone" | "finetuned_lora" | "cloud_cloned"
    pub color: String,
    pub sample_paths_json: String,
    pub prepared_ref_wav_path: Option<String>,
    pub sample_duration_sec: f64,
    pub default_engine_id: Option<String>,
    pub remote_voice_id: Option<String>,
    pub checkpoint_path: Option<String>,
    pub consent_confirmed: bool,
    pub consent_at: Option<String>,
    pub consent_note: Option<String>,
    pub qa_json: Option<String>,
    pub peaks_hex: Option<String>,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PronunciationRuleRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub language: String,
    pub pattern: String,
    pub replacement: String,
    pub is_regex: bool,
    pub enabled: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechProjectRecord {
    pub id: String,
    pub session_id: Option<String>,
    pub kind: String, // "voiceover" | "audiobook" | "video_dub"
    pub title: String,
    pub source_language: String,
    pub target_language: String,
    pub source_video_path: Option<String>,
    pub source_vocals_path: Option<String>,
    pub source_me_path: Option<String>,
    pub default_voice_profile_id: Option<String>,
    pub target_lufs: f64,
    pub mastering_preset: String, // "acx" | "podcast" | "wav" | "youtube"
    pub metadata_json: String,
    pub segment_count: i64,
    pub ready_count: i64,
    pub issue_count: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechChapterRecord {
    pub id: String,
    pub project_id: String,
    pub order_index: i32,
    pub title: String,
    pub pause_before_ms: i32,
    pub pause_after_ms: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechSegmentRecord {
    pub id: String,
    pub project_id: String,
    pub chapter_id: Option<String>,
    pub order_index: i32,
    pub speaker_label: String,
    pub voice_profile_id: Option<String>,
    pub source_text: String,
    pub target_text: String,
    pub normalized_text: String,
    pub emotion_hint: String,
    pub speed_ratio: f64,
    pub pause_after_ms: i32,
    pub source_start_sec: Option<f64>,
    pub source_end_sec: Option<f64>,
    pub target_start_sec: Option<f64>,
    pub target_end_sec: Option<f64>,
    pub audio_path: Option<String>,
    pub audio_duration_sec: Option<f64>,
    pub peaks_hex: Option<String>,
    pub take_count: i32,
    pub active_take_index: i32,
    pub take_history_json: String,
    pub status: String, // "draft" | "queued" | "ready" | "qa_warning" | "approved" | "failed"
    pub qa_wer: Option<f64>,
    pub qa_notes: Option<String>,
    pub spoken_transcript: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceTrainingJobRecord {
    pub id: String,
    pub voice_profile_id: String,
    pub dataset_dir: String,
    pub clip_count: i32,
    pub total_audio_sec: f64,
    pub status: String, // "dataset_ready" | "queued" | "running" | "completed" | "failed"
    pub progress_pct: i32,
    pub steps_total: i32,
    pub output_checkpoint_path: Option<String>,
    pub metrics_json: String,
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl StudioDb {
    pub fn init_voice_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS voice_engines (
                   id TEXT PRIMARY KEY,
                   kind TEXT NOT NULL,
                   domain TEXT NOT NULL,
                   name TEXT NOT NULL,
                   base_url TEXT,
                   model_id TEXT,
                   enabled INTEGER NOT NULL DEFAULT 1,
                   is_default INTEGER NOT NULL DEFAULT 0,
                   allowed_host TEXT,
                   config_json TEXT NOT NULL DEFAULT '{}',
                   supported_languages_json TEXT NOT NULL DEFAULT '[\"en\"]',
                   supports_cloning INTEGER NOT NULL DEFAULT 0,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS voice_profiles (
                   id TEXT PRIMARY KEY,
                   name TEXT NOT NULL,
                   language TEXT NOT NULL DEFAULT 'en',
                   kind TEXT NOT NULL DEFAULT 'zero_shot_clone',
                   color TEXT NOT NULL DEFAULT '#14B8A6',
                   sample_paths_json TEXT NOT NULL DEFAULT '[]',
                   prepared_ref_wav_path TEXT,
                   sample_duration_sec REAL NOT NULL DEFAULT 0.0,
                   default_engine_id TEXT,
                   remote_voice_id TEXT,
                   checkpoint_path TEXT,
                   consent_confirmed INTEGER NOT NULL DEFAULT 0,
                   consent_at TEXT,
                   consent_note TEXT,
                   qa_json TEXT,
                   peaks_hex TEXT,
                   notes TEXT NOT NULL DEFAULT '',
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL,
                   deleted_at TEXT
                 );

                 CREATE TABLE IF NOT EXISTS pronunciation_rules (
                   id TEXT PRIMARY KEY,
                   project_id TEXT,
                   language TEXT NOT NULL DEFAULT 'en',
                   pattern TEXT NOT NULL,
                   replacement TEXT NOT NULL,
                   is_regex INTEGER NOT NULL DEFAULT 0,
                   enabled INTEGER NOT NULL DEFAULT 1,
                   created_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS speech_projects (
                   id TEXT PRIMARY KEY,
                   session_id TEXT,
                   kind TEXT NOT NULL,
                   title TEXT NOT NULL,
                   source_language TEXT NOT NULL DEFAULT 'en',
                   target_language TEXT NOT NULL DEFAULT 'en',
                   source_video_path TEXT,
                   source_vocals_path TEXT,
                   source_me_path TEXT,
                   default_voice_profile_id TEXT,
                   target_lufs REAL NOT NULL DEFAULT -20.0,
                   mastering_preset TEXT NOT NULL DEFAULT 'acx',
                   metadata_json TEXT NOT NULL DEFAULT '{}',
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL,
                   deleted_at TEXT
                 );

                 CREATE TABLE IF NOT EXISTS speech_chapters (
                   id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   order_index INTEGER NOT NULL DEFAULT 0,
                   title TEXT NOT NULL,
                   pause_before_ms INTEGER NOT NULL DEFAULT 500,
                   pause_after_ms INTEGER NOT NULL DEFAULT 1500,
                   created_at TEXT NOT NULL,
                   FOREIGN KEY(project_id) REFERENCES speech_projects(id) ON DELETE CASCADE
                 );

                 CREATE TABLE IF NOT EXISTS speech_segments (
                   id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   chapter_id TEXT,
                   order_index INTEGER NOT NULL DEFAULT 0,
                   speaker_label TEXT NOT NULL DEFAULT 'Narrator',
                   voice_profile_id TEXT,
                   source_text TEXT NOT NULL DEFAULT '',
                   target_text TEXT NOT NULL DEFAULT '',
                   normalized_text TEXT NOT NULL DEFAULT '',
                   emotion_hint TEXT NOT NULL DEFAULT 'calm',
                   speed_ratio REAL NOT NULL DEFAULT 1.0,
                   pause_after_ms INTEGER NOT NULL DEFAULT 420,
                   source_start_sec REAL,
                   source_end_sec REAL,
                   target_start_sec REAL,
                   target_end_sec REAL,
                   audio_path TEXT,
                   audio_duration_sec REAL,
                   peaks_hex TEXT,
                   take_count INTEGER NOT NULL DEFAULT 0,
                   active_take_index INTEGER NOT NULL DEFAULT 0,
                   take_history_json TEXT NOT NULL DEFAULT '[]',
                   status TEXT NOT NULL DEFAULT 'draft',
                   qa_wer REAL,
                   qa_notes TEXT,
                   spoken_transcript TEXT,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL,
                   FOREIGN KEY(project_id) REFERENCES speech_projects(id) ON DELETE CASCADE
                 );

                 CREATE INDEX IF NOT EXISTS idx_speech_segments_project
                   ON speech_segments(project_id, chapter_id, order_index);
                 CREATE INDEX IF NOT EXISTS idx_speech_chapters_project
                   ON speech_chapters(project_id, order_index);

                 CREATE TABLE IF NOT EXISTS voice_training_jobs (
                   id TEXT PRIMARY KEY,
                   voice_profile_id TEXT NOT NULL,
                   dataset_dir TEXT NOT NULL,
                   clip_count INTEGER NOT NULL DEFAULT 0,
                   total_audio_sec REAL NOT NULL DEFAULT 0.0,
                   status TEXT NOT NULL DEFAULT 'dataset_ready',
                   progress_pct INTEGER NOT NULL DEFAULT 0,
                   steps_total INTEGER NOT NULL DEFAULT 500,
                   output_checkpoint_path TEXT,
                   metrics_json TEXT NOT NULL DEFAULT '{}',
                   error_message TEXT,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );",
            )
            .map_err(|e| format!("Failed to initialize voice SQLite schema: {e}"))?;
        Ok(())
    }

    pub fn seed_voice_defaults(&self) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let engine_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM voice_engines", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if engine_count == 0 {
            let defaults = [
                (
                    "ve_local_chatterbox",
                    "local_voice_http",
                    "voice_tts",
                    "Chatterbox Local (MLX / CUDA)",
                    "http://127.0.0.1:8880",
                    "chatterbox",
                    1i32,
                    "127.0.0.1",
                    r#"["en"]"#,
                    1i32,
                ),
                (
                    "ve_local_kokoro",
                    "openai_compatible_tts",
                    "voice_tts",
                    "Kokoro-82M Local (Fast EN)",
                    "http://127.0.0.1:8880",
                    "kokoro-82m",
                    0i32,
                    "127.0.0.1",
                    r#"["en"]"#,
                    0i32,
                ),
                (
                    "ve_elevenlabs_voice",
                    "elevenlabs_voice",
                    "voice_tts",
                    "ElevenLabs Voice & Clone (BYOK)",
                    "https://api.elevenlabs.io",
                    "eleven_multilingual_v2",
                    0i32,
                    "api.elevenlabs.io",
                    r#"["en","cs","de","es","fr","pl","sk"]"#,
                    1i32,
                ),
                (
                    "ve_local_whisper",
                    "local_whisper",
                    "stt",
                    "Local Whisper STT (mlx / faster-whisper)",
                    "http://127.0.0.1:8880",
                    "large-v3-turbo",
                    1i32,
                    "127.0.0.1",
                    r#"["en","cs","de","es","fr","auto"]"#,
                    0i32,
                ),
            ];
            for (id, kind, domain, name, base_url, model_id, is_def, host, langs, clones) in defaults {
                self.conn
                    .execute(
                        "INSERT OR IGNORE INTO voice_engines
                         (id, kind, domain, name, base_url, model_id, enabled, is_default, allowed_host, config_json, supported_languages_json, supports_cloning, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, '{}', ?9, ?10, ?11, ?11)",
                        params![id, kind, domain, name, base_url, model_id, is_def, host, langs, clones, now],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }

        let voice_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM voice_profiles", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if voice_count == 0 {
            let presets = [
                (
                    "vp_preset_elena",
                    "Elena (Warm EN Narrator)",
                    "en",
                    "preset",
                    "#14B8A6",
                    "ve_local_kokoro",
                    "af_bella",
                    "Built-in balanced English narration voice ideal for audiobooks and explainers.",
                ),
                (
                    "vp_preset_marcus",
                    "Marcus (Deep EN Host)",
                    "en",
                    "preset",
                    "#38BDF8",
                    "ve_local_kokoro",
                    "am_michael",
                    "Built-in resonant English voice for documentary narration, dialogue, and video dubs.",
                ),
            ];
            for (id, name, lang, kind, color, engine_id, remote_id, notes) in presets {
                self.conn
                    .execute(
                        "INSERT OR IGNORE INTO voice_profiles
                         (id, name, language, kind, color, sample_paths_json, prepared_ref_wav_path, sample_duration_sec, default_engine_id, remote_voice_id, checkpoint_path, consent_confirmed, consent_at, consent_note, qa_json, peaks_hex, notes, created_at, updated_at, deleted_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, '[]', NULL, 0.0, ?6, ?7, NULL, 1, ?8, 'Built-in open preset', NULL, NULL, ?9, ?8, ?8, NULL)",
                        params![id, name, lang, kind, color, engine_id, remote_id, now, notes],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    // ---- Voice Engines ----
    pub fn list_voice_engines(&self) -> Result<Vec<VoiceEngineRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, kind, domain, name, base_url, model_id, enabled, is_default, allowed_host, config_json, supported_languages_json, supports_cloning, created_at, updated_at
                 FROM voice_engines ORDER BY domain ASC, is_default DESC, name ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let langs_raw: String = r.get(10)?;
                let langs: Vec<String> = serde_json::from_str(&langs_raw).unwrap_or_else(|_| vec!["en".into()]);
                Ok(VoiceEngineRecord {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    domain: r.get(2)?,
                    name: r.get(3)?,
                    base_url: r.get(4)?,
                    model_id: r.get(5)?,
                    enabled: r.get::<_, i32>(6)? != 0,
                    is_default: r.get::<_, i32>(7)? != 0,
                    allowed_host: r.get(8)?,
                    config_json: r.get(9)?,
                    supported_languages: langs,
                    supports_cloning: r.get::<_, i32>(11)? != 0,
                    created_at: r.get(12)?,
                    updated_at: r.get(13)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_voice_engine(&self, id: &str) -> Result<Option<VoiceEngineRecord>, String> {
        let list = self.list_voice_engines()?;
        Ok(list.into_iter().find(|e| e.id == id))
    }

    pub fn get_default_voice_engine(&self, domain: &str) -> Result<Option<VoiceEngineRecord>, String> {
        let list = self.list_voice_engines()?;
        Ok(list
            .iter()
            .find(|e| e.domain == domain && e.enabled && e.is_default)
            .or_else(|| list.iter().find(|e| e.domain == domain && e.enabled))
            .cloned())
    }

    pub fn upsert_voice_engine(&self, rec: &VoiceEngineRecord) -> Result<(), String> {
        if rec.is_default {
            self.conn
                .execute("UPDATE voice_engines SET is_default = 0 WHERE domain = ?1", params![rec.domain])
                .map_err(|e| e.to_string())?;
        }
        let langs_json = serde_json::to_string(&rec.supported_languages).unwrap_or_else(|_| r#"["en"]"#.into());
        self.conn
            .execute(
                "INSERT INTO voice_engines
                 (id, kind, domain, name, base_url, model_id, enabled, is_default, allowed_host, config_json, supported_languages_json, supports_cloning, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET
                   kind = excluded.kind,
                   domain = excluded.domain,
                   name = excluded.name,
                   base_url = excluded.base_url,
                   model_id = excluded.model_id,
                   enabled = excluded.enabled,
                   is_default = excluded.is_default,
                   allowed_host = excluded.allowed_host,
                   config_json = excluded.config_json,
                   supported_languages_json = excluded.supported_languages_json,
                   supports_cloning = excluded.supports_cloning,
                   updated_at = excluded.updated_at",
                params![
                    rec.id,
                    rec.kind,
                    rec.domain,
                    rec.name,
                    rec.base_url,
                    rec.model_id,
                    if rec.enabled { 1 } else { 0 },
                    if rec.is_default { 1 } else { 0 },
                    rec.allowed_host,
                    rec.config_json,
                    langs_json,
                    if rec.supports_cloning { 1 } else { 0 },
                    rec.created_at,
                    rec.updated_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_voice_engine(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM voice_engines WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Voice Profiles ----
    pub fn list_voice_profiles(&self) -> Result<Vec<VoiceProfileRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, language, kind, color, sample_paths_json, prepared_ref_wav_path, sample_duration_sec,
                        default_engine_id, remote_voice_id, checkpoint_path, consent_confirmed, consent_at, consent_note,
                        qa_json, peaks_hex, notes, created_at, updated_at, deleted_at
                 FROM voice_profiles WHERE deleted_at IS NULL ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(VoiceProfileRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    language: r.get(2)?,
                    kind: r.get(3)?,
                    color: r.get(4)?,
                    sample_paths_json: r.get(5)?,
                    prepared_ref_wav_path: r.get(6)?,
                    sample_duration_sec: r.get(7)?,
                    default_engine_id: r.get(8)?,
                    remote_voice_id: r.get(9)?,
                    checkpoint_path: r.get(10)?,
                    consent_confirmed: r.get::<_, i32>(11)? != 0,
                    consent_at: r.get(12)?,
                    consent_note: r.get(13)?,
                    qa_json: r.get(14)?,
                    peaks_hex: r.get(15)?,
                    notes: r.get(16)?,
                    created_at: r.get(17)?,
                    updated_at: r.get(18)?,
                    deleted_at: r.get(19)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_voice_profile(&self, id: &str) -> Result<Option<VoiceProfileRecord>, String> {
        let list = self.list_voice_profiles()?;
        Ok(list.into_iter().find(|v| v.id == id))
    }

    pub fn upsert_voice_profile(&self, rec: &VoiceProfileRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO voice_profiles
                 (id, name, language, kind, color, sample_paths_json, prepared_ref_wav_path, sample_duration_sec,
                  default_engine_id, remote_voice_id, checkpoint_path, consent_confirmed, consent_at, consent_note,
                  qa_json, peaks_hex, notes, created_at, updated_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   language = excluded.language,
                   kind = excluded.kind,
                   color = excluded.color,
                   sample_paths_json = excluded.sample_paths_json,
                   prepared_ref_wav_path = excluded.prepared_ref_wav_path,
                   sample_duration_sec = excluded.sample_duration_sec,
                   default_engine_id = excluded.default_engine_id,
                   remote_voice_id = excluded.remote_voice_id,
                   checkpoint_path = excluded.checkpoint_path,
                   consent_confirmed = excluded.consent_confirmed,
                   consent_at = excluded.consent_at,
                   consent_note = excluded.consent_note,
                   qa_json = excluded.qa_json,
                   peaks_hex = excluded.peaks_hex,
                   notes = excluded.notes,
                   updated_at = excluded.updated_at,
                   deleted_at = excluded.deleted_at",
                params![
                    rec.id,
                    rec.name,
                    rec.language,
                    rec.kind,
                    rec.color,
                    rec.sample_paths_json,
                    rec.prepared_ref_wav_path,
                    rec.sample_duration_sec,
                    rec.default_engine_id,
                    rec.remote_voice_id,
                    rec.checkpoint_path,
                    if rec.consent_confirmed { 1 } else { 0 },
                    rec.consent_at,
                    rec.consent_note,
                    rec.qa_json,
                    rec.peaks_hex,
                    rec.notes,
                    rec.created_at,
                    rec.updated_at,
                    rec.deleted_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn soft_delete_voice_profile(&self, id: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute("UPDATE voice_profiles SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", params![now, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Pronunciation Rules ----
    pub fn list_pronunciation_rules(&self, project_id: Option<&str>) -> Result<Vec<PronunciationRuleRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, language, pattern, replacement, is_regex, enabled, created_at
                 FROM pronunciation_rules
                 WHERE project_id IS NULL OR project_id = ?1
                 ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let pid = project_id.unwrap_or("");
        let rows = stmt
            .query_map(params![pid], |r| {
                Ok(PronunciationRuleRecord {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    language: r.get(2)?,
                    pattern: r.get(3)?,
                    replacement: r.get(4)?,
                    is_regex: r.get::<_, i32>(5)? != 0,
                    enabled: r.get::<_, i32>(6)? != 0,
                    created_at: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn upsert_pronunciation_rule(&self, rule: &PronunciationRuleRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO pronunciation_rules (id, project_id, language, pattern, replacement, is_regex, enabled, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   pattern = excluded.pattern,
                   replacement = excluded.replacement,
                   is_regex = excluded.is_regex,
                   enabled = excluded.enabled,
                   language = excluded.language",
                params![
                    rule.id,
                    rule.project_id,
                    rule.language,
                    rule.pattern,
                    rule.replacement,
                    if rule.is_regex { 1 } else { 0 },
                    if rule.enabled { 1 } else { 0 },
                    rule.created_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_pronunciation_rule(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM pronunciation_rules WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Speech Projects (Audiobooks & Video Dubs) ----
    pub fn list_speech_projects(&self) -> Result<Vec<SpeechProjectRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.id, p.session_id, p.kind, p.title, p.source_language, p.target_language,
                        p.source_video_path, p.source_vocals_path, p.source_me_path, p.default_voice_profile_id,
                        p.target_lufs, p.mastering_preset, p.metadata_json,
                        (SELECT COUNT(*) FROM speech_segments s WHERE s.project_id = p.id) AS seg_count,
                        (SELECT COUNT(*) FROM speech_segments s WHERE s.project_id = p.id AND s.status IN ('ready','approved')) AS ready_count,
                        (SELECT COUNT(*) FROM speech_segments s WHERE s.project_id = p.id AND s.status IN ('qa_warning','failed')) AS issue_count,
                        p.created_at, p.updated_at, p.deleted_at
                 FROM speech_projects p
                 WHERE p.deleted_at IS NULL
                 ORDER BY p.updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(SpeechProjectRecord {
                    id: r.get(0)?,
                    session_id: r.get(1)?,
                    kind: r.get(2)?,
                    title: r.get(3)?,
                    source_language: r.get(4)?,
                    target_language: r.get(5)?,
                    source_video_path: r.get(6)?,
                    source_vocals_path: r.get(7)?,
                    source_me_path: r.get(8)?,
                    default_voice_profile_id: r.get(9)?,
                    target_lufs: r.get(10)?,
                    mastering_preset: r.get(11)?,
                    metadata_json: r.get(12)?,
                    segment_count: r.get(13)?,
                    ready_count: r.get(14)?,
                    issue_count: r.get(15)?,
                    created_at: r.get(16)?,
                    updated_at: r.get(17)?,
                    deleted_at: r.get(18)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_speech_project(&self, id: &str) -> Result<Option<SpeechProjectRecord>, String> {
        let list = self.list_speech_projects()?;
        Ok(list.into_iter().find(|p| p.id == id))
    }

    pub fn create_speech_project(
        &self,
        kind: &str,
        title: &str,
        source_language: &str,
        target_language: &str,
        source_video_path: Option<&str>,
        default_voice_profile_id: Option<&str>,
    ) -> Result<SpeechProjectRecord, String> {
        let now = Utc::now().to_rfc3339();
        let id = format!("sp_{}", Uuid::new_v4().simple());
        let lufs = if kind == "audiobook" { -20.0 } else { -16.0 };
        let preset = if kind == "audiobook" { "acx" } else { "youtube" };
        self.conn
            .execute(
                "INSERT INTO speech_projects
                 (id, session_id, kind, title, source_language, target_language, source_video_path, source_vocals_path, source_me_path, default_voice_profile_id, target_lufs, mastering_preset, metadata_json, created_at, updated_at, deleted_at)
                 VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, ?8, ?9, '{}', ?10, ?10, NULL)",
                params![id, kind, title, source_language, target_language, source_video_path, default_voice_profile_id, lufs, preset, now],
            )
            .map_err(|e| e.to_string())?;
        self.get_speech_project(&id)?
            .ok_or_else(|| "Failed to load created speech project".to_string())
    }

    pub fn update_speech_project_media(
        &self,
        project_id: &str,
        video_path: Option<&str>,
        vocals_path: Option<&str>,
        me_path: Option<&str>,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE speech_projects
                 SET source_video_path = COALESCE(?1, source_video_path),
                     source_vocals_path = COALESCE(?2, source_vocals_path),
                     source_me_path = COALESCE(?3, source_me_path),
                     updated_at = ?4
                 WHERE id = ?5",
                params![video_path, vocals_path, me_path, now, project_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_speech_project(&self, id: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute("UPDATE speech_projects SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", params![now, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Chapters ----
    pub fn list_speech_chapters(&self, project_id: &str) -> Result<Vec<SpeechChapterRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, order_index, title, pause_before_ms, pause_after_ms, created_at
                 FROM speech_chapters WHERE project_id = ?1 ORDER BY order_index ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id], |r| {
                Ok(SpeechChapterRecord {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    order_index: r.get(2)?,
                    title: r.get(3)?,
                    pause_before_ms: r.get(4)?,
                    pause_after_ms: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn insert_speech_chapter(&self, ch: &SpeechChapterRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO speech_chapters (id, project_id, order_index, title, pause_before_ms, pause_after_ms, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![ch.id, ch.project_id, ch.order_index, ch.title, ch.pause_before_ms, ch.pause_after_ms, ch.created_at],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Segments ----
    pub fn list_speech_segments(&self, project_id: &str) -> Result<Vec<SpeechSegmentRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, chapter_id, order_index, speaker_label, voice_profile_id,
                        source_text, target_text, normalized_text, emotion_hint, speed_ratio, pause_after_ms,
                        source_start_sec, source_end_sec, target_start_sec, target_end_sec,
                        audio_path, audio_duration_sec, peaks_hex, take_count, active_take_index, take_history_json,
                        status, qa_wer, qa_notes, spoken_transcript, created_at, updated_at
                 FROM speech_segments WHERE project_id = ?1 ORDER BY order_index ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id], |r| {
                Ok(SpeechSegmentRecord {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    chapter_id: r.get(2)?,
                    order_index: r.get(3)?,
                    speaker_label: r.get(4)?,
                    voice_profile_id: r.get(5)?,
                    source_text: r.get(6)?,
                    target_text: r.get(7)?,
                    normalized_text: r.get(8)?,
                    emotion_hint: r.get(9)?,
                    speed_ratio: r.get(10)?,
                    pause_after_ms: r.get(11)?,
                    source_start_sec: r.get(12)?,
                    source_end_sec: r.get(13)?,
                    target_start_sec: r.get(14)?,
                    target_end_sec: r.get(15)?,
                    audio_path: r.get(16)?,
                    audio_duration_sec: r.get(17)?,
                    peaks_hex: r.get(18)?,
                    take_count: r.get(19)?,
                    active_take_index: r.get(20)?,
                    take_history_json: r.get(21)?,
                    status: r.get(22)?,
                    qa_wer: r.get(23)?,
                    qa_notes: r.get(24)?,
                    spoken_transcript: r.get(25)?,
                    created_at: r.get(26)?,
                    updated_at: r.get(27)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_speech_segment(&self, id: &str) -> Result<Option<SpeechSegmentRecord>, String> {
        self.conn
            .query_row(
                "SELECT id, project_id, chapter_id, order_index, speaker_label, voice_profile_id,
                        source_text, target_text, normalized_text, emotion_hint, speed_ratio, pause_after_ms,
                        source_start_sec, source_end_sec, target_start_sec, target_end_sec,
                        audio_path, audio_duration_sec, peaks_hex, take_count, active_take_index, take_history_json,
                        status, qa_wer, qa_notes, spoken_transcript, created_at, updated_at
                 FROM speech_segments WHERE id = ?1",
                params![id],
                |r| {
                    Ok(SpeechSegmentRecord {
                        id: r.get(0)?,
                        project_id: r.get(1)?,
                        chapter_id: r.get(2)?,
                        order_index: r.get(3)?,
                        speaker_label: r.get(4)?,
                        voice_profile_id: r.get(5)?,
                        source_text: r.get(6)?,
                        target_text: r.get(7)?,
                        normalized_text: r.get(8)?,
                        emotion_hint: r.get(9)?,
                        speed_ratio: r.get(10)?,
                        pause_after_ms: r.get(11)?,
                        source_start_sec: r.get(12)?,
                        source_end_sec: r.get(13)?,
                        target_start_sec: r.get(14)?,
                        target_end_sec: r.get(15)?,
                        audio_path: r.get(16)?,
                        audio_duration_sec: r.get(17)?,
                        peaks_hex: r.get(18)?,
                        take_count: r.get(19)?,
                        active_take_index: r.get(20)?,
                        take_history_json: r.get(21)?,
                        status: r.get(22)?,
                        qa_wer: r.get(23)?,
                        qa_notes: r.get(24)?,
                        spoken_transcript: r.get(25)?,
                        created_at: r.get(26)?,
                        updated_at: r.get(27)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn upsert_speech_segment(&self, seg: &SpeechSegmentRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO speech_segments
                 (id, project_id, chapter_id, order_index, speaker_label, voice_profile_id,
                  source_text, target_text, normalized_text, emotion_hint, speed_ratio, pause_after_ms,
                  source_start_sec, source_end_sec, target_start_sec, target_end_sec,
                  audio_path, audio_duration_sec, peaks_hex, take_count, active_take_index, take_history_json,
                  status, qa_wer, qa_notes, spoken_transcript, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28)
                 ON CONFLICT(id) DO UPDATE SET
                   chapter_id = excluded.chapter_id,
                   order_index = excluded.order_index,
                   speaker_label = excluded.speaker_label,
                   voice_profile_id = excluded.voice_profile_id,
                   source_text = excluded.source_text,
                   target_text = excluded.target_text,
                   normalized_text = excluded.normalized_text,
                   emotion_hint = excluded.emotion_hint,
                   speed_ratio = excluded.speed_ratio,
                   pause_after_ms = excluded.pause_after_ms,
                   source_start_sec = excluded.source_start_sec,
                   source_end_sec = excluded.source_end_sec,
                   target_start_sec = excluded.target_start_sec,
                   target_end_sec = excluded.target_end_sec,
                   audio_path = excluded.audio_path,
                   audio_duration_sec = excluded.audio_duration_sec,
                   peaks_hex = excluded.peaks_hex,
                   take_count = excluded.take_count,
                   active_take_index = excluded.active_take_index,
                   take_history_json = excluded.take_history_json,
                   status = excluded.status,
                   qa_wer = excluded.qa_wer,
                   qa_notes = excluded.qa_notes,
                   spoken_transcript = excluded.spoken_transcript,
                   updated_at = excluded.updated_at",
                params![
                    seg.id,
                    seg.project_id,
                    seg.chapter_id,
                    seg.order_index,
                    seg.speaker_label,
                    seg.voice_profile_id,
                    seg.source_text,
                    seg.target_text,
                    seg.normalized_text,
                    seg.emotion_hint,
                    seg.speed_ratio,
                    seg.pause_after_ms,
                    seg.source_start_sec,
                    seg.source_end_sec,
                    seg.target_start_sec,
                    seg.target_end_sec,
                    seg.audio_path,
                    seg.audio_duration_sec,
                    seg.peaks_hex,
                    seg.take_count,
                    seg.active_take_index,
                    seg.take_history_json,
                    seg.status,
                    seg.qa_wer,
                    seg.qa_notes,
                    seg.spoken_transcript,
                    seg.created_at,
                    seg.updated_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        self.conn.execute(
            "UPDATE speech_projects SET updated_at = ?1 WHERE id = ?2",
            params![seg.updated_at, seg.project_id],
        ).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Only replace the exact version the user confirmed, including after a long STT request.
    pub fn replace_speech_content(
        &self,
        project_id: &str,
        replace_version: Option<&str>,
        chapters: &[SpeechChapterRecord],
        segments: &[SpeechSegmentRecord],
    ) -> Result<(), String> {
        if segments.is_empty() || segments.iter().any(|s| s.target_text.trim().is_empty()) {
            return Err("No usable speech segments. Original project kept.".into());
        }
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let project = self.get_speech_project(project_id)?
            .ok_or_else(|| "Speech project not found.".to_string())?;
        if (replace_version.is_some() || project.segment_count > 0 || !self.list_speech_chapters(project_id)?.is_empty())
            && replace_version != Some(project.updated_at.as_str())
        {
            return Err("Refresh the project and confirm replacement of its current contents.".into());
        }
        self.conn
            .execute("DELETE FROM speech_segments WHERE project_id = ?1", params![project_id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM speech_chapters WHERE project_id = ?1", params![project_id])
            .map_err(|e| e.to_string())?;
        for chapter in chapters {
            self.insert_speech_chapter(chapter)?;
        }
        for seg in segments {
            self.upsert_speech_segment(seg)?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn delete_speech_segment(&self, id: &str) -> Result<(), String> {
        self.conn.execute(
            "UPDATE speech_projects SET updated_at = ?1 WHERE id = (SELECT project_id FROM speech_segments WHERE id = ?2)",
            params![Utc::now().to_rfc3339(), id],
        ).map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM speech_segments WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Voice Fine-Tuning / LoRA Training Jobs ----
    pub fn list_voice_training_jobs(
        &self,
        voice_profile_id: Option<&str>,
    ) -> Result<Vec<VoiceTrainingJobRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, voice_profile_id, dataset_dir, clip_count, total_audio_sec, status, progress_pct,
                        steps_total, output_checkpoint_path, metrics_json, error_message, created_at, updated_at
                 FROM voice_training_jobs
                 WHERE (?1 IS NULL OR voice_profile_id = ?1)
                 ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![voice_profile_id], |r| {
                Ok(VoiceTrainingJobRecord {
                    id: r.get(0)?,
                    voice_profile_id: r.get(1)?,
                    dataset_dir: r.get(2)?,
                    clip_count: r.get(3)?,
                    total_audio_sec: r.get(4)?,
                    status: r.get(5)?,
                    progress_pct: r.get(6)?,
                    steps_total: r.get(7)?,
                    output_checkpoint_path: r.get(8)?,
                    metrics_json: r.get(9)?,
                    error_message: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn upsert_voice_training_job(&self, job: &VoiceTrainingJobRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO voice_training_jobs
                 (id, voice_profile_id, dataset_dir, clip_count, total_audio_sec, status, progress_pct,
                  steps_total, output_checkpoint_path, metrics_json, error_message, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(id) DO UPDATE SET
                   clip_count = excluded.clip_count,
                   total_audio_sec = excluded.total_audio_sec,
                   status = excluded.status,
                   progress_pct = excluded.progress_pct,
                   steps_total = excluded.steps_total,
                   output_checkpoint_path = excluded.output_checkpoint_path,
                   metrics_json = excluded.metrics_json,
                   error_message = excluded.error_message,
                   updated_at = excluded.updated_at",
                params![
                    job.id,
                    job.voice_profile_id,
                    job.dataset_dir,
                    job.clip_count,
                    job.total_audio_sec,
                    job.status,
                    job.progress_pct,
                    job.steps_total,
                    job.output_checkpoint_path,
                    job.metrics_json,
                    job.error_message,
                    job.created_at,
                    job.updated_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
