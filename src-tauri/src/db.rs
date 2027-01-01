use crate::providers::types::{
    default_capabilities, default_distribution_rights, effective_capabilities_for_provider,
    ProviderCapabilities, ProviderKind,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub title: String,
    pub description: String,
    pub active_provider_id: Option<String>,
    pub pinned_video_path: Option<String>,
    pub pinned_video_duration_sec: Option<f64>,
    pub style_dna_json: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub archived: bool,
    pub take_count: i64,
    pub approved_count: i64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixSource {
    pub take_id: Option<String>,
    pub provider_origin: String,
    pub sha256: String,
    pub public_eligible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TakeRecord {
    pub id: String,
    pub session_id: String,
    pub parent_take_id: Option<String>,
    pub title_en: String,
    pub title_cs: String,
    pub prompt: String,
    pub lyrics: Option<String>,
    pub genre: String,
    pub mood: String,
    pub tags: Vec<String>,
    pub bpm: i32,
    pub duration_sec: i32,
    pub requested_duration_sec: Option<i32>,
    pub duration_bucket: String,
    pub vocal_mode: String,
    pub vocal_language: String,
    pub voiceover_safe: bool,
    pub seed: i64,
    pub provider_id: String,
    pub provider_origin: String,
    pub model_revision: String,
    pub status: String,
    pub progress_pct: i32,
    pub phase: String,
    pub error_message: Option<String>,
    pub external_job_id: Option<String>,
    pub file_path: Option<String>,
    pub audio_format: String,
    pub file_bytes: i64,
    pub sha256: Option<String>,
    pub peaks_hex: Option<String>,
    pub qa_json: Option<String>,
    pub approved: bool,
    pub published_track_id: Option<String>,
    pub review_status: Option<String>,
    pub published_visibility: Option<String>,
    pub review_note: Option<String>,
    pub reviewed_at: Option<String>,
    pub verified_at: Option<String>,
    pub verified_account_id: Option<String>,
    pub deleted_at: Option<String>,
    pub style_match_json: Option<String>,
    pub take_role: String,
    #[serde(default)]
    pub branch_name: Option<String>,
    #[serde(default)]
    pub user_notes: Option<String>,
    #[serde(default)]
    pub rating: Option<i32>,
    #[serde(default)]
    pub color_label: Option<String>,
    #[serde(default)]
    pub revision_of_track_id: Option<String>,
    #[serde(default)]
    pub original_file_path: Option<String>,
    #[serde(default = "default_origin_generated")]
    pub source_origin_kind: String,
    #[serde(default)]
    pub mix_sources: Vec<MixSource>,
    pub created_at: String,
    pub updated_at: String,
}

fn default_origin_generated() -> String {
    "generated".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TakeCutRecord {
    pub id: String,
    pub parent_take_id: String,
    pub label: String,
    pub start_sec: f64,
    pub duration_sec: i32,
    pub duration_bucket: String,
    pub fade_in_sec: f64,
    pub fade_out_sec: f64,
    pub file_path: String,
    pub file_bytes: i64,
    pub sha256: String,
    pub peaks_hex: String,
    pub published_track_id: Option<String>,
    pub review_status: Option<String>,
    pub published_visibility: Option<String>,
    pub review_note: Option<String>,
    pub reviewed_at: Option<String>,
    pub verified_at: Option<String>,
    pub verified_account_id: Option<String>,
    pub deleted_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfigRecord {
    pub id: String,
    pub kind: ProviderKind,
    pub name: String,
    pub enabled: bool,
    pub is_default: bool,
    pub base_url: Option<String>,
    pub model_id: Option<String>,
    pub endpoint_id: Option<String>,
    pub distribution_rights: String,
    pub allowed_host: Option<String>,
    pub config_json: String,
    pub capabilities: ProviderCapabilities,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfigRecord {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub enabled: bool,
    pub is_default: bool,
    pub base_url: Option<String>,
    pub model_id: Option<String>,
    pub allowed_host: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadQueueRecord {
    pub id: String,
    pub account_id: Option<String>,
    pub take_id: String,
    pub cut_id: Option<String>,
    pub target_visibility: String,
    pub idempotency_key: String,
    pub status: String,
    pub error_message: Option<String>,
    pub upload_id: Option<String>,
    pub track_id: Option<String>,
    pub attempts: i32,
    pub attest_ai_generated: Option<bool>,
    pub attest_no_third_party_copyright: Option<bool>,
    pub attest_license_grant: Option<bool>,
    pub source_sha256: Option<String>,
    pub original_source_sha256: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub type CleanupResult = (usize, Vec<String>, Vec<(String, String)>);
pub type EmptyTrashResult = (usize, Vec<String>, Vec<String>, Vec<(String, String)>);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusChangeEvent {
    pub track_id: String,
    pub kind: String, // "take" | "cut"
    pub item_id: String,
    pub title: String,
    pub old_status: Option<String>,
    pub new_status: String,
    pub visibility: String,
    pub review_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashOverview {
    pub sessions: Vec<SessionRecord>,
    pub takes: Vec<TakeRecord>,
    pub cuts: Vec<TakeCutRecord>,
    pub total_items: usize,
    pub total_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteImpact {
    pub kind: String,
    pub id: String,
    pub take_count: usize,
    pub cut_count: usize,
    pub derived_take_count: usize,
    pub active_queue_count: usize,
    pub total_bytes: i64,
}

pub struct TakeMetadataUpdate<'a> {
    pub title_en: &'a str,
    pub title_cs: &'a str,
    pub genre: &'a str,
    pub mood: &'a str,
    pub tags: &'a [String],
    pub voiceover_safe: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStats {
    pub total_bytes: i64,
    pub take_count: i64,
    pub approved_count: i64,
    pub unapproved_bytes: i64,
    pub unapproved_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationJobRecord {
    pub id: String,
    pub batch_id: String,
    pub session_id: String,
    pub parent_take_id: Option<String>,
    pub revision_of_track_id: Option<String>,
    pub provider_id: String,
    pub provider_kind: String,
    pub billing_mode: String,
    pub model_revision: Option<String>,
    pub prompt: String,
    pub payload_json: String,
    pub seed: i64,
    pub variant_index: i32,
    pub variant_total: i32,
    pub idempotency_key: String,
    pub estimated_cost_amount: Option<f64>,
    pub estimated_cost_unit: String,
    pub estimated_cost_source: String,
    pub estimated_at: String,
    pub status: String,
    pub progress_pct: i32,
    pub error_message: Option<String>,
    pub external_job_id: Option<String>,
    pub result_take_id: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub duration_ms: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionRecord {
    pub id: String,
    pub name: String,
    pub color: String,
    pub take_ids: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedFilterRecord {
    pub id: String,
    pub name: String,
    pub filter_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptTemplateRecord {
    pub id: String,
    pub name: String,
    pub category: String,
    pub prompt: String,
    pub negative_prompt: Option<String>,
    pub genre: String,
    pub mood: String,
    pub bpm: i32,
    pub duration_sec: i32,
    pub sections_json: Option<String>,
    pub voice: String,
    pub vocal_language: String,
    pub voiceover_safe: bool,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroupRecord {
    pub sha256: String,
    pub take_ids: Vec<String>,
    pub total_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderAnalyticsItem {
    pub provider_id: String,
    pub provider_origin: String,
    pub takes_count: i64,
    pub completed_jobs: i64,
    pub failed_jobs: i64,
    pub total_audio_sec: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionAnalytics {
    pub period_days: Option<i64>,
    pub session_id: Option<String>,
    pub total_takes: i64,
    pub total_audio_sec: i64,
    pub kept_takes: i64,
    pub kept_ratio_pct: f64,
    pub rated_takes: i64,
    pub avg_rating: Option<f64>,
    pub median_generation_ms: Option<i64>,
    pub disk_usage_bytes: i64,
    pub curator_approved: i64,
    pub curator_pending: i64,
    pub curator_rejected: i64,
    pub curator_revoked: i64,
    pub by_provider: Vec<ProviderAnalyticsItem>,
    pub local_free_jobs: i64,
    pub localiosound_credit_jobs: i64,
    pub estimated_localiosound_credits: f64,
    pub external_unknown_jobs: i64,
}

pub struct StudioDb {
    pub(crate) conn: Connection,
    _queue_lease: Option<File>,
    pub(crate) recovered_queues: bool,
}

fn open_lock_file(path: &Path) -> Result<File, String> {
    OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .open(path).map_err(|e| format!("Cannot open Studio lock: {e}"))
}

impl StudioDb {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_database(path, true)
    }

    pub fn open_for_mcp(path: &Path) -> Result<Self, String> {
        Self::open_database(path, false)
    }

    fn open_database(path: &Path, runs_queues: bool) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create app data directory: {e}"))?;
        }
        // Serialize migration and the exclusive-to-shared lock transition.
        // Every GUI holds a shared lease until exit, including after the
        // first GUI closes. The OS releases a crashed process's lease.
        let startup = open_lock_file(&path.with_extension("startup.lock"))?;
        startup.lock().map_err(|e| e.to_string())?;
        let conn = Connection::open(path).map_err(|e| format!("Cannot open SQLite DB: {e}"))?;
        let mut db = Self { conn, _queue_lease: None, recovered_queues: false };
        db.init()?;
        db.init_voice_schema()?;
        db.seed_defaults()?;
        db.seed_voice_defaults()?;
        let _ = db.migrate_legacy_private_origins();
        if runs_queues {
            let lease = open_lock_file(&path.with_extension("queues.lock"))?;
            match lease.try_lock() {
                Ok(()) => {
                    db.recover_interrupted_uploads()?;
                    db.recover_interrupted_generation_jobs()?;
                    db.conn.execute_batch(
                        "DELETE FROM generation_queue WHERE session_id NOT IN (SELECT id FROM sessions);
                         UPDATE generation_queue SET status = 'cancelled'
                         WHERE status = 'queued' AND session_id IN (SELECT id FROM sessions WHERE deleted_at IS NOT NULL);"
                    ).map_err(|e| e.to_string())?;
                    db.recovered_queues = true;
                    lease.unlock().map_err(|e| e.to_string())?;
                }
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(e)) => return Err(e.to_string()),
            }
            lease.lock_shared().map_err(|e| e.to_string())?;
            db._queue_lease = Some(lease);
        }
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("Cannot open memory DB: {e}"))?;
        let db = Self { conn, _queue_lease: None, recovered_queues: false };
        db.init()?;
        db.init_voice_schema()?;
        db.seed_defaults()?;
        db.seed_voice_defaults()?;
        let _ = db.migrate_legacy_private_origins();
        let _ = db.recover_interrupted_uploads();
        let _ = db.recover_interrupted_generation_jobs();
        Ok(db)
    }

    fn init(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA foreign_keys = ON;

                 CREATE TABLE IF NOT EXISTS sessions (
                   id TEXT PRIMARY KEY,
                   title TEXT NOT NULL,
                   description TEXT NOT NULL DEFAULT '',
                   active_provider_id TEXT,
                   pinned_video_path TEXT,
                   pinned_video_duration_sec REAL,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL,
                   archived INTEGER NOT NULL DEFAULT 0
                 );

                 CREATE TABLE IF NOT EXISTS takes (
                   id TEXT PRIMARY KEY,
                   session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                   parent_take_id TEXT,
                   title_en TEXT NOT NULL,
                   title_cs TEXT NOT NULL,
                   prompt TEXT NOT NULL,
                   lyrics TEXT,
                   genre TEXT NOT NULL,
                   mood TEXT NOT NULL,
                   tags_json TEXT NOT NULL DEFAULT '[]',
                   bpm INTEGER NOT NULL,
                   duration_sec INTEGER NOT NULL,
                   duration_bucket TEXT NOT NULL,
                   vocal_mode TEXT NOT NULL,
                   vocal_language TEXT NOT NULL DEFAULT 'en',
                   voiceover_safe INTEGER NOT NULL DEFAULT 1,
                   seed INTEGER NOT NULL,
                   provider_id TEXT NOT NULL,
                   provider_origin TEXT NOT NULL,
                   model_revision TEXT NOT NULL,
                   status TEXT NOT NULL,
                   progress_pct INTEGER NOT NULL DEFAULT 0,
                   phase TEXT NOT NULL DEFAULT 'queued',
                   error_message TEXT,
                   external_job_id TEXT,
                   file_path TEXT,
                   audio_format TEXT NOT NULL DEFAULT 'wav',
                   file_bytes INTEGER NOT NULL DEFAULT 0,
                   sha256 TEXT,
                   peaks_hex TEXT,
                   qa_json TEXT,
                   approved INTEGER NOT NULL DEFAULT 0,
                   published_track_id TEXT,
                   review_status TEXT,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS take_cuts (
                   id TEXT PRIMARY KEY,
                   parent_take_id TEXT NOT NULL REFERENCES takes(id) ON DELETE CASCADE,
                   label TEXT NOT NULL,
                   start_sec REAL NOT NULL,
                   duration_sec INTEGER NOT NULL,
                   duration_bucket TEXT NOT NULL,
                   fade_in_sec REAL NOT NULL DEFAULT 0.25,
                   fade_out_sec REAL NOT NULL DEFAULT 1.2,
                   file_path TEXT NOT NULL,
                   file_bytes INTEGER NOT NULL,
                   sha256 TEXT NOT NULL,
                   peaks_hex TEXT NOT NULL,
                   published_track_id TEXT,
                   review_status TEXT,
                   created_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS provider_configs (
                   id TEXT PRIMARY KEY,
                   kind TEXT NOT NULL,
                   name TEXT NOT NULL,
                   enabled INTEGER NOT NULL DEFAULT 1,
                   is_default INTEGER NOT NULL DEFAULT 0,
                   base_url TEXT,
                   model_id TEXT,
                   endpoint_id TEXT,
                   distribution_rights TEXT NOT NULL,
                   allowed_host TEXT,
                   config_json TEXT NOT NULL DEFAULT '{}',
                   capabilities_json TEXT NOT NULL,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS llm_configs (
                   id TEXT PRIMARY KEY,
                   kind TEXT NOT NULL,
                   name TEXT NOT NULL,
                   enabled INTEGER NOT NULL DEFAULT 1,
                   is_default INTEGER NOT NULL DEFAULT 0,
                   base_url TEXT,
                   model_id TEXT,
                   allowed_host TEXT,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS upload_queue (
                   id TEXT PRIMARY KEY,
                   take_id TEXT NOT NULL,
                   cut_id TEXT,
                   target_visibility TEXT NOT NULL,
                   idempotency_key TEXT NOT NULL UNIQUE,
                   status TEXT NOT NULL,
                   error_message TEXT,
                   upload_id TEXT,
                   track_id TEXT,
                   attempts INTEGER NOT NULL DEFAULT 0,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS app_settings (
                   key TEXT PRIMARY KEY,
                   value_json TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS generation_queue (
                   id TEXT PRIMARY KEY,
                   batch_id TEXT NOT NULL,
                   session_id TEXT NOT NULL,
                   parent_take_id TEXT,
                   revision_of_track_id TEXT,
                   provider_id TEXT NOT NULL,
                   provider_kind TEXT NOT NULL,
                   billing_mode TEXT NOT NULL,
                   model_revision TEXT,
                   prompt TEXT NOT NULL,
                   payload_json TEXT NOT NULL,
                   seed INTEGER NOT NULL,
                   variant_index INTEGER NOT NULL,
                   variant_total INTEGER NOT NULL,
                   idempotency_key TEXT NOT NULL,
                   estimated_cost_amount REAL,
                   estimated_cost_unit TEXT NOT NULL,
                   estimated_cost_source TEXT NOT NULL,
                   estimated_at TEXT NOT NULL,
                   status TEXT NOT NULL,
                   progress_pct INTEGER NOT NULL DEFAULT 0,
                   error_message TEXT,
                   external_job_id TEXT,
                   result_take_id TEXT,
                   started_at TEXT,
                   finished_at TEXT,
                   duration_ms INTEGER,
                   created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS idx_generation_queue_status_created
                   ON generation_queue(status, created_at);

                 CREATE TABLE IF NOT EXISTS collections (
                   id TEXT PRIMARY KEY,
                   name TEXT NOT NULL,
                   color TEXT NOT NULL DEFAULT '#FF5A36',
                   created_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS collection_items (
                   collection_id TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
                   take_id TEXT NOT NULL REFERENCES takes(id) ON DELETE CASCADE,
                   added_at TEXT NOT NULL,
                   PRIMARY KEY (collection_id, take_id)
                 );

                 CREATE TABLE IF NOT EXISTS saved_filters (
                   id TEXT PRIMARY KEY,
                   name TEXT NOT NULL,
                   filter_json TEXT NOT NULL,
                   created_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS take_edit_states (
                   take_id TEXT PRIMARY KEY,
                   state_json TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS mixer_states (
                   id TEXT PRIMARY KEY,
                   session_id TEXT NOT NULL,
                   take_id TEXT,
                   state_json TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS take_analyses (
                   take_id TEXT PRIMARY KEY,
                   analysis_json TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS prompt_templates (
                   id TEXT PRIMARY KEY,
                   name TEXT NOT NULL,
                   category TEXT NOT NULL DEFAULT 'general',
                   prompt TEXT NOT NULL,
                   negative_prompt TEXT,
                   genre TEXT NOT NULL,
                   mood TEXT NOT NULL,
                   bpm INTEGER NOT NULL,
                   duration_sec INTEGER NOT NULL,
                   sections_json TEXT,
                   voice TEXT NOT NULL,
                   vocal_language TEXT NOT NULL DEFAULT 'en',
                   voiceover_safe INTEGER NOT NULL DEFAULT 1,
                   notes TEXT,
                   created_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS video_timelines (
                   session_id TEXT PRIMARY KEY,
                   state_json TEXT NOT NULL,
                   updated_at TEXT NOT NULL
                 );",
            )
            .map_err(|e| format!("Failed to initialize SQLite schema: {e}"))?;
        self.ensure_column("sessions", "style_dna_json", "TEXT")?;
        self.ensure_column("takes", "style_match_json", "TEXT")?;
        self.ensure_column("takes", "take_role", "TEXT NOT NULL DEFAULT 'main'")?;
        self.ensure_column("takes", "requested_duration_sec", "INTEGER")?;
        self.ensure_column("takes", "published_visibility", "TEXT")?;
        self.ensure_column("take_cuts", "published_visibility", "TEXT")?;
        self.ensure_column("takes", "review_note", "TEXT")?;
        self.ensure_column("takes", "reviewed_at", "TEXT")?;
        self.ensure_column("takes", "verified_at", "TEXT")?;
        self.ensure_column("takes", "verified_account_id", "TEXT")?;
        self.ensure_column("takes", "deleted_at", "TEXT")?;
        self.ensure_column("takes", "branch_name", "TEXT")?;
        self.ensure_column("takes", "user_notes", "TEXT")?;
        self.ensure_column("takes", "rating", "INTEGER")?;
        self.ensure_column("takes", "color_label", "TEXT")?;
        self.ensure_column("takes", "revision_of_track_id", "TEXT")?;
        self.ensure_column("takes", "mix_sources_json", "TEXT NOT NULL DEFAULT '[]'")?;
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS stem_hashes (
                take_id TEXT NOT NULL REFERENCES takes(id) ON DELETE CASCADE,
                sha256 TEXT NOT NULL,
                PRIMARY KEY (take_id, sha256)
            );"
        ).map_err(|e| e.to_string())?;
        self.ensure_column("takes", "original_file_path", "TEXT")?;
        self.ensure_column("takes", "source_origin_kind", "TEXT NOT NULL DEFAULT 'generated'")?;
        self.ensure_column("take_cuts", "review_note", "TEXT")?;
        self.ensure_column("take_cuts", "reviewed_at", "TEXT")?;
        self.ensure_column("take_cuts", "verified_at", "TEXT")?;
        self.ensure_column("take_cuts", "verified_account_id", "TEXT")?;
        self.ensure_column("take_cuts", "deleted_at", "TEXT")?;
        self.ensure_column("sessions", "deleted_at", "TEXT")?;
        // Apply the same constraints to old databases without rebuilding their queue.
        self.conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_generation_queue_session ON generation_queue(session_id, status);
             CREATE TRIGGER IF NOT EXISTS generation_require_session
             BEFORE INSERT ON generation_queue
             WHEN NOT EXISTS (SELECT 1 FROM sessions WHERE id = NEW.session_id AND deleted_at IS NULL)
             BEGIN SELECT RAISE(ABORT, 'Generation requires an active project.'); END;
             CREATE TRIGGER IF NOT EXISTS generation_delete_session
             AFTER DELETE ON sessions
             BEGIN DELETE FROM generation_queue WHERE session_id = OLD.id; END;"
        ).map_err(|e| e.to_string())?;
        self.ensure_column("upload_queue", "account_id", "TEXT")?;
        self.ensure_column("upload_queue", "attest_ai_generated", "INTEGER")?;
        self.ensure_column("upload_queue", "attest_no_third_party_copyright", "INTEGER")?;
        self.ensure_column("upload_queue", "attest_license_grant", "INTEGER")?;
        self.ensure_column("upload_queue", "source_sha256", "TEXT")?;
        self.ensure_column("upload_queue", "original_source_sha256", "TEXT")?;
        Ok(())
    }

    fn ensure_column(&self, table: &str, col: &str, def: &str) -> Result<(), String> {
        let mut stmt = self
            .conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(|e| e.to_string())?;
        let exists = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .any(|name| name.map(|n| n == col).unwrap_or(false));
        drop(stmt);
        if !exists {
            self.conn
                .execute(&format!("ALTER TABLE {table} ADD COLUMN {col} {def}"), [])
                .map_err(|e| format!("Failed migrating {table}.{col}: {e}"))?;
        }
        Ok(())
    }

    fn seed_defaults(&self) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let prov_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM provider_configs", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;

        if prov_count == 0 {
            let cloud_caps = serde_json::to_string(&default_capabilities(&ProviderKind::LocaliosoundCloud))
                .map_err(|e| e.to_string())?;
            let local_caps = serde_json::to_string(&default_capabilities(&ProviderKind::LocalAcestep))
                .map_err(|e| e.to_string())?;

            self.conn
                .execute(
                    "INSERT INTO provider_configs
                     (id, kind, name, enabled, is_default, base_url, model_id, endpoint_id, distribution_rights, allowed_host, config_json, capabilities_json, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 1, 1, ?4, ?5, NULL, ?6, ?7, '{}', ?8, ?9, ?9)",
                    params![
                        "prov_localiosound_cloud",
                        "localiosound_cloud",
                        "LocalioSound Cloud",
                        "https://localiosound.com",
                        "ace-step-1.5-xl-turbo",
                        default_distribution_rights(&ProviderKind::LocaliosoundCloud),
                        "localiosound.com",
                        cloud_caps,
                        now
                    ],
                )
                .map_err(|e| e.to_string())?;

            self.conn
                .execute(
                    "INSERT INTO provider_configs
                     (id, kind, name, enabled, is_default, base_url, model_id, endpoint_id, distribution_rights, allowed_host, config_json, capabilities_json, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 1, 0, ?4, ?5, NULL, ?6, ?7, '{}', ?8, ?9, ?9)",
                    params![
                        "prov_local_acestep",
                        "local_acestep",
                        "Lokální ACE-Step (Mac MPS/MLX)",
                        "http://127.0.0.1:8000",
                        "ace-step-1.5-xl-turbo",
                        default_distribution_rights(&ProviderKind::LocalAcestep),
                        "127.0.0.1",
                        local_caps,
                        now
                    ],
                )
                .map_err(|e| e.to_string())?;
        }

        let llm_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM llm_configs", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if llm_count == 0 {
            self.conn
                .execute(
                    "INSERT INTO llm_configs
                     (id, kind, name, enabled, is_default, base_url, model_id, allowed_host, created_at, updated_at)
                     VALUES (?1, 'ollama', 'Ollama (Lokální)', 1, 1, 'http://127.0.0.1:11434', 'qwen2.5:7b', '127.0.0.1', ?2, ?2)",
                    params!["llm_ollama_local", now],
                )
                .map_err(|e| e.to_string())?;
        }

        let sess_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if sess_count == 0 {
            self.conn
                .execute(
                    "INSERT INTO sessions (id, title, description, active_provider_id, created_at, updated_at, archived)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?5, 0)",
                    params![
                        "sess_welcome",
                        "Lost Age • kolekce 1925",
                        "Ukázková session — vyzkoušejte prompt, A/B porovnání nebo připojte vlastní AI.",
                        "prov_local_acestep",
                        now
                    ],
                )
                .map_err(|e| e.to_string())?;
        }

        Ok(())
    }

    // ---------- Sessions ----------

    pub fn list_sessions(&self) -> Result<Vec<SessionRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.title, s.description, s.active_provider_id, s.pinned_video_path,
                        s.pinned_video_duration_sec, s.style_dna_json, s.created_at, s.updated_at, s.archived,
                        COUNT(t.id) AS take_count,
                        COALESCE(SUM(CASE WHEN t.approved = 1 THEN 1 ELSE 0 END), 0) AS approved_count,
                        s.deleted_at
                 FROM sessions s
                 LEFT JOIN takes t ON t.session_id = s.id AND t.deleted_at IS NULL
                 WHERE s.archived = 0 AND s.deleted_at IS NULL
                 GROUP BY s.id
                 ORDER BY s.updated_at DESC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |r| {
                Ok(SessionRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    active_provider_id: r.get(3)?,
                    pinned_video_path: r.get(4)?,
                    pinned_video_duration_sec: r.get(5)?,
                    style_dna_json: r.get(6)?,
                    created_at: r.get(7)?,
                    updated_at: r.get(8)?,
                    archived: r.get::<_, i64>(9)? != 0,
                    take_count: r.get(10)?,
                    approved_count: r.get(11)?,
                    deleted_at: r.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?;

        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_session(&self, id: &str) -> Result<Option<SessionRecord>, String> {
        self.conn
            .query_row(
                "SELECT s.id, s.title, s.description, s.active_provider_id, s.pinned_video_path,
                        s.pinned_video_duration_sec, s.style_dna_json, s.created_at, s.updated_at, s.archived,
                        (SELECT COUNT(*) FROM takes t WHERE t.session_id = s.id AND t.deleted_at IS NULL) AS take_count,
                        (SELECT COUNT(*) FROM takes t WHERE t.session_id = s.id AND t.approved = 1 AND t.deleted_at IS NULL) AS approved_count,
                        s.deleted_at
                 FROM sessions s WHERE s.id = ?1",
                params![id],
                |r| {
                    Ok(SessionRecord {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        description: r.get(2)?,
                        active_provider_id: r.get(3)?,
                        pinned_video_path: r.get(4)?,
                        pinned_video_duration_sec: r.get(5)?,
                        style_dna_json: r.get(6)?,
                        created_at: r.get(7)?,
                        updated_at: r.get(8)?,
                        archived: r.get::<_, i64>(9)? != 0,
                        take_count: r.get(10)?,
                        approved_count: r.get(11)?,
                        deleted_at: r.get(12)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn get_session_style_dna(&self, session_id: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row("SELECT style_dna_json FROM sessions WHERE id = ?1", params![session_id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())
            .map(|o| o.flatten())
    }

    pub fn save_session_style_dna(&self, session_id: &str, style_dna_json: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE sessions SET style_dna_json = ?2, updated_at = ?3 WHERE id = ?1",
                params![session_id, style_dna_json, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn create_session(&self, title: &str, description: &str, provider_id: Option<&str>) -> Result<SessionRecord, String> {
        let id = format!("sess_{}", Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO sessions (id, title, description, active_provider_id, created_at, updated_at, archived)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5, 0)",
                params![id, title.trim(), description.trim(), provider_id, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(SessionRecord {
            id,
            title: title.trim().to_string(),
            description: description.trim().to_string(),
            active_provider_id: provider_id.map(|s| s.to_string()),
            pinned_video_path: None,
            pinned_video_duration_sec: None,
            style_dna_json: None,
            created_at: now.clone(),
            updated_at: now,
            archived: false,
            take_count: 0,
            approved_count: 0,
            deleted_at: None,
        })
    }

    pub fn update_session(
        &self,
        id: &str,
        title: Option<&str>,
        description: Option<&str>,
        active_provider_id: Option<Option<&str>>,
        pinned_video_path: Option<Option<&str>>,
        pinned_video_duration_sec: Option<Option<f64>>,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        if let Some(t) = title {
            self.conn
                .execute("UPDATE sessions SET title = ?2, updated_at = ?3 WHERE id = ?1", params![id, t.trim(), now])
                .map_err(|e| e.to_string())?;
        }
        if let Some(d) = description {
            self.conn
                .execute("UPDATE sessions SET description = ?2, updated_at = ?3 WHERE id = ?1", params![id, d.trim(), now])
                .map_err(|e| e.to_string())?;
        }
        if let Some(p) = active_provider_id {
            self.conn
                .execute("UPDATE sessions SET active_provider_id = ?2, updated_at = ?3 WHERE id = ?1", params![id, p, now])
                .map_err(|e| e.to_string())?;
        }
        if let Some(vp) = pinned_video_path {
            self.conn
                .execute("UPDATE sessions SET pinned_video_path = ?2, updated_at = ?3 WHERE id = ?1", params![id, vp, now])
                .map_err(|e| e.to_string())?;
        }
        if let Some(vd) = pinned_video_duration_sec {
            self.conn
                .execute("UPDATE sessions SET pinned_video_duration_sec = ?2, updated_at = ?3 WHERE id = ?1", params![id, vd, now])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn clear_session_video(&self, id: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE sessions SET pinned_video_path = NULL, pinned_video_duration_sec = NULL, updated_at = ?2 WHERE id = ?1",
                params![id, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // Direct MCP and interactive generation need the same protection as
    // queued jobs. Never keep a SQLite transaction open during a render.
    fn lock_project(&self, id: &str, exclusive: bool) -> Result<Option<File>, String> {
        use sha2::{Digest, Sha256};
        let Some(path) = self.conn.path().filter(|p| !p.is_empty()) else {
            return Ok(None); // In-memory test database.
        };
        let lock_dir = Path::new(path).with_extension("session-locks");
        std::fs::create_dir_all(&lock_dir).map_err(|e| e.to_string())?;
        let lock = open_lock_file(&lock_dir.join(hex::encode(Sha256::digest(id))))?;
        let result = if exclusive { lock.try_lock() } else { lock.try_lock_shared() };
        result.map_err(|e| match e {
            TryLockError::WouldBlock => "This project is being used by another operation.".to_string(),
            TryLockError::Error(e) => e.to_string(),
        })?;
        Ok(Some(lock))
    }

    pub fn active_session_lease(&self, id: &str) -> Result<Option<File>, String> {
        let lock = self.lock_project(id, false)?;
        if !self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions WHERE id = ?1 AND deleted_at IS NULL)",
            params![id], |r| r.get::<_, bool>(0),
        ).map_err(|e| e.to_string())? {
            return Err("An active project is required.".into());
        }
        Ok(lock)
    }

    fn begin_session_removal(&self, id: &str) -> Result<(Option<File>, rusqlite::Transaction<'_>), String> {
        let lock = self.lock_project(id, true)?;
        let tx = rusqlite::Transaction::new_unchecked(&self.conn, rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM generation_queue WHERE session_id = ?1 AND status = 'running')",
            params![id], |r| r.get::<_, bool>(0),
        ).map_err(|e| e.to_string())? {
            return Err("Wait for generation to finish before deleting the project.".into());
        }
        Ok((lock, tx))
    }

    pub fn delete_session(&self, id: &str) -> Result<(), String> {
        let (_lease, tx) = self.begin_session_removal(id)?;
        self.conn
            .execute(
                "DELETE FROM upload_queue WHERE take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                params![id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "DELETE FROM take_edit_states WHERE take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                params![id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "DELETE FROM take_analyses WHERE take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                params![id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "DELETE FROM collection_items WHERE take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                params![id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM mixer_states WHERE session_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM video_timelines WHERE session_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM sessions WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    // ---------- Takes ----------

    fn map_take(r: &rusqlite::Row<'_>) -> rusqlite::Result<TakeRecord> {
        let tags_raw: String = r.get(9)?;
        let tags = serde_json::from_str::<Vec<String>>(&tags_raw).unwrap_or_default();
        Ok(TakeRecord {
            id: r.get(0)?,
            session_id: r.get(1)?,
            parent_take_id: r.get(2)?,
            title_en: r.get(3)?,
            title_cs: r.get(4)?,
            prompt: r.get(5)?,
            lyrics: r.get(6)?,
            genre: r.get(7)?,
            mood: r.get(8)?,
            tags,
            bpm: r.get(10)?,
            duration_sec: r.get(11)?,
            duration_bucket: r.get(12)?,
            vocal_mode: r.get(13)?,
            vocal_language: r.get(14)?,
            voiceover_safe: r.get::<_, i64>(15)? != 0,
            seed: r.get(16)?,
            provider_id: r.get(17)?,
            provider_origin: r.get(18)?,
            model_revision: r.get(19)?,
            status: r.get(20)?,
            progress_pct: r.get(21)?,
            phase: r.get(22)?,
            error_message: r.get(23)?,
            external_job_id: r.get(24)?,
            file_path: r.get(25)?,
            audio_format: r.get(26)?,
            file_bytes: r.get(27)?,
            sha256: r.get(28)?,
            peaks_hex: r.get(29)?,
            qa_json: r.get(30)?,
            approved: r.get::<_, i64>(31)? != 0,
            published_track_id: r.get(32)?,
            review_status: r.get(33)?,
            style_match_json: r.get(34)?,
            take_role: r.get::<_, Option<String>>(35)?.unwrap_or_else(|| "main".to_string()),
            created_at: r.get(36)?,
            updated_at: r.get(37)?,
            requested_duration_sec: r.get(38)?,
            published_visibility: r.get(39)?,
            review_note: r.get(40)?,
            reviewed_at: r.get(41)?,
            verified_at: r.get(42)?,
            verified_account_id: r.get(43)?,
            deleted_at: r.get(44)?,
            branch_name: r.get(45)?,
            user_notes: r.get(46)?,
            rating: r.get(47)?,
            color_label: r.get(48)?,
            revision_of_track_id: r.get(49)?,
            original_file_path: r.get(50)?,
            mix_sources: serde_json::from_str(&r.get::<_, String>(52)?).map_err(|e|
                rusqlite::Error::FromSqlConversionFailure(52, rusqlite::types::Type::Text, Box::new(e))
            )?,
            source_origin_kind: r.get::<_, Option<String>>(51)?.unwrap_or_else(|| "generated".to_string()),
        })
    }

    pub fn list_takes(&self, session_id: Option<&str>) -> Result<Vec<TakeRecord>, String> {
        let sql_all = "SELECT id, session_id, parent_take_id, title_en, title_cs, prompt, lyrics, genre, mood, tags_json,
                              bpm, duration_sec, duration_bucket, vocal_mode, vocal_language, voiceover_safe, seed,
                              provider_id, provider_origin, model_revision, status, progress_pct, phase, error_message,
                              external_job_id, file_path, audio_format, file_bytes, sha256, peaks_hex, qa_json,
                              approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at,
                              requested_duration_sec, published_visibility, review_note, reviewed_at, verified_at, verified_account_id, deleted_at,
                              branch_name, user_notes, rating, color_label, revision_of_track_id, original_file_path, source_origin_kind, mix_sources_json
                       FROM takes WHERE deleted_at IS NULL ORDER BY created_at DESC";
        let sql_one = "SELECT id, session_id, parent_take_id, title_en, title_cs, prompt, lyrics, genre, mood, tags_json,
                              bpm, duration_sec, duration_bucket, vocal_mode, vocal_language, voiceover_safe, seed,
                              provider_id, provider_origin, model_revision, status, progress_pct, phase, error_message,
                              external_job_id, file_path, audio_format, file_bytes, sha256, peaks_hex, qa_json,
                              approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at,
                              requested_duration_sec, published_visibility, review_note, reviewed_at, verified_at, verified_account_id, deleted_at,
                              branch_name, user_notes, rating, color_label, revision_of_track_id, original_file_path, source_origin_kind, mix_sources_json
                       FROM takes WHERE session_id = ?1 AND deleted_at IS NULL ORDER BY created_at ASC";
        if let Some(sid) = session_id {
            let mut stmt = self.conn.prepare(sql_one).map_err(|e| e.to_string())?;
            let rows = stmt.query_map(params![sid], Self::map_take).map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        } else {
            let mut stmt = self.conn.prepare(sql_all).map_err(|e| e.to_string())?;
            let rows = stmt.query_map([], Self::map_take).map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        }
    }

    pub fn get_take(&self, id: &str) -> Result<Option<TakeRecord>, String> {
        self.conn
            .query_row(
                "SELECT id, session_id, parent_take_id, title_en, title_cs, prompt, lyrics, genre, mood, tags_json,
                        bpm, duration_sec, duration_bucket, vocal_mode, vocal_language, voiceover_safe, seed,
                        provider_id, provider_origin, model_revision, status, progress_pct, phase, error_message,
                        external_job_id, file_path, audio_format, file_bytes, sha256, peaks_hex, qa_json,
                        approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at,
                        requested_duration_sec, published_visibility, review_note, reviewed_at, verified_at, verified_account_id, deleted_at,
                        branch_name, user_notes, rating, color_label, revision_of_track_id, original_file_path, source_origin_kind, mix_sources_json
                 FROM takes WHERE id = ?1",
                params![id],
                Self::map_take,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn record_stem_hash(&self, take_id: &str, hash: &str) -> Result<(), String> {
        self.conn.execute(
            "INSERT OR IGNORE INTO stem_hashes (take_id, sha256) VALUES (?1, ?2)",
            params![take_id, hash],
        ).map(|_| ()).map_err(|e| e.to_string())
    }

    pub fn is_known_stem(&self, take_id: &str, hash: &str) -> Result<bool, String> {
        self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM stem_hashes WHERE take_id = ?1 AND sha256 = ?2)",
            params![take_id, hash], |row| row.get(0),
        ).map_err(|e| e.to_string())
    }

    pub fn insert_take(&self, take: &TakeRecord) -> Result<(), String> {
        let tags_json = serde_json::to_string(&take.tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "INSERT INTO takes (
                   id, session_id, parent_take_id, title_en, title_cs, prompt, lyrics, genre, mood, tags_json,
                   bpm, duration_sec, duration_bucket, vocal_mode, vocal_language, voiceover_safe, seed,
                   provider_id, provider_origin, model_revision, status, progress_pct, phase, error_message,
                   external_job_id, file_path, audio_format, file_bytes, sha256, peaks_hex, qa_json,
                   approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at,
                   requested_duration_sec, published_visibility, review_note, reviewed_at, verified_at, verified_account_id, deleted_at,
                   branch_name, user_notes, rating, color_label, revision_of_track_id, original_file_path, source_origin_kind, mix_sources_json
                 ) VALUES (
                   ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                   ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                   ?18, ?19, ?20, ?21, ?22, ?23, ?24,
                   ?25, ?26, ?27, ?28, ?29, ?30, ?31,
                   ?32, ?33, ?34, ?35, ?36, ?37, ?38,
                   ?39, ?40, ?41, ?42, ?43, ?44, ?45,
                   ?46, ?47, ?48, ?49, ?50, ?51, ?52, ?53
                 )",
                params![
                    take.id,
                    take.session_id,
                    take.parent_take_id,
                    take.title_en,
                    take.title_cs,
                    take.prompt,
                    take.lyrics,
                    take.genre,
                    take.mood,
                    tags_json,
                    take.bpm,
                    take.duration_sec,
                    take.duration_bucket,
                    take.vocal_mode,
                    take.vocal_language,
                    if take.voiceover_safe { 1 } else { 0 },
                    take.seed,
                    take.provider_id,
                    take.provider_origin,
                    take.model_revision,
                    take.status,
                    take.progress_pct,
                    take.phase,
                    take.error_message,
                    take.external_job_id,
                    take.file_path,
                    take.audio_format,
                    take.file_bytes,
                    take.sha256,
                    take.peaks_hex,
                    take.qa_json,
                    if take.approved { 1 } else { 0 },
                    take.published_track_id,
                    take.review_status,
                    take.style_match_json,
                    take.take_role,
                    take.created_at,
                    take.updated_at,
                    take.requested_duration_sec,
                    take.published_visibility,
                    take.review_note,
                    take.reviewed_at,
                    take.verified_at,
                    take.verified_account_id,
                    take.deleted_at,
                    take.branch_name,
                    take.user_notes,
                    take.rating,
                    take.color_label,
                    take.revision_of_track_id,
                    take.original_file_path,
                    if take.source_origin_kind.is_empty() { "generated" } else { take.source_origin_kind.as_str() },
                    serde_json::to_string(&take.mix_sources).map_err(|e| e.to_string())?,
                ],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("UPDATE sessions SET updated_at = ?2 WHERE id = ?1", params![take.session_id, take.updated_at])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_take_style_match(&self, id: &str, style_match_json: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE takes SET style_match_json = ?2 WHERE id = ?1",
                params![id, style_match_json],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_take_metadata(&self, id: &str, update: TakeMetadataUpdate<'_>) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(update.tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "UPDATE takes SET title_en = ?2, title_cs = ?3, genre = ?4, mood = ?5, tags_json = ?6,
                 voiceover_safe = ?7, updated_at = ?8 WHERE id = ?1",
                params![
                    id,
                    update.title_en,
                    update.title_cs,
                    update.genre,
                    update.mood,
                    tags_json,
                    if update.voiceover_safe { 1 } else { 0 },
                    now
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_take_approved(&self, id: &str, approved: bool) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE takes SET approved = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, if approved { 1 } else { 0 }, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn mark_take_published(
        &self,
        id: &str,
        track_id: &str,
        review_status: &str,
        visibility: &str,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE takes SET published_track_id = ?2, review_status = ?3, published_visibility = ?4, updated_at = ?5 WHERE id = ?1",
                params![id, track_id, review_status, visibility, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_published_track_status_detailed(
        &self,
        track_id: &str,
        review_status: &str,
        visibility: &str,
        review_note: Option<&str>,
        reviewed_at: Option<&str>,
        verified_at: Option<&str>,
        verified_account_id: Option<&str>,
    ) -> Result<Vec<StatusChangeEvent>, String> {
        let now = Utc::now().to_rfc3339();
        let eff_verified_at = verified_at.unwrap_or(&now);
        let mut changes = Vec::new();

        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, title_cs, review_status, published_visibility FROM takes WHERE published_track_id = ?1")
                .map_err(|e| e.to_string())?;
            let rows: Vec<(String, String, Option<String>, Option<String>)> = stmt
                .query_map(params![track_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            for (id, title, old_rev, old_vis) in rows {
                if old_rev.as_deref() != Some(review_status) || old_vis.as_deref() != Some(visibility) {
                    changes.push(StatusChangeEvent {
                        track_id: track_id.to_string(),
                        kind: "take".to_string(),
                        item_id: id,
                        title,
                        old_status: old_rev,
                        new_status: review_status.to_string(),
                        visibility: visibility.to_string(),
                        review_note: review_note.map(String::from),
                    });
                }
            }
        }
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, label, review_status, published_visibility FROM take_cuts WHERE published_track_id = ?1")
                .map_err(|e| e.to_string())?;
            let rows: Vec<(String, String, Option<String>, Option<String>)> = stmt
                .query_map(params![track_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            for (id, title, old_rev, old_vis) in rows {
                if old_rev.as_deref() != Some(review_status) || old_vis.as_deref() != Some(visibility) {
                    changes.push(StatusChangeEvent {
                        track_id: track_id.to_string(),
                        kind: "cut".to_string(),
                        item_id: id,
                        title,
                        old_status: old_rev,
                        new_status: review_status.to_string(),
                        visibility: visibility.to_string(),
                        review_note: review_note.map(String::from),
                    });
                }
            }
        }

        self.conn
            .execute(
                "UPDATE takes
                    SET review_status = ?2,
                        published_visibility = ?3,
                        review_note = ?4,
                        reviewed_at = ?5,
                        verified_at = ?6,
                        verified_account_id = ?7,
                        updated_at = ?8
                  WHERE published_track_id = ?1",
                params![
                    track_id,
                    review_status,
                    visibility,
                    review_note,
                    reviewed_at,
                    eff_verified_at,
                    verified_account_id,
                    now
                ],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE take_cuts
                    SET review_status = ?2,
                        published_visibility = ?3,
                        review_note = ?4,
                        reviewed_at = ?5,
                        verified_at = ?6,
                        verified_account_id = ?7
                  WHERE published_track_id = ?1",
                params![
                    track_id,
                    review_status,
                    visibility,
                    review_note,
                    reviewed_at,
                    eff_verified_at,
                    verified_account_id
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(changes)
    }

    pub fn sync_published_statuses_from_server_items_with_account(
        &self,
        items: &[serde_json::Value],
        verified_at: Option<&str>,
        account_user_id: Option<&str>,
    ) -> Result<Vec<StatusChangeEvent>, String> {
        self.conn
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|e| format!("Failed starting status sync transaction: {e}"))?;
        let res = (|| -> Result<Vec<StatusChangeEvent>, String> {
            let mut all_changes = Vec::new();
            for item in items {
                let Some(tid) = item["id"].as_str().filter(|s| !s.is_empty()) else {
                    continue;
                };
                let rights_status = item["rights_status"].as_str();
                let (review_status, visibility) = if rights_status == Some("revoked") {
                    ("revoked", "project_private")
                } else {
                    let rev = item["review_status"].as_str().unwrap_or("pending_review");
                    let vis = item["visibility"].as_str().unwrap_or(if rev == "approved" {
                        "social_library"
                    } else {
                        "project_private"
                    });
                    (rev, vis)
                };
                let review_note = item["review_note"].as_str();
                let reviewed_at = item["reviewed_at"].as_str();
                let changes = self.sync_published_track_status_detailed(
                    tid,
                    review_status,
                    visibility,
                    review_note,
                    reviewed_at,
                    verified_at,
                    account_user_id,
                )?;
                all_changes.extend(changes);
            }
            Ok(all_changes)
        })();
        match res {
            Ok(changes) => {
                self.conn
                    .execute_batch("COMMIT;")
                    .map_err(|e| format!("Failed committing status sync transaction: {e}"))?;
                Ok(changes)
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK;");
                Err(e)
            }
        }
    }

    pub fn sync_published_statuses_from_server_items(
        &self,
        items: &[serde_json::Value],
    ) -> Result<usize, String> {
        let now = Utc::now().to_rfc3339();
        let changes = self.sync_published_statuses_from_server_items_with_account(items, Some(&now), None)?;
        Ok(changes.len())
    }

    pub fn list_published_track_ids(&self) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT DISTINCT published_track_id FROM takes
                  WHERE published_track_id IS NOT NULL AND published_track_id != '' AND deleted_at IS NULL
                 UNION
                 SELECT DISTINCT published_track_id FROM take_cuts
                  WHERE published_track_id IS NOT NULL AND published_track_id != '' AND deleted_at IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    fn collect_active_json_media_paths(
        &self,
        exclude_session_id: Option<&str>,
    ) -> Result<std::collections::HashSet<String>, String> {
        let mut paths = std::collections::HashSet::new();
        let vt_rows: Vec<String> = if let Some(ex) = exclude_session_id {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT vt.state_json FROM video_timelines vt
                     JOIN sessions s ON s.id = vt.session_id
                     WHERE s.deleted_at IS NULL AND vt.session_id != ?1",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![ex], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT vt.state_json FROM video_timelines vt
                     JOIN sessions s ON s.id = vt.session_id
                     WHERE s.deleted_at IS NULL",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        for raw in vt_rows {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(vp) = val["video_path"].as_str().filter(|s| !s.trim().is_empty()) {
                    paths.insert(vp.to_string());
                }
                if let Some(clips) = val["clips"].as_array() {
                    for c in clips {
                        if let Some(fp) = c["file_path"].as_str().filter(|s| !s.trim().is_empty()) {
                            paths.insert(fp.to_string());
                        }
                    }
                }
            }
        }

        let ms_rows: Vec<String> = if let Some(ex) = exclude_session_id {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT ms.state_json FROM mixer_states ms
                     JOIN sessions s ON s.id = ms.session_id
                     WHERE s.deleted_at IS NULL AND ms.session_id != ?1",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![ex], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT ms.state_json FROM mixer_states ms
                     JOIN sessions s ON s.id = ms.session_id
                     WHERE s.deleted_at IS NULL",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        for raw in ms_rows {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(chs) = val["channels"].as_array() {
                    for ch in chs {
                        if let Some(fp) = ch["file_path"].as_str().filter(|s| !s.trim().is_empty()) {
                            paths.insert(fp.to_string());
                        }
                    }
                }
            }
        }
        Ok(paths)
    }

    pub fn delete_take_with_media(&self, id: &str) -> Result<(Option<String>, Vec<String>), String> {
        let row: Option<(String, Option<String>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT session_id, file_path, original_file_path FROM takes WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let mut candidate_paths = Vec::new();
        let mut session_id = None;
        if let Some((sid, fp, orig_fp)) = row {
            session_id = Some(sid);
            if let Some(p) = fp {
                candidate_paths.push(p);
            }
            if let Some(op) = orig_fp {
                candidate_paths.push(op);
            }
        }
        if let Ok(cuts) = self.list_cuts(id) {
            for c in cuts {
                candidate_paths.push(c.file_path);
            }
        }
        self.conn
            .execute("DELETE FROM upload_queue WHERE take_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM take_edit_states WHERE take_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM take_analyses WHERE take_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM collection_items WHERE take_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM mixer_states WHERE take_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM takes WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;

        let mut active_paths: std::collections::HashSet<String> = std::collections::HashSet::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT file_path FROM takes WHERE file_path IS NOT NULL
                     UNION
                     SELECT original_file_path FROM takes WHERE original_file_path IS NOT NULL
                     UNION
                     SELECT file_path FROM take_cuts",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            for p in rows.flatten() {
                active_paths.insert(p);
            }
        }
        if let Ok(json_refs) = self.collect_active_json_media_paths(None) {
            active_paths.extend(json_refs);
        }
        let safe_paths = candidate_paths
            .into_iter()
            .filter(|p| !active_paths.contains(p))
            .collect();
        Ok((session_id, safe_paths))
    }

    // ---------- Cuts ----------

    pub fn insert_cut(&self, cut: &TakeCutRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO take_cuts (id, parent_take_id, label, start_sec, duration_sec, duration_bucket,
                  fade_in_sec, fade_out_sec, file_path, file_bytes, sha256, peaks_hex, published_track_id, review_status, published_visibility, review_note, reviewed_at, verified_at, verified_account_id, deleted_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
                params![
                    cut.id,
                    cut.parent_take_id,
                    cut.label,
                    cut.start_sec,
                    cut.duration_sec,
                    cut.duration_bucket,
                    cut.fade_in_sec,
                    cut.fade_out_sec,
                    cut.file_path,
                    cut.file_bytes,
                    cut.sha256,
                    cut.peaks_hex,
                    cut.published_track_id,
                    cut.review_status,
                    cut.published_visibility,
                    cut.review_note,
                    cut.reviewed_at,
                    cut.verified_at,
                    cut.verified_account_id,
                    cut.deleted_at,
                    cut.created_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_all_cuts(&self) -> Result<Vec<TakeCutRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT c.id, c.parent_take_id, c.label, c.start_sec, c.duration_sec, c.duration_bucket,
                        c.fade_in_sec, c.fade_out_sec, c.file_path, c.file_bytes, c.sha256, c.peaks_hex,
                        c.published_track_id, c.review_status, c.created_at, c.published_visibility,
                        c.review_note, c.reviewed_at, c.verified_at, c.verified_account_id, c.deleted_at
                 FROM take_cuts c
                 JOIN takes t ON t.id = c.parent_take_id
                 WHERE c.deleted_at IS NULL AND t.deleted_at IS NULL
                 ORDER BY c.created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(TakeCutRecord {
                    id: r.get(0)?,
                    parent_take_id: r.get(1)?,
                    label: r.get(2)?,
                    start_sec: r.get(3)?,
                    duration_sec: r.get(4)?,
                    duration_bucket: r.get(5)?,
                    fade_in_sec: r.get(6)?,
                    fade_out_sec: r.get(7)?,
                    file_path: r.get(8)?,
                    file_bytes: r.get(9)?,
                    sha256: r.get(10)?,
                    peaks_hex: r.get(11)?,
                    published_track_id: r.get(12)?,
                    review_status: r.get(13)?,
                    created_at: r.get(14)?,
                    published_visibility: r.get(15)?,
                    review_note: r.get(16)?,
                    reviewed_at: r.get(17)?,
                    verified_at: r.get(18)?,
                    verified_account_id: r.get(19)?,
                    deleted_at: r.get(20)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn list_cuts(&self, parent_take_id: &str) -> Result<Vec<TakeCutRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, parent_take_id, label, start_sec, duration_sec, duration_bucket,
                        fade_in_sec, fade_out_sec, file_path, file_bytes, sha256, peaks_hex,
                        published_track_id, review_status, created_at, published_visibility,
                        review_note, reviewed_at, verified_at, verified_account_id, deleted_at
                 FROM take_cuts WHERE parent_take_id = ?1 AND deleted_at IS NULL ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![parent_take_id], |r| {
                Ok(TakeCutRecord {
                    id: r.get(0)?,
                    parent_take_id: r.get(1)?,
                    label: r.get(2)?,
                    start_sec: r.get(3)?,
                    duration_sec: r.get(4)?,
                    duration_bucket: r.get(5)?,
                    fade_in_sec: r.get(6)?,
                    fade_out_sec: r.get(7)?,
                    file_path: r.get(8)?,
                    file_bytes: r.get(9)?,
                    sha256: r.get(10)?,
                    peaks_hex: r.get(11)?,
                    published_track_id: r.get(12)?,
                    review_status: r.get(13)?,
                    created_at: r.get(14)?,
                    published_visibility: r.get(15)?,
                    review_note: r.get(16)?,
                    reviewed_at: r.get(17)?,
                    verified_at: r.get(18)?,
                    verified_account_id: r.get(19)?,
                    deleted_at: r.get(20)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_cut(&self, cut_id: &str) -> Result<Option<TakeCutRecord>, String> {
        self.conn
            .query_row(
                "SELECT id, parent_take_id, label, start_sec, duration_sec, duration_bucket,
                        fade_in_sec, fade_out_sec, file_path, file_bytes, sha256, peaks_hex,
                        published_track_id, review_status, created_at, published_visibility,
                        review_note, reviewed_at, verified_at, verified_account_id, deleted_at
                 FROM take_cuts WHERE id = ?1",
                params![cut_id],
                |r| {
                    Ok(TakeCutRecord {
                        id: r.get(0)?,
                        parent_take_id: r.get(1)?,
                        label: r.get(2)?,
                        start_sec: r.get(3)?,
                        duration_sec: r.get(4)?,
                        duration_bucket: r.get(5)?,
                        fade_in_sec: r.get(6)?,
                        fade_out_sec: r.get(7)?,
                        file_path: r.get(8)?,
                        file_bytes: r.get(9)?,
                        sha256: r.get(10)?,
                        peaks_hex: r.get(11)?,
                        published_track_id: r.get(12)?,
                        review_status: r.get(13)?,
                        created_at: r.get(14)?,
                        published_visibility: r.get(15)?,
                        review_note: r.get(16)?,
                        reviewed_at: r.get(17)?,
                        verified_at: r.get(18)?,
                        verified_account_id: r.get(19)?,
                        deleted_at: r.get(20)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn mark_cut_published(
        &self,
        id: &str,
        track_id: &str,
        review_status: &str,
        visibility: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE take_cuts SET published_track_id = ?2, review_status = ?3, published_visibility = ?4 WHERE id = ?1",
                params![id, track_id, review_status, visibility],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_cut(&self, id: &str) -> Result<Option<String>, String> {
        let fp: Option<String> = self
            .conn
            .query_row("SELECT file_path FROM take_cuts WHERE id = ?1", params![id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM upload_queue WHERE cut_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM take_cuts WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(fp)
    }

    // ---------- Providers ----------

    pub fn list_providers(&self) -> Result<Vec<ProviderConfigRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, kind, name, enabled, is_default, base_url, model_id, endpoint_id,
                        distribution_rights, allowed_host, config_json, capabilities_json, created_at, updated_at
                 FROM provider_configs ORDER BY is_default DESC, created_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let kind_str: String = r.get(1)?;
                let kind: ProviderKind = serde_json::from_str(&format!("\"{kind_str}\""))
                    .unwrap_or(ProviderKind::CustomHttp);
                let base_url: Option<String> = r.get(5)?;
                let model_id: Option<String> = r.get(6)?;
                let config_json: String = r.get(10)?;
                let caps_raw: String = r.get(11)?;
                let parsed_caps: Option<ProviderCapabilities> =
                    serde_json::from_str(&caps_raw).ok();
                let capabilities = effective_capabilities_for_provider(
                    &kind,
                    model_id.as_deref(),
                    base_url.as_deref(),
                    &config_json,
                    parsed_caps,
                );
                Ok(ProviderConfigRecord {
                    id: r.get(0)?,
                    kind,
                    name: r.get(2)?,
                    enabled: r.get::<_, i64>(3)? != 0,
                    is_default: r.get::<_, i64>(4)? != 0,
                    base_url,
                    model_id,
                    endpoint_id: r.get(7)?,
                    distribution_rights: r.get(8)?,
                    allowed_host: r.get(9)?,
                    config_json,
                    capabilities,
                    created_at: r.get(12)?,
                    updated_at: r.get(13)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_provider(&self, id: &str) -> Result<Option<ProviderConfigRecord>, String> {
        Ok(self.list_providers()?.into_iter().find(|p| p.id == id))
    }

    pub fn provider_usage_stats(&self, provider_id: &str) -> Result<(i64, i64), String> {
        self.conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(duration_sec), 0) FROM takes WHERE provider_id = ?1",
                params![provider_id],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .map_err(|e| e.to_string())
    }

    pub fn save_provider(&self, p: &ProviderConfigRecord) -> Result<(), String> {
        let kind_str = serde_json::to_value(&p.kind)
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "custom_http".to_string());
        let caps_json = serde_json::to_string(&p.capabilities).map_err(|e| e.to_string())?;
        if p.is_default {
            self.conn
                .execute("UPDATE provider_configs SET is_default = 0", [])
                .map_err(|e| e.to_string())?;
        }
        self.conn
            .execute(
                "INSERT INTO provider_configs
                 (id, kind, name, enabled, is_default, base_url, model_id, endpoint_id, distribution_rights,
                  allowed_host, config_json, capabilities_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET
                   kind = excluded.kind,
                   name = excluded.name,
                   enabled = excluded.enabled,
                   is_default = excluded.is_default,
                   base_url = excluded.base_url,
                   model_id = excluded.model_id,
                   endpoint_id = excluded.endpoint_id,
                   distribution_rights = excluded.distribution_rights,
                   allowed_host = excluded.allowed_host,
                   config_json = excluded.config_json,
                   capabilities_json = excluded.capabilities_json,
                   updated_at = excluded.updated_at",
                params![
                    p.id,
                    kind_str,
                    p.name,
                    if p.enabled { 1 } else { 0 },
                    if p.is_default { 1 } else { 0 },
                    p.base_url,
                    p.model_id,
                    p.endpoint_id,
                    p.distribution_rights,
                    p.allowed_host,
                    p.config_json,
                    caps_json,
                    p.created_at,
                    p.updated_at
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_provider(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM provider_configs WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---------- LLMs ----------

    pub fn list_llms(&self) -> Result<Vec<LlmConfigRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, kind, name, enabled, is_default, base_url, model_id, allowed_host, created_at, updated_at
                 FROM llm_configs ORDER BY is_default DESC, created_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(LlmConfigRecord {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    name: r.get(2)?,
                    enabled: r.get::<_, i64>(3)? != 0,
                    is_default: r.get::<_, i64>(4)? != 0,
                    base_url: r.get(5)?,
                    model_id: r.get(6)?,
                    allowed_host: r.get(7)?,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn save_llm(&self, l: &LlmConfigRecord) -> Result<(), String> {
        if l.is_default {
            self.conn
                .execute("UPDATE llm_configs SET is_default = 0", [])
                .map_err(|e| e.to_string())?;
        }
        self.conn
            .execute(
                "INSERT INTO llm_configs (id, kind, name, enabled, is_default, base_url, model_id, allowed_host, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                   kind = excluded.kind,
                   name = excluded.name,
                   enabled = excluded.enabled,
                   is_default = excluded.is_default,
                   base_url = excluded.base_url,
                   model_id = excluded.model_id,
                   allowed_host = excluded.allowed_host,
                   updated_at = excluded.updated_at",
                params![
                    l.id,
                    l.kind,
                    l.name,
                    if l.enabled { 1 } else { 0 },
                    if l.is_default { 1 } else { 0 },
                    l.base_url,
                    l.model_id,
                    l.allowed_host,
                    l.created_at,
                    l.updated_at
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_llm(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM llm_configs WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        let default_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM llm_configs WHERE is_default = 1", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if default_count == 0 {
            let next_id: Option<String> = self
                .conn
                .query_row(
                    "SELECT id FROM llm_configs ORDER BY enabled DESC, created_at ASC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            if let Some(nid) = next_id {
                self.conn
                    .execute("UPDATE llm_configs SET is_default = 1 WHERE id = ?1", params![nid])
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    // ---------- Legacy Rights Migration ----------

    pub fn migrate_legacy_private_origins(&self) -> Result<usize, String> {
        let mut total = self
            .conn
            .execute(
                "UPDATE takes
                 SET provider_origin = 'private:' || provider_origin
                 WHERE provider_origin NOT LIKE 'private:%'
                   AND provider_origin NOT LIKE 'demo:%'
                   AND provider_origin NOT LIKE 'dsp:%'
                   AND (
                     EXISTS (
                       SELECT 1 FROM provider_configs p
                       WHERE p.id = takes.provider_id
                         AND p.distribution_rights != 'eligible_for_public_library'
                     )
                     OR (
                       NOT EXISTS (SELECT 1 FROM provider_configs p WHERE p.id = takes.provider_id)
                       AND takes.provider_origin != 'localiosound-cloud'
                     )
                   )",
                [],
            )
            .map_err(|e| e.to_string())?;

        for _ in 0..16 {
            let changed = self
                .conn
                .execute(
                    "UPDATE takes
                     SET provider_origin = CASE
                       WHEN EXISTS (
                         SELECT 1 FROM takes parent
                         WHERE parent.id = takes.parent_take_id
                           AND parent.provider_origin LIKE 'demo:%'
                       ) THEN 'demo:local-synth'
                       ELSE 'private:' || provider_origin
                     END
                     WHERE parent_take_id IS NOT NULL
                       AND provider_origin NOT LIKE 'private:%'
                       AND provider_origin NOT LIKE 'demo:%'
                       AND provider_origin NOT LIKE 'dsp:%'
                       AND EXISTS (
                         SELECT 1 FROM takes parent
                         WHERE parent.id = takes.parent_take_id
                           AND (parent.provider_origin LIKE 'private:%' OR parent.provider_origin LIKE 'demo:%')
                       )",
                    [],
                )
                .map_err(|e| e.to_string())?;
            total += changed;
            if changed == 0 {
                break;
            }
        }
        Ok(total)
    }

    // ---------- Upload Queue ----------

    fn map_upload_queue(r: &rusqlite::Row<'_>) -> rusqlite::Result<UploadQueueRecord> {
        Ok(UploadQueueRecord {
            id: r.get(0)?,
            take_id: r.get(1)?,
            cut_id: r.get(2)?,
            target_visibility: r.get(3)?,
            idempotency_key: r.get(4)?,
            status: r.get(5)?,
            error_message: r.get(6)?,
            upload_id: r.get(7)?,
            track_id: r.get(8)?,
            attempts: r.get(9)?,
            created_at: r.get(10)?,
            updated_at: r.get(11)?,
            attest_ai_generated: r.get::<_, Option<i64>>(12)?.map(|v| v != 0),
            attest_no_third_party_copyright: r.get::<_, Option<i64>>(13)?.map(|v| v != 0),
            attest_license_grant: r.get::<_, Option<i64>>(14)?.map(|v| v != 0),
            source_sha256: r.get(15)?,
            original_source_sha256: r.get(16)?,
            account_id: r.get(17)?,
        })
    }

    pub fn recover_interrupted_uploads(&self) -> Result<usize, String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE upload_queue
                 SET status = 'failed',
                     error_message = 'Upload interrupted before completion. Retry to resume.',
                     updated_at = ?1
                 WHERE status = 'uploading'",
                params![now],
            )
            .map_err(|e| e.to_string())
    }

    pub fn get_upload_queue_by_idempotency(&self, key: &str) -> Result<Option<UploadQueueRecord>, String> {
        self.conn
            .query_row(
                "SELECT id, take_id, cut_id, target_visibility, idempotency_key, status,
                        error_message, upload_id, track_id, attempts, created_at, updated_at,
                        attest_ai_generated, attest_no_third_party_copyright, attest_license_grant,
                        source_sha256, original_source_sha256, account_id
                 FROM upload_queue WHERE idempotency_key = ?1",
                params![key],
                Self::map_upload_queue,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn upsert_upload_queue(&self, item: &UploadQueueRecord) -> Result<(), String> {
        let opt_bool = |b: Option<bool>| b.map(|v| if v { 1i64 } else { 0i64 });
        let written = self.conn
            .execute(
                "INSERT INTO upload_queue
                 (id, take_id, cut_id, target_visibility, idempotency_key, status, error_message, upload_id, track_id, attempts, created_at, updated_at,
                  attest_ai_generated, attest_no_third_party_copyright, attest_license_grant, source_sha256, original_source_sha256, account_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
                 ON CONFLICT(idempotency_key) DO UPDATE SET
                   target_visibility = excluded.target_visibility,
                   status = excluded.status,
                   error_message = excluded.error_message,
                   upload_id = excluded.upload_id,
                   track_id = excluded.track_id,
                   attempts = excluded.attempts,
                   attest_ai_generated = excluded.attest_ai_generated,
                   attest_no_third_party_copyright = excluded.attest_no_third_party_copyright,
                   attest_license_grant = excluded.attest_license_grant,
                   source_sha256 = excluded.source_sha256,
                   original_source_sha256 = excluded.original_source_sha256,
                   updated_at = excluded.updated_at
                 WHERE upload_queue.account_id IS excluded.account_id AND upload_queue.id = excluded.id",
                params![
                    item.id,
                    item.take_id,
                    item.cut_id,
                    item.target_visibility,
                    item.idempotency_key,
                    item.status,
                    item.error_message,
                    item.upload_id,
                    item.track_id,
                    item.attempts,
                    item.created_at,
                    item.updated_at,
                    opt_bool(item.attest_ai_generated),
                    opt_bool(item.attest_no_third_party_copyright),
                    opt_bool(item.attest_license_grant),
                    item.source_sha256,
                    item.original_source_sha256,
                    item.account_id
                ],
            )
            .map_err(|e| e.to_string())?;
        if written != 1 {
            return Err("Upload queue owner or item changed.".into());
        }
        Ok(())
    }

    pub fn list_upload_queue(&self) -> Result<Vec<UploadQueueRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, take_id, cut_id, target_visibility, idempotency_key, status,
                        error_message, upload_id, track_id, attempts, created_at, updated_at,
                        attest_ai_generated, attest_no_third_party_copyright, attest_license_grant,
                        source_sha256, original_source_sha256, account_id
                 FROM upload_queue ORDER BY updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], Self::map_upload_queue)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    // ---------- Settings & Storage ----------

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row("SELECT value_json FROM app_settings WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn set_setting(&self, key: &str, value_json: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![key, value_json],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn protected_take_ids(&self) -> Result<std::collections::HashSet<String>, String> {
        let mut protected = std::collections::HashSet::new();
        let mut s_stmt = self
            .conn
            .prepare("SELECT style_dna_json FROM sessions WHERE style_dna_json IS NOT NULL")
            .map_err(|e| e.to_string())?;
        let dna_rows = s_stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for raw in dna_rows.flatten() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(arr) = v.get("anchor_take_ids").and_then(|x| x.as_array()) {
                    for aid in arr.iter().filter_map(|x| x.as_str()) {
                        protected.insert(aid.to_string());
                    }
                }
            }
        }
        drop(s_stmt);

        let mut q_stmt = self
            .conn
            .prepare("SELECT DISTINCT take_id FROM upload_queue WHERE status != 'completed'")
            .map_err(|e| e.to_string())?;
        let q_rows = q_stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for tid in q_rows.flatten() {
            protected.insert(tid);
        }
        drop(q_stmt);

        let mut c_stmt = self
            .conn
            .prepare("SELECT DISTINCT parent_take_id FROM take_cuts WHERE published_track_id IS NOT NULL")
            .map_err(|e| e.to_string())?;
        let c_rows = c_stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for tid in c_rows.flatten() {
            protected.insert(tid);
        }
        drop(c_stmt);

        Ok(protected)
    }

    pub fn storage_stats(&self) -> Result<StorageStats, String> {
        let protected = self.protected_take_ids()?;
        let take_bytes: i64 = self
            .conn
            .query_row("SELECT COALESCE(SUM(file_bytes), 0) FROM takes WHERE deleted_at IS NULL", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let cut_bytes: i64 = self
            .conn
            .query_row("SELECT COALESCE(SUM(file_bytes), 0) FROM take_cuts WHERE deleted_at IS NULL", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let take_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM takes WHERE deleted_at IS NULL", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let approved_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM takes WHERE approved = 1 AND deleted_at IS NULL", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;

        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.id, t.file_bytes + COALESCE((SELECT SUM(c.file_bytes) FROM take_cuts c WHERE c.parent_take_id = t.id AND c.deleted_at IS NULL), 0)
                 FROM takes t WHERE t.approved = 0 AND t.published_track_id IS NULL AND t.deleted_at IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let candidates = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut unapproved_count = 0i64;
        let mut unapproved_bytes = 0i64;
        for (id, bytes) in candidates {
            if !protected.contains(&id) {
                unapproved_count += 1;
                unapproved_bytes += bytes;
            }
        }
        Ok(StorageStats {
            total_bytes: take_bytes + cut_bytes,
            take_count,
            approved_count,
            unapproved_bytes,
            unapproved_count,
        })
    }

    pub fn trash_session(&self, id: &str) -> Result<(), String> {
        let (_lease, tx) = self.begin_session_removal(id)?;
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "UPDATE generation_queue SET status = 'cancelled', finished_at = ?2, updated_at = ?2
             WHERE session_id = ?1 AND status = 'queued'",
            params![id, now],
        ).map_err(|e| e.to_string())?;
        self.conn
            .execute("UPDATE sessions SET deleted_at = ?2 WHERE id = ?1", params![id, now])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE takes SET deleted_at = COALESCE(deleted_at, ?2) WHERE session_id = ?1",
                params![id, now],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE take_cuts SET deleted_at = COALESCE(deleted_at, ?2)
                  WHERE parent_take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                params![id, now],
            )
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn trash_take(&self, id: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute("UPDATE takes SET deleted_at = ?2 WHERE id = ?1", params![id, now])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE take_cuts SET deleted_at = COALESCE(deleted_at, ?2) WHERE parent_take_id = ?1",
                params![id, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn trash_cut(&self, id: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute("UPDATE take_cuts SET deleted_at = ?2 WHERE id = ?1", params![id, now])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn restore_session(&self, id: &str) -> Result<(), String> {
        let sess_deleted_at: Option<String> = self
            .conn
            .query_row("SELECT deleted_at FROM sessions WHERE id = ?1", params![id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        self.conn
            .execute("UPDATE sessions SET deleted_at = NULL WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        if let Some(sd) = sess_deleted_at {
            // Restore only takes and cuts that were trashed WITH this session
            self.conn
                .execute(
                    "UPDATE takes SET deleted_at = NULL WHERE session_id = ?1 AND deleted_at = ?2",
                    params![id, sd],
                )
                .map_err(|e| e.to_string())?;
            self.conn
                .execute(
                    "UPDATE take_cuts SET deleted_at = NULL
                      WHERE parent_take_id IN (SELECT id FROM takes WHERE session_id = ?1 AND deleted_at IS NULL)
                        AND deleted_at = ?2",
                    params![id, sd],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn restore_take(&self, id: &str) -> Result<(), String> {
        let take_meta: Option<(String, Option<String>)> = self
            .conn
            .query_row("SELECT session_id, deleted_at FROM takes WHERE id = ?1", params![id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
            })
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some((sid, take_deleted_at)) = take_meta {
            self.conn
                .execute("UPDATE sessions SET deleted_at = NULL WHERE id = ?1", params![sid])
                .map_err(|e| e.to_string())?;
            self.conn
                .execute("UPDATE takes SET deleted_at = NULL WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            if let Some(td) = take_deleted_at {
                // Restore only cuts trashed WITH this take
                self.conn
                    .execute(
                        "UPDATE take_cuts SET deleted_at = NULL WHERE parent_take_id = ?1 AND deleted_at = ?2",
                        params![id, td],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn restore_cut(&self, id: &str) -> Result<(), String> {
        if let Some(parent_id) = self
            .conn
            .query_row("SELECT parent_take_id FROM take_cuts WHERE id = ?1", params![id], |r| r.get::<_, String>(0))
            .optional()
            .map_err(|e| e.to_string())?
        {
            if let Some(sid) = self
                .conn
                .query_row("SELECT session_id FROM takes WHERE id = ?1", params![parent_id], |r| r.get::<_, String>(0))
                .optional()
                .map_err(|e| e.to_string())?
            {
                self.conn
                    .execute("UPDATE sessions SET deleted_at = NULL WHERE id = ?1", params![sid])
                    .map_err(|e| e.to_string())?;
            }
            self.conn
                .execute("UPDATE takes SET deleted_at = NULL WHERE id = ?1", params![parent_id])
                .map_err(|e| e.to_string())?;
        }
        self.conn
            .execute("UPDATE take_cuts SET deleted_at = NULL WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn preview_delete_impact(&self, kind: &str, id: &str) -> Result<DeleteImpact, String> {
        match kind {
            "session" => {
                let take_count: usize = self
                    .conn
                    .query_row("SELECT COUNT(*) FROM takes WHERE session_id = ?1", params![id], |r| r.get::<_, i64>(0))
                    .map_err(|e| e.to_string())? as usize;
                let cut_count: usize = self
                    .conn
                    .query_row(
                        "SELECT COUNT(*) FROM take_cuts WHERE parent_take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                        params![id],
                        |r| r.get::<_, i64>(0),
                    )
                    .map_err(|e| e.to_string())? as usize;
                let active_queue_count: usize = self
                    .conn
                    .query_row(
                        "SELECT COUNT(*) FROM upload_queue WHERE status != 'completed' AND take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                        params![id],
                        |r| r.get::<_, i64>(0),
                    )
                    .map_err(|e| e.to_string())? as usize;
                let take_bytes: i64 = self
                    .conn
                    .query_row("SELECT COALESCE(SUM(file_bytes), 0) FROM takes WHERE session_id = ?1", params![id], |r| r.get(0))
                    .map_err(|e| e.to_string())?;
                let cut_bytes: i64 = self
                    .conn
                    .query_row(
                        "SELECT COALESCE(SUM(file_bytes), 0) FROM take_cuts WHERE parent_take_id IN (SELECT id FROM takes WHERE session_id = ?1)",
                        params![id],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                let other_refs = self.collect_active_json_media_paths(Some(id))?;
                let mut cross_project_refs = 0usize;
                if !other_refs.is_empty() {
                    let mut stmt = self
                        .conn
                        .prepare("SELECT file_path, original_file_path FROM takes WHERE session_id = ?1")
                        .map_err(|e| e.to_string())?;
                    let rows = stmt
                        .query_map(params![id], |r| {
                            Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?))
                        })
                        .map_err(|e| e.to_string())?;
                    for pair in rows.flatten() {
                        if pair.0.as_deref().map(|p| other_refs.contains(p)).unwrap_or(false)
                            || pair.1.as_deref().map(|p| other_refs.contains(p)).unwrap_or(false)
                        {
                            cross_project_refs += 1;
                        }
                    }
                }
                Ok(DeleteImpact {
                    kind: "session".to_string(),
                    id: id.to_string(),
                    take_count,
                    cut_count,
                    derived_take_count: cross_project_refs,
                    active_queue_count,
                    total_bytes: take_bytes + cut_bytes,
                })
            }
            "take" => {
                let cut_count: usize = self
                    .conn
                    .query_row("SELECT COUNT(*) FROM take_cuts WHERE parent_take_id = ?1", params![id], |r| r.get::<_, i64>(0))
                    .map_err(|e| e.to_string())? as usize;
                let mut derived_take_count: usize = self
                    .conn
                    .query_row("SELECT COUNT(*) FROM takes WHERE parent_take_id = ?1 AND deleted_at IS NULL", params![id], |r| r.get::<_, i64>(0))
                    .map_err(|e| e.to_string())? as usize;
                if let Ok(Some((sid, fp, orig))) = self
                    .conn
                    .query_row(
                        "SELECT session_id, file_path, original_file_path FROM takes WHERE id = ?1",
                        params![id],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?)),
                    )
                    .optional()
                {
                    let other_refs = self.collect_active_json_media_paths(Some(&sid))?;
                    if fp.as_deref().map(|p| other_refs.contains(p)).unwrap_or(false)
                        || orig.as_deref().map(|p| other_refs.contains(p)).unwrap_or(false)
                    {
                        derived_take_count += 1;
                    }
                }
                let active_queue_count: usize = self
                    .conn
                    .query_row("SELECT COUNT(*) FROM upload_queue WHERE status != 'completed' AND take_id = ?1", params![id], |r| r.get::<_, i64>(0))
                    .map_err(|e| e.to_string())? as usize;
                let take_bytes: i64 = self
                    .conn
                    .query_row("SELECT COALESCE(SUM(file_bytes), 0) FROM takes WHERE id = ?1", params![id], |r| r.get(0))
                    .map_err(|e| e.to_string())?;
                let cut_bytes: i64 = self
                    .conn
                    .query_row("SELECT COALESCE(SUM(file_bytes), 0) FROM take_cuts WHERE parent_take_id = ?1", params![id], |r| r.get(0))
                    .map_err(|e| e.to_string())?;
                Ok(DeleteImpact {
                    kind: "take".to_string(),
                    id: id.to_string(),
                    take_count: 1,
                    cut_count,
                    derived_take_count,
                    active_queue_count,
                    total_bytes: take_bytes + cut_bytes,
                })
            }
            _ => {
                let bytes: i64 = self
                    .conn
                    .query_row("SELECT COALESCE(SUM(file_bytes), 0) FROM take_cuts WHERE id = ?1", params![id], |r| r.get(0))
                    .map_err(|e| e.to_string())?;
                let active_queue_count: usize = self
                    .conn
                    .query_row("SELECT COUNT(*) FROM upload_queue WHERE status != 'completed' AND cut_id = ?1", params![id], |r| r.get::<_, i64>(0))
                    .map_err(|e| e.to_string())? as usize;
                Ok(DeleteImpact {
                    kind: "cut".to_string(),
                    id: id.to_string(),
                    take_count: 0,
                    cut_count: 1,
                    derived_take_count: 0,
                    active_queue_count,
                    total_bytes: bytes,
                })
            }
        }
    }

    pub fn list_trash(&self) -> Result<TrashOverview, String> {
        let sessions = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT s.id, s.title, s.description, s.active_provider_id, s.pinned_video_path,
                            s.pinned_video_duration_sec, s.style_dna_json, s.created_at, s.updated_at, s.archived,
                            (SELECT COUNT(*) FROM takes t WHERE t.session_id = s.id),
                            (SELECT COUNT(*) FROM takes t WHERE t.session_id = s.id AND t.approved = 1),
                            s.deleted_at
                     FROM sessions s WHERE s.deleted_at IS NOT NULL ORDER BY s.deleted_at DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(SessionRecord {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        description: r.get(2)?,
                        active_provider_id: r.get(3)?,
                        pinned_video_path: r.get(4)?,
                        pinned_video_duration_sec: r.get(5)?,
                        style_dna_json: r.get(6)?,
                        created_at: r.get(7)?,
                        updated_at: r.get(8)?,
                        archived: r.get::<_, i64>(9)? != 0,
                        take_count: r.get(10)?,
                        approved_count: r.get(11)?,
                        deleted_at: r.get(12)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        let takes = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT t.id, t.session_id, t.parent_take_id, t.title_en, t.title_cs, t.prompt, t.lyrics, t.genre, t.mood, t.tags_json,
                            t.bpm, t.duration_sec, t.duration_bucket, t.vocal_mode, t.vocal_language, t.voiceover_safe, t.seed,
                            t.provider_id, t.provider_origin, t.model_revision, t.status, t.progress_pct, t.phase, t.error_message,
                            t.external_job_id, t.file_path, t.audio_format, t.file_bytes, t.sha256, t.peaks_hex, t.qa_json,
                            t.approved, t.published_track_id, t.review_status, t.style_match_json, t.take_role, t.created_at, t.updated_at,
                            t.requested_duration_sec, t.published_visibility, t.review_note, t.reviewed_at, t.verified_at, t.verified_account_id, t.deleted_at,
                            t.branch_name, t.user_notes, t.rating, t.color_label, t.revision_of_track_id, t.original_file_path, t.source_origin_kind, t.mix_sources_json
                     FROM takes t
                     JOIN sessions s ON s.id = t.session_id
                     WHERE t.deleted_at IS NOT NULL AND s.deleted_at IS NULL
                     ORDER BY t.deleted_at DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt.query_map([], Self::map_take).map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        let cuts = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT c.id, c.parent_take_id, c.label, c.start_sec, c.duration_sec, c.duration_bucket,
                            c.fade_in_sec, c.fade_out_sec, c.file_path, c.file_bytes, c.sha256, c.peaks_hex,
                            c.published_track_id, c.review_status, c.created_at, c.published_visibility,
                            c.review_note, c.reviewed_at, c.verified_at, c.verified_account_id, c.deleted_at
                     FROM take_cuts c
                     JOIN takes t ON t.id = c.parent_take_id
                     WHERE c.deleted_at IS NOT NULL AND t.deleted_at IS NULL
                     ORDER BY c.deleted_at DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(TakeCutRecord {
                        id: r.get(0)?,
                        parent_take_id: r.get(1)?,
                        label: r.get(2)?,
                        start_sec: r.get(3)?,
                        duration_sec: r.get(4)?,
                        duration_bucket: r.get(5)?,
                        fade_in_sec: r.get(6)?,
                        fade_out_sec: r.get(7)?,
                        file_path: r.get(8)?,
                        file_bytes: r.get(9)?,
                        sha256: r.get(10)?,
                        peaks_hex: r.get(11)?,
                        published_track_id: r.get(12)?,
                        review_status: r.get(13)?,
                        created_at: r.get(14)?,
                        published_visibility: r.get(15)?,
                        review_note: r.get(16)?,
                        reviewed_at: r.get(17)?,
                        verified_at: r.get(18)?,
                        verified_account_id: r.get(19)?,
                        deleted_at: r.get(20)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        let total_items = sessions.len() + takes.len() + cuts.len();
        let total_bytes: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE((SELECT SUM(file_bytes) FROM takes WHERE deleted_at IS NOT NULL), 0)
                      + COALESCE((SELECT SUM(file_bytes) FROM take_cuts WHERE deleted_at IS NOT NULL), 0)",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(TrashOverview {
            sessions,
            takes,
            cuts,
            total_items,
            total_bytes,
        })
    }

    pub fn empty_trash(&self) -> Result<EmptyTrashResult, String> {
        self.conn
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|e| format!("Failed starting empty_trash tx: {e}"))?;
        let res = (|| -> Result<EmptyTrashResult, String> {
            // Collect file paths still used by any NON-trashed take/cut so shared files are never unlinked
            let mut active_paths: std::collections::HashSet<String> = std::collections::HashSet::new();
            {
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT file_path FROM takes WHERE deleted_at IS NULL AND file_path IS NOT NULL
                         UNION
                         SELECT original_file_path FROM takes WHERE deleted_at IS NULL AND original_file_path IS NOT NULL
                         UNION
                         SELECT file_path FROM take_cuts WHERE deleted_at IS NULL",
                    )
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map([], |r| r.get::<_, String>(0))
                    .map_err(|e| e.to_string())?;
                for p in rows.flatten() {
                    active_paths.insert(p);
                }
            }
            let json_refs = self.collect_active_json_media_paths(None)?;
            active_paths.extend(json_refs);

            let mut candidate_paths = Vec::new();
            let mut staging_ids = Vec::new();
            let mut stem_targets = Vec::new();

            let trashed_cuts: Vec<(String, String)> = {
                let mut stmt = self
                    .conn
                    .prepare("SELECT id, file_path FROM take_cuts WHERE deleted_at IS NOT NULL")
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(|e| e.to_string())?;
                rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
            };
            for (cid, fp) in &trashed_cuts {
                staging_ids.push(cid.clone());
                candidate_paths.push(fp.clone());
                self.conn
                    .execute("DELETE FROM upload_queue WHERE cut_id = ?1", params![cid])
                    .map_err(|e| e.to_string())?;
            }

            let trashed_takes: Vec<(String, String, Option<String>, Option<String>)> = {
                let mut stmt = self
                    .conn
                    .prepare("SELECT id, session_id, file_path, original_file_path FROM takes WHERE deleted_at IS NOT NULL")
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                    .map_err(|e| e.to_string())?;
                rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
            };
            for (tid, sid, fp, orig_fp) in &trashed_takes {
                staging_ids.push(tid.clone());
                stem_targets.push((sid.clone(), tid.clone()));
                if let Some(p) = fp {
                    candidate_paths.push(p.clone());
                }
                if let Some(op) = orig_fp {
                    candidate_paths.push(op.clone());
                }
                self.conn
                    .execute("DELETE FROM upload_queue WHERE take_id = ?1", params![tid])
                    .map_err(|e| e.to_string())?;
                self.conn
                    .execute("DELETE FROM take_edit_states WHERE take_id = ?1", params![tid])
                    .map_err(|e| e.to_string())?;
                self.conn
                    .execute("DELETE FROM take_analyses WHERE take_id = ?1", params![tid])
                    .map_err(|e| e.to_string())?;
                self.conn
                    .execute("DELETE FROM collection_items WHERE take_id = ?1", params![tid])
                    .map_err(|e| e.to_string())?;
                self.conn
                    .execute("DELETE FROM mixer_states WHERE take_id = ?1", params![tid])
                    .map_err(|e| e.to_string())?;
            }

            self.conn
                .execute(
                    "DELETE FROM mixer_states WHERE session_id IN (SELECT id FROM sessions WHERE deleted_at IS NOT NULL)",
                    [],
                )
                .map_err(|e| e.to_string())?;
            self.conn
                .execute(
                    "DELETE FROM video_timelines WHERE session_id IN (SELECT id FROM sessions WHERE deleted_at IS NOT NULL)",
                    [],
                )
                .map_err(|e| e.to_string())?;

            let c_del = self
                .conn
                .execute("DELETE FROM take_cuts WHERE deleted_at IS NOT NULL", [])
                .map_err(|e| e.to_string())?;
            let t_del = self
                .conn
                .execute("DELETE FROM takes WHERE deleted_at IS NOT NULL", [])
                .map_err(|e| e.to_string())?;
            let s_del = self
                .conn
                .execute("DELETE FROM sessions WHERE deleted_at IS NOT NULL", [])
                .map_err(|e| e.to_string())?;

            let safe_paths: Vec<String> = candidate_paths
                .into_iter()
                .filter(|p| !active_paths.contains(p))
                .collect();
            Ok((c_del + t_del + s_del, safe_paths, staging_ids, stem_targets))
        })();

        match res {
            Ok(out) => {
                self.conn.execute_batch("COMMIT;").map_err(|e| e.to_string())?;
                Ok(out)
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK;");
                Err(e)
            }
        }
    }

    pub fn cleanup_unapproved_takes(&self) -> Result<CleanupResult, String> {
        self.conn
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|e| format!("Failed starting cleanup transaction: {e}"))?;
        let result = (|| -> Result<CleanupResult, String> {
            let protected = self.protected_take_ids()?;
            let mut stmt = self
                .conn
                .prepare("SELECT id FROM takes WHERE approved = 0 AND published_track_id IS NULL AND deleted_at IS NULL")
                .map_err(|e| e.to_string())?;
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get(0))
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            drop(stmt);

            let now = Utc::now().to_rfc3339();
            let mut count = 0usize;
            for id in rows {
                if protected.contains(&id) {
                    continue;
                }
                // Move to Trash instead of permanently deleting files from disk.
                self.conn
                    .execute("UPDATE takes SET deleted_at = ?2 WHERE id = ?1", params![id, now])
                    .map_err(|e| e.to_string())?;
                self.conn
                    .execute(
                        "UPDATE take_cuts SET deleted_at = COALESCE(deleted_at, ?2) WHERE parent_take_id = ?1",
                        params![id, now],
                    )
                    .map_err(|e| e.to_string())?;
                count += 1;
            }
            Ok((count, Vec::new(), Vec::new()))
        })();

        match result {
            Ok(out) => {
                self.conn
                    .execute_batch("COMMIT;")
                    .map_err(|e| format!("Failed committing cleanup transaction: {e}"))?;
                Ok(out)
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK;");
                Err(e)
            }
        }
    }

    // ---------- Stage 1.2: Annotations, Generation Queue, Collections, Filters, Duplicates, Analytics ----------

    pub fn update_take_annotations(
        &self,
        id: &str,
        branch_name: Option<&str>,
        user_notes: Option<&str>,
        rating: Option<i32>,
        color_label: Option<&str>,
    ) -> Result<(), String> {
        if let Some(r) = rating {
            if !(1..=5).contains(&r) {
                return Err("Rating must be between 1 and 5.".to_string());
            }
        }
        let valid_color = match color_label.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
            None => None,
            Some(c) if matches!(c.as_str(), "red" | "amber" | "green" | "blue" | "purple" | "pink") => Some(c),
            Some(other) => return Err(format!("Unsupported color label: {other}")),
        };
        let clean_branch = branch_name.map(|s| s.trim()).filter(|s| !s.is_empty());
        let clean_notes = user_notes.map(|s| s.trim()).filter(|s| !s.is_empty());
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE takes
                    SET branch_name = ?2,
                        user_notes = ?3,
                        rating = ?4,
                        color_label = ?5,
                        updated_at = ?6
                  WHERE id = ?1",
                params![id, clean_branch, clean_notes, rating, valid_color, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn recover_interrupted_generation_jobs(&self) -> Result<usize, String> {
        let now = Utc::now().to_rfc3339();
        let paid = self
            .conn
            .execute(
                "UPDATE generation_queue
                    SET status = 'unknown_outcome',
                        error_message = 'Application restarted after submitting a paid generation request. Check provider history before retrying to avoid duplicate charges.',
                        updated_at = ?1
                  WHERE status = 'running' AND billing_mode <> 'local_free'",
                params![now],
            )
            .map_err(|e| e.to_string())?;
        let local = self
            .conn
            .execute(
                "UPDATE generation_queue
                    SET status = 'failed',
                        error_message = 'Generation interrupted by application restart.',
                        updated_at = ?1
                  WHERE status = 'running' AND billing_mode = 'local_free'",
                params![now],
            )
            .map_err(|e| e.to_string())?;
        Ok(paid + local)
    }

    fn map_generation_job(r: &rusqlite::Row<'_>) -> rusqlite::Result<GenerationJobRecord> {
        Ok(GenerationJobRecord {
            id: r.get(0)?,
            batch_id: r.get(1)?,
            session_id: r.get(2)?,
            parent_take_id: r.get(3)?,
            revision_of_track_id: r.get(4)?,
            provider_id: r.get(5)?,
            provider_kind: r.get(6)?,
            billing_mode: r.get(7)?,
            model_revision: r.get(8)?,
            prompt: r.get(9)?,
            payload_json: r.get(10)?,
            seed: r.get(11)?,
            variant_index: r.get(12)?,
            variant_total: r.get(13)?,
            idempotency_key: r.get(14)?,
            estimated_cost_amount: r.get(15)?,
            estimated_cost_unit: r.get(16)?,
            estimated_cost_source: r.get(17)?,
            estimated_at: r.get(18)?,
            status: r.get(19)?,
            progress_pct: r.get(20)?,
            error_message: r.get(21)?,
            external_job_id: r.get(22)?,
            result_take_id: r.get(23)?,
            started_at: r.get(24)?,
            finished_at: r.get(25)?,
            duration_ms: r.get(26)?,
            created_at: r.get(27)?,
            updated_at: r.get(28)?,
        })
    }

    pub fn insert_generation_job(&self, job: &GenerationJobRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO generation_queue (
                   id, batch_id, session_id, parent_take_id, revision_of_track_id,
                   provider_id, provider_kind, billing_mode, model_revision, prompt,
                   payload_json, seed, variant_index, variant_total, idempotency_key,
                   estimated_cost_amount, estimated_cost_unit, estimated_cost_source, estimated_at,
                   status, progress_pct, error_message, external_job_id, result_take_id,
                   started_at, finished_at, duration_ms, created_at, updated_at
                 ) VALUES (
                   ?1, ?2, ?3, ?4, ?5,
                   ?6, ?7, ?8, ?9, ?10,
                   ?11, ?12, ?13, ?14, ?15,
                   ?16, ?17, ?18, ?19,
                   ?20, ?21, ?22, ?23, ?24,
                   ?25, ?26, ?27, ?28, ?29
                 )",
                params![
                    job.id,
                    job.batch_id,
                    job.session_id,
                    job.parent_take_id,
                    job.revision_of_track_id,
                    job.provider_id,
                    job.provider_kind,
                    job.billing_mode,
                    job.model_revision,
                    job.prompt,
                    job.payload_json,
                    job.seed,
                    job.variant_index,
                    job.variant_total,
                    job.idempotency_key,
                    job.estimated_cost_amount,
                    job.estimated_cost_unit,
                    job.estimated_cost_source,
                    job.estimated_at,
                    job.status,
                    job.progress_pct,
                    job.error_message,
                    job.external_job_id,
                    job.result_take_id,
                    job.started_at,
                    job.finished_at,
                    job.duration_ms,
                    job.created_at,
                    job.updated_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_generation_jobs(&self, limit: i64) -> Result<Vec<GenerationJobRecord>, String> {
        let safe_limit = limit.clamp(1, 500);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, batch_id, session_id, parent_take_id, revision_of_track_id,
                        provider_id, provider_kind, billing_mode, model_revision, prompt,
                        payload_json, seed, variant_index, variant_total, idempotency_key,
                        estimated_cost_amount, estimated_cost_unit, estimated_cost_source, estimated_at,
                        status, progress_pct, error_message, external_job_id, result_take_id,
                        started_at, finished_at, duration_ms, created_at, updated_at
                 FROM generation_queue
                 ORDER BY created_at DESC, variant_index ASC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![safe_limit], Self::map_generation_job)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_generation_job(&self, id: &str) -> Result<Option<GenerationJobRecord>, String> {
        self.conn
            .query_row(
                "SELECT id, batch_id, session_id, parent_take_id, revision_of_track_id,
                        provider_id, provider_kind, billing_mode, model_revision, prompt,
                        payload_json, seed, variant_index, variant_total, idempotency_key,
                        estimated_cost_amount, estimated_cost_unit, estimated_cost_source, estimated_at,
                        status, progress_pct, error_message, external_job_id, result_take_id,
                        started_at, finished_at, duration_ms, created_at, updated_at
                 FROM generation_queue WHERE id = ?1",
                params![id],
                Self::map_generation_job,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn update_generation_job_running(&self, id: &str) -> Result<bool, String> {
        let now = Utc::now().to_rfc3339();
        let rows = self
            .conn
            .execute(
                "UPDATE generation_queue
                    SET status = 'running',
                        progress_pct = 15,
                        error_message = NULL,
                        started_at = ?2,
                        updated_at = ?2
                  WHERE id = ?1 AND status = 'queued'
                    AND EXISTS (SELECT 1 FROM sessions WHERE id = generation_queue.session_id AND deleted_at IS NULL)",
                params![id, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(rows > 0)
    }

    pub fn update_generation_job_completed(
        &self,
        id: &str,
        take_id: &str,
        external_job_id: Option<&str>,
        duration_ms: i64,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE generation_queue
                    SET status = 'completed',
                        progress_pct = 100,
                        result_take_id = ?2,
                        external_job_id = COALESCE(?3, external_job_id),
                        finished_at = ?4,
                        duration_ms = ?5,
                        error_message = NULL,
                        updated_at = ?4
                  WHERE id = ?1",
                params![id, take_id, external_job_id, now, duration_ms.max(0)],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_generation_job_failed(
        &self,
        id: &str,
        status: &str,
        error_message: &str,
    ) -> Result<(), String> {
        let safe_status = if matches!(status, "failed" | "unknown_outcome" | "cancelled") {
            status
        } else {
            "failed"
        };
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE generation_queue
                    SET status = ?2,
                        error_message = ?3,
                        finished_at = ?4,
                        updated_at = ?4
                  WHERE id = ?1",
                params![id, safe_status, error_message, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn cancel_generation_job(&self, id: &str) -> Result<bool, String> {
        let now = Utc::now().to_rfc3339();
        let rows = self
            .conn
            .execute(
                "UPDATE generation_queue
                    SET status = 'cancelled',
                        error_message = 'Cancelled by user.',
                        finished_at = ?2,
                        updated_at = ?2
                  WHERE id = ?1 AND status IN ('queued', 'failed', 'unknown_outcome')",
                params![id, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(rows > 0)
    }

    pub fn reset_generation_job_for_retry(&self, id: &str, new_idempotency_key: &str) -> Result<bool, String> {
        let now = Utc::now().to_rfc3339();
        let rows = self
            .conn
            .execute(
                "UPDATE generation_queue
                    SET status = 'queued',
                        progress_pct = 0,
                        error_message = NULL,
                        idempotency_key = ?2,
                        updated_at = ?3
                  WHERE id = ?1 AND status IN ('failed', 'unknown_outcome')
                    AND EXISTS (SELECT 1 FROM sessions WHERE id = generation_queue.session_id AND deleted_at IS NULL)",
                params![id, new_idempotency_key, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(rows > 0)
    }

    pub fn clear_finished_generation_jobs(&self) -> Result<usize, String> {
        let rows = self
            .conn
            .execute(
                "DELETE FROM generation_queue WHERE status IN ('completed', 'cancelled')",
                [],
            )
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn list_collections(&self) -> Result<Vec<CollectionRecord>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color, created_at FROM collections ORDER BY created_at ASC")
            .map_err(|e| e.to_string())?;
        let mut cols = stmt
            .query_map([], |r| {
                Ok(CollectionRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    take_ids: Vec::new(),
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);

        for c in &mut cols {
            let mut s = self
                .conn
                .prepare("SELECT take_id FROM collection_items WHERE collection_id = ?1 ORDER BY added_at ASC")
                .map_err(|e| e.to_string())?;
            let ids = s
                .query_map(params![c.id], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            c.take_ids = ids;
        }
        Ok(cols)
    }

    pub fn create_collection(&self, name: &str, color: &str) -> Result<CollectionRecord, String> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Collection name cannot be empty.".to_string());
        }
        let id = format!("col_{}", Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        let safe_color = if color.trim().starts_with('#') && color.trim().len() <= 9 {
            color.trim()
        } else {
            "#FF5A36"
        };
        self.conn
            .execute(
                "INSERT INTO collections (id, name, color, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![id, clean, safe_color, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(CollectionRecord {
            id,
            name: clean.to_string(),
            color: safe_color.to_string(),
            take_ids: Vec::new(),
            created_at: now,
        })
    }

    pub fn delete_collection(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM collections WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn toggle_take_collection(&self, collection_id: &str, take_id: &str, included: bool) -> Result<(), String> {
        if included {
            let now = Utc::now().to_rfc3339();
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO collection_items (collection_id, take_id, added_at) VALUES (?1, ?2, ?3)",
                    params![collection_id, take_id, now],
                )
                .map_err(|e| e.to_string())?;
        } else {
            self.conn
                .execute(
                    "DELETE FROM collection_items WHERE collection_id = ?1 AND take_id = ?2",
                    params![collection_id, take_id],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn list_saved_filters(&self) -> Result<Vec<SavedFilterRecord>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, filter_json, created_at FROM saved_filters ORDER BY created_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(SavedFilterRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    filter_json: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn save_filter(&self, name: &str, filter_json: &str) -> Result<SavedFilterRecord, String> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Filter name cannot be empty.".to_string());
        }
        let _: serde_json::Value = serde_json::from_str(filter_json)
            .map_err(|e| format!("Invalid filter JSON: {e}"))?;
        let id = format!("flt_{}", Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO saved_filters (id, name, filter_json, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![id, clean, filter_json, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(SavedFilterRecord {
            id,
            name: clean.to_string(),
            filter_json: filter_json.to_string(),
            created_at: now,
        })
    }

    pub fn delete_saved_filter(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM saved_filters WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn bulk_update_take_tags(
        &self,
        take_ids: &[String],
        add_tags: &[String],
        remove_tags: &[String],
    ) -> Result<usize, String> {
        let add_norm: Vec<String> = add_tags
            .iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let rem_set: std::collections::HashSet<String> = remove_tags
            .iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let now = Utc::now().to_rfc3339();
        let mut updated = 0usize;
        for id in take_ids {
            let raw: Option<String> = self
                .conn
                .query_row("SELECT tags_json FROM takes WHERE id = ?1", params![id], |r| r.get(0))
                .optional()
                .map_err(|e| e.to_string())?;
            let Some(tags_str) = raw else {
                continue;
            };
            let mut tags = serde_json::from_str::<Vec<String>>(&tags_str).unwrap_or_default();
            tags.retain(|t| !rem_set.contains(&t.trim().to_lowercase()));
            for a in &add_norm {
                if !tags.iter().any(|existing| existing.eq_ignore_ascii_case(a)) {
                    tags.push(a.clone());
                }
            }
            let new_json = serde_json::to_string(&tags).unwrap_or_else(|_| "[]".to_string());
            self.conn
                .execute(
                    "UPDATE takes SET tags_json = ?2, updated_at = ?3 WHERE id = ?1",
                    params![id, new_json, now],
                )
                .map_err(|e| e.to_string())?;
            updated += 1;
        }
        Ok(updated)
    }

    pub fn find_duplicate_takes(&self) -> Result<Vec<DuplicateGroupRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, sha256, file_bytes
                   FROM takes
                  WHERE deleted_at IS NULL AND sha256 IS NOT NULL AND sha256 <> ''
                  ORDER BY created_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut map: std::collections::BTreeMap<String, (Vec<String>, i64)> = std::collections::BTreeMap::new();
        for (id, sha, bytes) in rows {
            let entry = map.entry(sha).or_insert_with(|| (Vec::new(), 0));
            entry.0.push(id);
            entry.1 += bytes;
        }
        Ok(map
            .into_iter()
            .filter(|(_, (ids, _))| ids.len() > 1)
            .map(|(sha256, (take_ids, total_bytes))| DuplicateGroupRecord {
                sha256,
                take_ids,
                total_bytes,
            })
            .collect())
    }

    pub fn get_production_analytics(
        &self,
        period_days: Option<i64>,
        session_id: Option<&str>,
    ) -> Result<ProductionAnalytics, String> {
        let cutoff = period_days
            .filter(|d| *d > 0)
            .map(|d| (Utc::now() - chrono::Duration::days(d)).to_rfc3339());
        let takes = self.list_takes(session_id)?;
        let filtered_takes: Vec<TakeRecord> = takes
            .into_iter()
            .filter(|t| {
                if let Some(ref c) = cutoff {
                    t.created_at >= *c
                } else {
                    true
                }
            })
            .collect();

        let total_takes = filtered_takes.len() as i64;
        let total_audio_sec: i64 = filtered_takes.iter().map(|t| t.duration_sec as i64).sum();
        let kept_takes = filtered_takes.iter().filter(|t| t.approved).count() as i64;
        let kept_ratio_pct = if total_takes > 0 {
            ((kept_takes as f64) / (total_takes as f64)) * 100.0
        } else {
            0.0
        };
        let ratings: Vec<i32> = filtered_takes.iter().filter_map(|t| t.rating).collect();
        let rated_takes = ratings.len() as i64;
        let avg_rating = if !ratings.is_empty() {
            Some(ratings.iter().map(|&r| r as f64).sum::<f64>() / (ratings.len() as f64))
        } else {
            None
        };

        let mut disk_usage_bytes: i64 = filtered_takes.iter().map(|t| t.file_bytes).sum();
        for t in &filtered_takes {
            if let Ok(cuts) = self.list_cuts(&t.id) {
                disk_usage_bytes += cuts.iter().map(|c| c.file_bytes).sum::<i64>();
            }
        }

        let mut curator_approved = 0i64;
        let mut curator_pending = 0i64;
        let mut curator_rejected = 0i64;
        let mut curator_revoked = 0i64;
        for t in &filtered_takes {
            match t.review_status.as_deref() {
                Some("approved") => {
                    if t.published_visibility.as_deref() == Some("social_library") {
                        curator_approved += 1;
                    }
                }
                Some("pending_review") => curator_pending += 1,
                Some("rejected") => curator_rejected += 1,
                Some("revoked") => curator_revoked += 1,
                _ => {}
            }
        }

        let mut by_provider_map: std::collections::BTreeMap<(String, String), ProviderAnalyticsItem> =
            std::collections::BTreeMap::new();
        for t in &filtered_takes {
            let entry = by_provider_map
                .entry((t.provider_id.clone(), t.provider_origin.clone()))
                .or_insert_with(|| ProviderAnalyticsItem {
                    provider_id: t.provider_id.clone(),
                    provider_origin: t.provider_origin.clone(),
                    takes_count: 0,
                    completed_jobs: 0,
                    failed_jobs: 0,
                    total_audio_sec: 0,
                });
            entry.takes_count += 1;
            entry.total_audio_sec += t.duration_sec as i64;
        }

        let filtered_jobs: Vec<GenerationJobRecord> = {
            let mut sql = String::from(
                "SELECT id, batch_id, session_id, parent_take_id, revision_of_track_id, provider_id, provider_kind,
                        billing_mode, model_revision, prompt, payload_json, seed, variant_index, variant_total,
                        idempotency_key, estimated_cost_amount, estimated_cost_unit, estimated_cost_source,
                        estimated_at, status, progress_pct, error_message, external_job_id, result_take_id,
                        started_at, finished_at, duration_ms, created_at, updated_at
                 FROM generation_queue WHERE 1=1",
            );
            let mut bind_vals: Vec<String> = Vec::new();
            if let Some(sid) = session_id {
                bind_vals.push(sid.to_string());
                sql.push_str(&format!(" AND session_id = ?{}", bind_vals.len()));
            }
            if let Some(ref c) = cutoff {
                bind_vals.push(c.clone());
                sql.push_str(&format!(" AND created_at >= ?{}", bind_vals.len()));
            }
            sql.push_str(" ORDER BY created_at DESC");
            let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
            let refs: Vec<&dyn rusqlite::ToSql> = bind_vals.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
            let rows = stmt
                .query_map(refs.as_slice(), |r| {
                    Ok(GenerationJobRecord {
                        id: r.get(0)?,
                        batch_id: r.get(1)?,
                        session_id: r.get(2)?,
                        parent_take_id: r.get(3)?,
                        revision_of_track_id: r.get(4)?,
                        provider_id: r.get(5)?,
                        provider_kind: r.get(6)?,
                        billing_mode: r.get(7)?,
                        model_revision: r.get(8)?,
                        prompt: r.get(9)?,
                        payload_json: r.get(10)?,
                        seed: r.get(11)?,
                        variant_index: r.get(12)?,
                        variant_total: r.get(13)?,
                        idempotency_key: r.get(14)?,
                        estimated_cost_amount: r.get(15)?,
                        estimated_cost_unit: r.get(16)?,
                        estimated_cost_source: r.get(17)?,
                        estimated_at: r.get(18)?,
                        status: r.get(19)?,
                        progress_pct: r.get(20)?,
                        error_message: r.get(21)?,
                        external_job_id: r.get(22)?,
                        result_take_id: r.get(23)?,
                        started_at: r.get(24)?,
                        finished_at: r.get(25)?,
                        duration_ms: r.get(26)?,
                        created_at: r.get(27)?,
                        updated_at: r.get(28)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };

        let mut durations: Vec<i64> = Vec::new();
        let mut local_free_jobs = 0i64;
        let mut localiosound_credit_jobs = 0i64;
        let mut estimated_localiosound_credits = 0.0f64;
        let mut external_unknown_jobs = 0i64;

        for j in &filtered_jobs {
            if j.status == "completed" {
                if let Some(ms) = j.duration_ms {
                    durations.push(ms);
                }
            }
            let entry = by_provider_map
                .entry((j.provider_id.clone(), j.provider_kind.clone()))
                .or_insert_with(|| ProviderAnalyticsItem {
                    provider_id: j.provider_id.clone(),
                    provider_origin: j.provider_kind.clone(),
                    takes_count: 0,
                    completed_jobs: 0,
                    failed_jobs: 0,
                    total_audio_sec: 0,
                });
            if j.status == "completed" {
                entry.completed_jobs += 1;
            } else if j.status == "failed" || j.status == "unknown_outcome" {
                entry.failed_jobs += 1;
            }

            if j.status != "cancelled" {
                match j.estimated_cost_unit.as_str() {
                    "local_free" => local_free_jobs += 1,
                    "credits" => {
                        localiosound_credit_jobs += 1;
                        estimated_localiosound_credits += j.estimated_cost_amount.unwrap_or(0.0);
                    }
                    _ => external_unknown_jobs += 1,
                }
            }
        }

        durations.sort_unstable();
        let median_generation_ms = if durations.is_empty() {
            None
        } else if durations.len() % 2 == 1 {
            Some(durations[durations.len() / 2])
        } else {
            Some((durations[durations.len() / 2 - 1] + durations[durations.len() / 2]) / 2)
        };

        Ok(ProductionAnalytics {
            period_days,
            session_id: session_id.map(String::from),
            total_takes,
            total_audio_sec,
            kept_takes,
            kept_ratio_pct,
            rated_takes,
            avg_rating,
            median_generation_ms,
            disk_usage_bytes,
            curator_approved,
            curator_pending,
            curator_rejected,
            curator_revoked,
            by_provider: by_provider_map.into_values().collect(),
            local_free_jobs,
            localiosound_credit_jobs,
            estimated_localiosound_credits,
            external_unknown_jobs,
        })
    }

    // ---------- Stage 1.3: Edit & Mixer states ----------

    pub fn get_take_edit_state(&self, take_id: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT state_json FROM take_edit_states WHERE take_id = ?1",
                params![take_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn save_take_edit_state(&self, take_id: &str, state_json: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO take_edit_states (take_id, state_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(take_id) DO UPDATE SET state_json = excluded.state_json, updated_at = excluded.updated_at",
                params![take_id, state_json, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_mixer_state(&self, session_id: &str, take_id: Option<&str>) -> Result<Option<String>, String> {
        let key = format!("{}:{}", session_id, take_id.unwrap_or("__session__"));
        self.conn
            .query_row(
                "SELECT state_json FROM mixer_states WHERE id = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn list_mixer_states_for_session(
        &self,
        session_id: &str,
    ) -> Result<Vec<(Option<String>, String)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT take_id, state_json FROM mixer_states WHERE session_id = ?1 ORDER BY id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![session_id], |r| {
                Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn save_mixer_state(&self, session_id: &str, take_id: Option<&str>, state_json: &str) -> Result<(), String> {
        let key = format!("{}:{}", session_id, take_id.unwrap_or("__session__"));
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO mixer_states (id, session_id, take_id, state_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET state_json = excluded.state_json, updated_at = excluded.updated_at",
                params![key, session_id, take_id, state_json, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---------- Stage 1.4: Analyses & Prompt Templates ----------

    pub fn get_take_analysis(&self, take_id: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT analysis_json FROM take_analyses WHERE take_id = ?1",
                params![take_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn save_take_analysis(&self, take_id: &str, analysis_json: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO take_analyses (take_id, analysis_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(take_id) DO UPDATE SET analysis_json = excluded.analysis_json, updated_at = excluded.updated_at",
                params![take_id, analysis_json, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_prompt_templates(&self) -> Result<Vec<PromptTemplateRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, category, prompt, negative_prompt, genre, mood, bpm, duration_sec,
                        sections_json, voice, vocal_language, voiceover_safe, notes, created_at
                   FROM prompt_templates
                  ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PromptTemplateRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    prompt: r.get(3)?,
                    negative_prompt: r.get(4)?,
                    genre: r.get(5)?,
                    mood: r.get(6)?,
                    bpm: r.get(7)?,
                    duration_sec: r.get(8)?,
                    sections_json: r.get(9)?,
                    voice: r.get(10)?,
                    vocal_language: r.get(11)?,
                    voiceover_safe: r.get::<_, i64>(12)? != 0,
                    notes: r.get(13)?,
                    created_at: r.get(14)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn save_prompt_template(&self, rec: &PromptTemplateRecord) -> Result<PromptTemplateRecord, String> {
        if rec.name.trim().is_empty() || rec.prompt.trim().is_empty() {
            return Err("Template name and prompt cannot be empty.".to_string());
        }
        let id = if rec.id.trim().is_empty() {
            format!("tpl_{}", Uuid::new_v4())
        } else {
            rec.id.trim().to_string()
        };
        let created_at = if rec.created_at.trim().is_empty() {
            Utc::now().to_rfc3339()
        } else {
            rec.created_at.clone()
        };
        let saved = PromptTemplateRecord {
            id,
            name: rec.name.trim().to_string(),
            category: if rec.category.trim().is_empty() { "general".to_string() } else { rec.category.trim().to_string() },
            prompt: rec.prompt.trim().to_string(),
            negative_prompt: rec.negative_prompt.clone(),
            genre: rec.genre.clone(),
            mood: rec.mood.clone(),
            bpm: rec.bpm.clamp(40, 240),
            duration_sec: rec.duration_sec.clamp(5, 1800),
            sections_json: rec.sections_json.clone(),
            voice: rec.voice.clone(),
            vocal_language: rec.vocal_language.clone(),
            voiceover_safe: rec.voiceover_safe,
            notes: rec.notes.clone(),
            created_at,
        };
        self.conn
            .execute(
                "INSERT INTO prompt_templates (
                   id, name, category, prompt, negative_prompt, genre, mood, bpm, duration_sec,
                   sections_json, voice, vocal_language, voiceover_safe, notes, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   category = excluded.category,
                   prompt = excluded.prompt,
                   negative_prompt = excluded.negative_prompt,
                   genre = excluded.genre,
                   mood = excluded.mood,
                   bpm = excluded.bpm,
                   duration_sec = excluded.duration_sec,
                   sections_json = excluded.sections_json,
                   voice = excluded.voice,
                   vocal_language = excluded.vocal_language,
                   voiceover_safe = excluded.voiceover_safe,
                   notes = excluded.notes",
                params![
                    saved.id,
                    saved.name,
                    saved.category,
                    saved.prompt,
                    saved.negative_prompt,
                    saved.genre,
                    saved.mood,
                    saved.bpm,
                    saved.duration_sec,
                    saved.sections_json,
                    saved.voice,
                    saved.vocal_language,
                    if saved.voiceover_safe { 1 } else { 0 },
                    saved.notes,
                    saved.created_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(saved)
    }

    pub fn delete_prompt_template(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM prompt_templates WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---------- Stage 1.5: Video timelines ----------

    pub fn get_video_timeline(&self, session_id: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT state_json FROM video_timelines WHERE session_id = ?1",
                params![session_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn save_video_timeline(&self, session_id: &str, state_json: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO video_timelines (session_id, state_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(session_id) DO UPDATE SET state_json = excluded.state_json, updated_at = excluded.updated_at",
                params![session_id, state_json, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_defaults_and_persists_sessions_takes_and_cuts() {
        let db = StudioDb::open_in_memory().unwrap();
        let providers = db.list_providers().unwrap();
        assert_eq!(providers.len(), 2);
        assert!(providers.iter().any(|p| p.kind == ProviderKind::LocaliosoundCloud));
        assert!(providers.iter().any(|p| p.kind == ProviderKind::LocalAcestep));
        let local_prov = providers.iter().find(|p| p.kind == ProviderKind::LocalAcestep).unwrap();
        assert_eq!(local_prov.capabilities.max_duration_sec, 600);
        let cloud_prov = providers.iter().find(|p| p.kind == ProviderKind::LocaliosoundCloud).unwrap();
        assert_eq!(cloud_prov.capabilities.allowed_durations_sec, Some(vec![15, 30]));
        assert_eq!(cloud_prov.capabilities.max_duration_sec, 30);

        let sess = db.create_session("Test session", "Desc", Some("prov_local_acestep")).unwrap();
        let now = Utc::now().to_rfc3339();
        let take = TakeRecord {
            id: "take_1".to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            title_en: "Test En".to_string(),
            title_cs: "Test Cs".to_string(),
            prompt: "warm piano".to_string(),
            lyrics: None,
            genre: "cinematic".to_string(),
            mood: "warm".to_string(),
            tags: vec!["piano".to_string()],
            bpm: 110,
            duration_sec: 90,
            requested_duration_sec: Some(90),
            duration_bucket: "full".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 42,
            provider_id: "prov_local_acestep".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "ace-step-1.5-xl-turbo".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some("/tmp/take_1.wav".to_string()),
            audio_format: "wav".to_string(),
            file_bytes: 1024,
            sha256: Some("abc".to_string()),
            peaks_hex: Some("aa".to_string()),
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
        };
        db.insert_take(&take).unwrap();
        assert_eq!(db.list_takes(Some(&sess.id)).unwrap().len(), 1);
        assert_eq!(db.storage_stats().unwrap().unapproved_count, 1);

        db.set_take_approved("take_1", true).unwrap();
        assert_eq!(db.storage_stats().unwrap().approved_count, 1);
        assert_eq!(db.storage_stats().unwrap().unapproved_count, 0);
    }

    #[test]
    fn recovers_uploads_protects_cleanup_and_promotes_llm_default() {
        let db = StudioDb::open_in_memory().unwrap();
        let sess = db.create_session("Cleanup test", "", Some("prov_local_acestep")).unwrap();
        let now = Utc::now().to_rfc3339();
        let mk_take = |id: &str| TakeRecord {
            id: id.to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            title_en: id.to_string(),
            title_cs: id.to_string(),
            prompt: "test".to_string(),
            lyrics: None,
            genre: "cinematic".to_string(),
            mood: "warm".to_string(),
            tags: vec![],
            bpm: 100,
            duration_sec: 10,
            requested_duration_sec: Some(10),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 1,
            provider_id: "prov_local_acestep".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "m1".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some(format!("/tmp/{id}.wav")),
            audio_format: "wav".to_string(),
            file_bytes: 2048,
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

        db.insert_take(&mk_take("t_anchor")).unwrap();
        db.insert_take(&mk_take("t_queued")).unwrap();
        db.insert_take(&mk_take("t_pubcut")).unwrap();
        db.insert_take(&mk_take("t_drop")).unwrap();

        // Pin t_anchor in Style DNA
        db.save_session_style_dna(&sess.id, r#"{"enabled":true,"anchor_take_ids":["t_anchor"]}"#).unwrap();

        // Put t_queued into uploading state with explicit attest_license_grant = false
        db.upsert_upload_queue(&UploadQueueRecord {
            account_id: None,
            id: "uq_1".to_string(),
            take_id: "t_queued".to_string(),
            cut_id: None,
            target_visibility: "project_private".to_string(),
            idempotency_key: "ik_1".to_string(),
            status: "uploading".to_string(),
            error_message: None,
            upload_id: None,
            track_id: None,
            attempts: 1,
            attest_ai_generated: Some(true),
            attest_no_third_party_copyright: Some(true),
            attest_license_grant: Some(false),
            source_sha256: Some("abc".to_string()),
            original_source_sha256: Some("orig_abc".to_string()),
            created_at: now.clone(),
            updated_at: now.clone(),
        }).unwrap();

        // Recover interrupted uploads -> status becomes failed, attestations preserved
        assert_eq!(db.recover_interrupted_uploads().unwrap(), 1);
        let recovered = db.get_upload_queue_by_idempotency("ik_1").unwrap().unwrap();
        assert_eq!(recovered.status, "failed");
        assert_eq!(recovered.attest_license_grant, Some(false));

        // Published cut on t_pubcut
        db.insert_cut(&TakeCutRecord {
            id: "cut_pub".to_string(),
            parent_take_id: "t_pubcut".to_string(),
            label: "Cut".to_string(),
            start_sec: 0.0,
            duration_sec: 5,
            duration_bucket: "short_15".to_string(),
            fade_in_sec: 0.1,
            fade_out_sec: 0.1,
            file_path: "/tmp/cut_pub.wav".to_string(),
            file_bytes: 512,
            sha256: "deadbeef".to_string(),
            peaks_hex: String::new(),
            published_track_id: Some("trk_cloud".to_string()),
            review_status: Some("approved".to_string()),
            published_visibility: Some("social_library".to_string()),
            review_note: None,
            reviewed_at: None,
            verified_at: None,
            verified_account_id: None,
            deleted_at: None,
            created_at: now.clone(),
        }).unwrap();

        // Stats must include cut bytes and count only t_drop as unapproved cleanup candidate
        let stats = db.storage_stats().unwrap();
        assert_eq!(stats.total_bytes, 4 * 2048 + 512);
        assert_eq!(stats.unapproved_count, 1);

        let (removed, paths, _) = db.cleanup_unapproved_takes().unwrap();
        assert_eq!(removed, 1);
        assert!(paths.is_empty());
        assert!(db.get_take("t_anchor").unwrap().is_some());
        assert!(db.get_take("t_queued").unwrap().is_some());
        assert!(db.get_take("t_pubcut").unwrap().is_some());
        let trashed_drop = db.get_take("t_drop").unwrap().unwrap();
        assert!(trashed_drop.deleted_at.is_some());
        assert!(db.list_takes(Some(&sess.id)).unwrap().iter().all(|t| t.id != "t_drop"));
        let trash = db.list_trash().unwrap();
        assert_eq!(trash.takes.len(), 1);
        assert_eq!(trash.takes[0].id, "t_drop");

        // Delete session cleans upload_queue rows for that session
        db.delete_session(&sess.id).unwrap();
        assert!(db.list_upload_queue().unwrap().is_empty());

        // Delete default LLM promotes remaining LLM to default
        db.save_llm(&LlmConfigRecord {
            id: "llm_second".to_string(),
            kind: "lm_studio".to_string(),
            name: "LM Studio".to_string(),
            enabled: true,
            is_default: false,
            base_url: Some("http://127.0.0.1:1234".to_string()),
            model_id: Some("local".to_string()),
            allowed_host: Some("127.0.0.1".to_string()),
            created_at: now.clone(),
            updated_at: now,
        }).unwrap();
        db.delete_llm("llm_ollama_local").unwrap();
        let llms = db.list_llms().unwrap();
        assert_eq!(llms.len(), 1);
        assert!(llms[0].is_default);
    }

    #[test]
    fn migrates_legacy_private_provider_origins_and_cleans_cut_queue() {
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        let sess = db.create_session("Legacy", "", Some("prov_local_acestep")).unwrap();

        db.save_provider(&ProviderConfigRecord {
            id: "prov_priv_imp".to_string(),
            kind: ProviderKind::LocalAcestep,
            name: "Imported private".to_string(),
            enabled: true,
            is_default: false,
            base_url: Some("http://127.0.0.1:8000".to_string()),
            model_id: Some("ace-step".to_string()),
            endpoint_id: None,
            distribution_rights: "private_library_only".to_string(),
            allowed_host: Some("127.0.0.1".to_string()),
            config_json: "{}".to_string(),
            capabilities: default_capabilities(&ProviderKind::LocalAcestep),
            created_at: now.clone(),
            updated_at: now.clone(),
        }).unwrap();

        let mk = |id: &str, parent: Option<&str>, prov: &str| TakeRecord {
            id: id.to_string(),
            session_id: sess.id.clone(),
            parent_take_id: parent.map(String::from),
            title_en: id.to_string(),
            title_cs: id.to_string(),
            prompt: "p".to_string(),
            lyrics: None,
            genre: "cinematic".to_string(),
            mood: "warm".to_string(),
            tags: vec![],
            bpm: 100,
            duration_sec: 10,
            requested_duration_sec: Some(10),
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
            file_path: Some(format!("/tmp/{id}.wav")),
            audio_format: "wav".to_string(),
            file_bytes: 1024,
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

        db.insert_take(&mk("legacy_parent", None, "prov_priv_imp")).unwrap();
        db.insert_take(&mk("legacy_child", Some("legacy_parent"), "prov_local_acestep")).unwrap();

        let changed = db.migrate_legacy_private_origins().unwrap();
        assert_eq!(changed, 2);
        assert!(db.get_take("legacy_parent").unwrap().unwrap().provider_origin.starts_with("private:"));
        assert!(db.get_take("legacy_child").unwrap().unwrap().provider_origin.starts_with("private:"));

        // delete_cut cleans upload_queue rows for that cut_id
        db.insert_cut(&TakeCutRecord {
            id: "cut_q".to_string(),
            parent_take_id: "legacy_parent".to_string(),
            label: "Cut".to_string(),
            start_sec: 0.0,
            duration_sec: 5,
            duration_bucket: "short_15".to_string(),
            fade_in_sec: 0.1,
            fade_out_sec: 0.1,
            file_path: "/tmp/cut_q.wav".to_string(),
            file_bytes: 256,
            sha256: "aa".to_string(),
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
        db.upsert_upload_queue(&UploadQueueRecord {
            account_id: None,
            id: "uq_cut".to_string(),
            take_id: "legacy_parent".to_string(),
            cut_id: Some("cut_q".to_string()),
            target_visibility: "project_private".to_string(),
            idempotency_key: "ik_cut".to_string(),
            status: "failed".to_string(),
            error_message: Some("err".to_string()),
            upload_id: None,
            track_id: None,
            attempts: 1,
            attest_ai_generated: Some(true),
            attest_no_third_party_copyright: Some(true),
            attest_license_grant: Some(false),
            source_sha256: Some("aa".to_string()),
            original_source_sha256: Some("aa".to_string()),
            created_at: now.clone(),
            updated_at: now,
        }).unwrap();
        db.delete_cut("cut_q").unwrap();
        assert!(db.list_upload_queue().unwrap().is_empty());
    }

    #[test]
    fn list_published_track_ids_collects_unique_take_and_cut_ids() {
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        let sess = db.create_session("Ids", "", Some("prov_local_acestep")).unwrap();
        let mk_take = |id: &str, tid: Option<&str>| TakeRecord {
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
            sha256: None,
            peaks_hex: None,
            qa_json: None,
            approved: false,
            published_track_id: tid.map(String::from),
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
        db.insert_take(&mk_take("t1", Some("trk_old_101"))).unwrap();
        db.insert_take(&mk_take("t2", Some(""))).unwrap();
        db.insert_take(&mk_take("t3", None)).unwrap();
        db.insert_cut(&TakeCutRecord {
            id: "c1".to_string(),
            parent_take_id: "t1".to_string(),
            label: "Cut".to_string(),
            start_sec: 0.0,
            duration_sec: 15,
            duration_bucket: "short_15".to_string(),
            fade_in_sec: 0.1,
            fade_out_sec: 0.1,
            file_path: "/tmp/c1.wav".to_string(),
            file_bytes: 10,
            sha256: "aa".to_string(),
            peaks_hex: String::new(),
            published_track_id: Some("trk_old_102".to_string()),
            review_status: Some("pending_review".to_string()),
            published_visibility: Some("project_private".to_string()),
            review_note: None,
            reviewed_at: None,
            verified_at: None,
            verified_account_id: None,
            deleted_at: None,
            created_at: now.clone(),
        }).unwrap();
        db.insert_cut(&TakeCutRecord {
            id: "c2".to_string(),
            parent_take_id: "t1".to_string(),
            label: "Cut dup".to_string(),
            start_sec: 0.0,
            duration_sec: 15,
            duration_bucket: "short_15".to_string(),
            fade_in_sec: 0.1,
            fade_out_sec: 0.1,
            file_path: "/tmp/c2.wav".to_string(),
            file_bytes: 10,
            sha256: "bb".to_string(),
            peaks_hex: String::new(),
            published_track_id: Some("trk_old_101".to_string()),
            review_status: Some("pending_review".to_string()),
            published_visibility: Some("project_private".to_string()),
            review_note: None,
            reviewed_at: None,
            verified_at: None,
            verified_account_id: None,
            deleted_at: None,
            created_at: now,
        }).unwrap();

        let mut ids = db.list_published_track_ids().unwrap();
        ids.sort();
        assert_eq!(ids, vec!["trk_old_101".to_string(), "trk_old_102".to_string()]);
    }

    #[test]
    fn trash_restore_parent_chain_empty_protects_shared_files_and_emits_status_changes() {
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        let sess = db.create_session("Trash test", "", Some("prov_local_acestep")).unwrap();
        let mk_take = |id: &str, fp: &str, tid: Option<&str>| TakeRecord {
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
            file_path: Some(fp.to_string()),
            audio_format: "wav".to_string(),
            file_bytes: 100,
            sha256: None,
            peaks_hex: None,
            qa_json: None,
            approved: false,
            published_track_id: tid.map(String::from),
            review_status: tid.map(|_| "pending_review".to_string()),
            published_visibility: tid.map(|_| "project_private".to_string()),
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

        db.insert_take(&mk_take("t_keep", "/tmp/shared.wav", Some("trk_sync_1"))).unwrap();
        db.insert_take(&mk_take("t_trash", "/tmp/shared.wav", None)).unwrap();
        db.insert_cut(&TakeCutRecord {
            id: "c_trash".to_string(),
            parent_take_id: "t_trash".to_string(),
            label: "Cut".to_string(),
            start_sec: 0.0,
            duration_sec: 5,
            duration_bucket: "short_15".to_string(),
            fade_in_sec: 0.1,
            fade_out_sec: 0.1,
            file_path: "/tmp/unique_cut.wav".to_string(),
            file_bytes: 50,
            sha256: "aa".to_string(),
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

        // Impact preview
        let impact = db.preview_delete_impact("take", "t_trash").unwrap();
        assert_eq!(impact.cut_count, 1);
        assert_eq!(impact.total_bytes, 150);

        // Status change detection + review_note persistence
        let items = vec![serde_json::json!({
            "id": "trk_sync_1",
            "review_status": "rejected",
            "visibility": "project_private",
            "review_note": "Too much clipping",
            "reviewed_at": now,
            "rights_status": "active"
        })];
        let changes = db
            .sync_published_statuses_from_server_items_with_account(&items, Some(&now), Some("usr_1"))
            .unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].new_status, "rejected");
        assert_eq!(changes[0].review_note.as_deref(), Some("Too much clipping"));
        // Repeat sync -> 0 new transitions (no notification spam)
        let changes2 = db
            .sync_published_statuses_from_server_items_with_account(&items, Some(&now), Some("usr_1"))
            .unwrap();
        assert!(changes2.is_empty());

        // Trash session -> hidden from active lists, visible in trash
        let before_trash = db.list_sessions().unwrap().len();
        db.trash_session(&sess.id).unwrap();
        assert_eq!(db.list_sessions().unwrap().len(), before_trash - 1);
        assert!(!db.list_sessions().unwrap().iter().any(|s| s.id == sess.id));
        assert_eq!(db.list_trash().unwrap().sessions.len(), 1);

        // Restoring cut restores parent take & session too
        db.restore_cut("c_trash").unwrap();
        assert_eq!(db.list_sessions().unwrap().len(), before_trash);
        assert!(db.list_sessions().unwrap().iter().any(|s| s.id == sess.id));
        assert_eq!(db.list_takes(Some(&sess.id)).unwrap().len(), 1);

        // Re-trash only t_trash, restore t_keep already active, then empty trash
        db.restore_take("t_keep").unwrap();
        db.trash_take("t_trash").unwrap();
        let (_cnt, safe_paths, _stage, _stems) = db.empty_trash().unwrap();
        // /tmp/shared.wav MUST NOT be deleted because t_keep still references it
        assert!(!safe_paths.contains(&"/tmp/shared.wav".to_string()));
        assert!(safe_paths.contains(&"/tmp/unique_cut.wav".to_string()));
    }

    #[test]
    fn generation_queue_recovery_marks_paid_unknown_and_local_failed() {
        let dir = std::env::temp_dir().join(format!("ls_gqueue_rec_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("studio.db");
        let now = Utc::now().to_rfc3339();
        {
            let db = StudioDb::open(&db_path).unwrap();
            let mk_job = |id: &str, billing: &str, unit: &str, status: &str| GenerationJobRecord {
                id: id.to_string(),
                batch_id: "bat_1".to_string(),
                session_id: "sess_welcome".to_string(),
                parent_take_id: None,
                revision_of_track_id: None,
                provider_id: "prov_1".to_string(),
                provider_kind: "LocaliosoundCloud".to_string(),
                billing_mode: billing.to_string(),
                model_revision: None,
                prompt: "p".to_string(),
                payload_json: "{}".to_string(),
                seed: 10,
                variant_index: 1,
                variant_total: 2,
                idempotency_key: format!("ik_{id}"),
                estimated_cost_amount: if unit == "unknown" { None } else { Some(1.0) },
                estimated_cost_unit: unit.to_string(),
                estimated_cost_source: "test".to_string(),
                estimated_at: now.clone(),
                status: status.to_string(),
                progress_pct: 50,
                error_message: None,
                external_job_id: None,
                result_take_id: None,
                started_at: Some(now.clone()),
                finished_at: None,
                duration_ms: None,
                created_at: now.clone(),
                updated_at: now.clone(),
            };
            db.insert_generation_job(&mk_job("j_paid", "localiosound_credits", "credits", "running")).unwrap();
            db.insert_generation_job(&mk_job("j_byok", "byok_cloud", "unknown", "running")).unwrap();
            db.insert_generation_job(&mk_job("j_loc", "local_free", "local_free", "running")).unwrap();
            db.insert_generation_job(&mk_job("j_q", "local_free", "local_free", "queued")).unwrap();
            db.conn.execute(
                "INSERT INTO upload_queue (id, take_id, target_visibility, idempotency_key, status, created_at, updated_at)
                 VALUES ('uq', 't', 'project_private', 'key', 'uploading', ?1, ?1)",
                params![now],
            ).unwrap();
            let mcp = StudioDb::open_for_mcp(&db_path).unwrap();
            let second = StudioDb::open(&db_path).unwrap();
            assert!(!mcp.recovered_queues && !second.recovered_queues);
            assert_eq!(mcp.get_generation_job("j_paid").unwrap().unwrap().status, "running");
            assert_eq!(second.list_upload_queue().unwrap()[0].status, "uploading");
            drop(db);
            // The first GUI closing cannot invalidate the second one's lease.
            let third = StudioDb::open(&db_path).unwrap();
            assert!(!third.recovered_queues);
            assert_eq!(third.get_generation_job("j_loc").unwrap().unwrap().status, "running");
        }
        let mcp = StudioDb::open_for_mcp(&db_path).unwrap();
        assert_eq!(mcp.get_generation_job("j_paid").unwrap().unwrap().status, "running");
        // Only a new GUI recovers orphaned work. Idle MCP never blocks recovery.
        let db = StudioDb::open(&db_path).unwrap();
        assert!(db.recovered_queues);
        assert_eq!(db.list_upload_queue().unwrap()[0].status, "failed");
        assert_eq!(db.get_generation_job("j_paid").unwrap().unwrap().status, "unknown_outcome");
        assert_eq!(db.get_generation_job("j_byok").unwrap().unwrap().status, "unknown_outcome");
        assert_eq!(db.get_generation_job("j_loc").unwrap().unwrap().status, "failed");
        assert_eq!(db.get_generation_job("j_q").unwrap().unwrap().status, "queued");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn direct_render_lease_blocks_project_removal_across_connections() {
        let dir = std::env::temp_dir().join(format!("ls_session_lease_{}", Uuid::new_v4()));
        let path = dir.join("studio.db");
        let db = StudioDb::open(&path).unwrap();
        let mcp = StudioDb::open_for_mcp(&path).unwrap();
        let project = db.create_session("Rendering", "", None).unwrap();
        let lease = mcp.active_session_lease(&project.id).unwrap();
        assert!(db.trash_session(&project.id).is_err());
        assert!(db.delete_session(&project.id).is_err());
        drop(lease);
        db.trash_session(&project.id).unwrap();
        assert!(mcp.active_session_lease(&project.id).is_err());
        db.empty_trash().unwrap();
        assert!(mcp.active_session_lease(&project.id).is_err());
        drop((mcp, db));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn generation_queue_partial_failure_and_single_retry() {
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        for i in 1..=4 {
            let job = GenerationJobRecord {
                id: format!("j_{i}"),
                batch_id: "bat_4".to_string(),
                session_id: "sess_welcome".to_string(),
                parent_take_id: None,
                revision_of_track_id: None,
                provider_id: "prov_local_acestep".to_string(),
                provider_kind: "LocalAcestep".to_string(),
                billing_mode: "local_free".to_string(),
                model_revision: None,
                prompt: "test".to_string(),
                payload_json: "{}".to_string(),
                seed: 100 + i,
                variant_index: i as i32,
                variant_total: 4,
                idempotency_key: format!("ik_b_{i}"),
                estimated_cost_amount: Some(0.0),
                estimated_cost_unit: "local_free".to_string(),
                estimated_cost_source: "local_runtime".to_string(),
                estimated_at: now.clone(),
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
            db.insert_generation_job(&job).unwrap();
        }
        for i in 1..=3 {
            db.update_generation_job_completed(&format!("j_{i}"), &format!("t_{i}"), None, 1000 * i).unwrap();
        }
        db.update_generation_job_failed("j_4", "failed", "timeout").unwrap();
        assert_eq!(db.get_generation_job("j_1").unwrap().unwrap().status, "completed");
        assert_eq!(db.get_generation_job("j_4").unwrap().unwrap().status, "failed");

        db.reset_generation_job_for_retry("j_4", "ik_b_4_retry").unwrap();
        let j4 = db.get_generation_job("j_4").unwrap().unwrap();
        assert_eq!(j4.status, "queued");
        assert_eq!(j4.idempotency_key, "ik_b_4_retry");
        // Siblings stay untouched
        assert_eq!(db.get_generation_job("j_2").unwrap().unwrap().status, "completed");
    }

    #[test]
    fn take_annotations_collections_saved_filters_duplicates_and_analytics() {
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        let sess = db.create_session("Smart Lib", "", Some("prov_local_acestep")).unwrap();
        let mk = |id: &str, sha: &str, rev: Option<&str>, approved: bool, dur: i32| TakeRecord {
            id: id.to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            title_en: id.to_string(),
            title_cs: id.to_string(),
            prompt: "p".to_string(),
            lyrics: None,
            genre: "cinematic".to_string(),
            mood: "warm".to_string(),
            tags: vec!["base".to_string()],
            bpm: 120,
            duration_sec: dur,
            requested_duration_sec: Some(dur),
            duration_bucket: "short_30".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 1,
            provider_id: "prov_local_acestep".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "m1".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some(format!("/tmp/{id}.wav")),
            audio_format: "wav".to_string(),
            file_bytes: 500,
            sha256: Some(sha.to_string()),
            peaks_hex: None,
            qa_json: None,
            approved,
            published_track_id: rev.map(|_| format!("trk_{id}")),
            review_status: rev.map(String::from),
            published_visibility: rev
                .filter(|&r| r == "approved")
                .map(|_| "social_library".to_string()),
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
        db.insert_take(&mk("a1", "dup_sha", Some("approved"), true, 30)).unwrap();
        db.insert_take(&mk("a2", "dup_sha", Some("rejected"), false, 20)).unwrap();
        db.insert_take(&mk("a3", "uniq_sha", Some("revoked"), false, 15)).unwrap();

        // Annotations validation
        assert!(db.update_take_annotations("a1", Some("Main"), Some("Note"), Some(6), None).is_err());
        assert!(db.update_take_annotations("a1", Some("Main"), Some("Note"), Some(5), Some("neon")).is_err());
        db.update_take_annotations("a1", Some("Chorus A"), Some("Great hook"), Some(5), Some("green")).unwrap();
        let a1 = db.get_take("a1").unwrap().unwrap();
        assert_eq!(a1.branch_name.as_deref(), Some("Chorus A"));
        assert_eq!(a1.rating, Some(5));
        assert_eq!(a1.color_label.as_deref(), Some("green"));

        // Collections
        let col = db.create_collection("YouTube Intro", "#FF5A36").unwrap();
        db.toggle_take_collection(&col.id, "a1", true).unwrap();
        db.toggle_take_collection(&col.id, "a2", true).unwrap();
        db.toggle_take_collection(&col.id, "a2", false).unwrap();
        let cols = db.list_collections().unwrap();
        assert_eq!(cols[0].take_ids, vec!["a1".to_string()]);

        // Saved filters
        let sf = db.save_filter("15-30s VO", r#"{"bucket":"short_30","voSafe":true}"#).unwrap();
        assert_eq!(db.list_saved_filters().unwrap().len(), 1);
        db.delete_saved_filter(&sf.id).unwrap();
        assert!(db.list_saved_filters().unwrap().is_empty());

        // Bulk tags
        let cnt = db.bulk_update_take_tags(&["a1".into(), "a2".into()], &["trailer".into()], &["base".into()]).unwrap();
        assert_eq!(cnt, 2);
        assert_eq!(db.get_take("a1").unwrap().unwrap().tags, vec!["trailer".to_string()]);

        // Duplicate detection
        let dups = db.find_duplicate_takes().unwrap();
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].sha256, "dup_sha");
        assert_eq!(dups[0].take_ids.len(), 2);

        // Analytics + separated cost buckets
        let mk_job = |id: &str, unit: &str, amt: Option<f64>, status: &str, ms: Option<i64>| GenerationJobRecord {
            id: id.to_string(),
            batch_id: "b".to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            revision_of_track_id: None,
            provider_id: "p1".to_string(),
            provider_kind: "Test".to_string(),
            billing_mode: unit.to_string(),
            model_revision: None,
            prompt: "p".to_string(),
            payload_json: "{}".to_string(),
            seed: 1,
            variant_index: 1,
            variant_total: 1,
            idempotency_key: format!("ik_{id}"),
            estimated_cost_amount: amt,
            estimated_cost_unit: unit.to_string(),
            estimated_cost_source: "test".to_string(),
            estimated_at: now.clone(),
            status: status.to_string(),
            progress_pct: 100,
            error_message: None,
            external_job_id: None,
            result_take_id: None,
            started_at: None,
            finished_at: None,
            duration_ms: ms,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        db.insert_generation_job(&mk_job("aj1", "local_free", Some(0.0), "completed", Some(2000))).unwrap();
        db.insert_generation_job(&mk_job("aj2", "credits", Some(1.0), "completed", Some(4000))).unwrap();
        db.insert_generation_job(&mk_job("aj3", "unknown", None, "failed", None)).unwrap();

        let stats = db.get_production_analytics(Some(30), Some(&sess.id)).unwrap();
        assert_eq!(stats.total_takes, 3);
        assert_eq!(stats.kept_takes, 1);
        assert_eq!(stats.curator_approved, 1);
        assert_eq!(stats.curator_rejected, 1);
        assert_eq!(stats.curator_revoked, 1);
        assert_eq!(stats.median_generation_ms, Some(3000));
        assert_eq!(stats.local_free_jobs, 1);
        assert_eq!(stats.localiosound_credit_jobs, 1);
        assert!((stats.estimated_localiosound_credits - 1.0).abs() < 0.001);
        assert_eq!(stats.external_unknown_jobs, 1);
    }

    #[test]
    fn prompt_templates_crud_and_analysis_persistence() {
        let db = StudioDb::open_in_memory().unwrap();
        let tpl = PromptTemplateRecord {
            id: String::new(),
            name: "Podcast Bed".to_string(),
            category: "video".to_string(),
            prompt: "warm muted guitar loop".to_string(),
            negative_prompt: Some("loud drums".to_string()),
            genre: "ambient".to_string(),
            mood: "calm".to_string(),
            bpm: 95,
            duration_sec: 30,
            sections_json: None,
            voice: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            notes: Some("Works under voiceover".to_string()),
            created_at: String::new(),
        };
        let saved = db.save_prompt_template(&tpl).unwrap();
        assert!(!saved.id.is_empty());
        assert_eq!(db.list_prompt_templates().unwrap().len(), 1);
        db.delete_prompt_template(&saved.id).unwrap();
        assert!(db.list_prompt_templates().unwrap().is_empty());

        db.save_take_analysis("t1", r#"{"method":"local_dsp_v1"}"#).unwrap();
        assert_eq!(
            db.get_take_analysis("t1").unwrap().as_deref(),
            Some(r#"{"method":"local_dsp_v1"}"#)
        );
    }

    #[test]
    fn trash_restore_preserves_previously_trashed_take_and_analytics_excludes_private_approved() {
        let db = StudioDb::open_in_memory().unwrap();
        let sess = db.create_session("Trash Test", "", None).unwrap();
        let now = Utc::now().to_rfc3339();
        let mk = |id: &str, vis: Option<&str>, rev: Option<&str>| TakeRecord {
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
            duration_sec: 10,
            requested_duration_sec: Some(10),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 1,
            provider_id: "prov_local_acestep".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "m".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some(format!("/tmp/{id}.wav")),
            audio_format: "wav".to_string(),
            file_bytes: 100,
            sha256: Some(id.to_string()),
            peaks_hex: None,
            qa_json: None,
            approved: false,
            published_track_id: vis.map(|_| format!("trk_{id}")),
            review_status: rev.map(String::from),
            published_visibility: vis.map(String::from),
            review_note: None,
            reviewed_at: None,
            verified_at: None,
            verified_account_id: None,
            deleted_at: None,
            style_match_json: None,
            take_role: "main".to_string(),
            branch_name: Some("main".to_string()),
            user_notes: Some("note".to_string()),
            rating: Some(4),
            color_label: Some("amber".to_string()),
            revision_of_track_id: None,
            original_file_path: None,
            mix_sources: vec![],
            source_origin_kind: "generated".to_string(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        db.insert_take(&mk("t_old_trash", Some("project_private"), Some("approved"))).unwrap();
        db.insert_take(&mk("t_active", Some("social_library"), Some("approved"))).unwrap();

        // Private approved must NOT count as curator_approved
        let an = db.get_production_analytics(Some(30), Some(&sess.id)).unwrap();
        assert_eq!(an.curator_approved, 1);

        // Trash t_old_trash BEFORE trashing session (ensure distinct RFC3339 timestamp)
        db.trash_take("t_old_trash").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(db.list_trash().unwrap().takes.len(), 1);
        assert_eq!(db.list_trash().unwrap().takes[0].branch_name.as_deref(), Some("main"));

        db.trash_session(&sess.id).unwrap();
        db.restore_session(&sess.id).unwrap();

        // t_active returns; t_old_trash MUST stay in Trash!
        let active_ids: Vec<String> = db.list_takes(Some(&sess.id)).unwrap().into_iter().map(|t| t.id).collect();
        assert_eq!(active_ids, vec!["t_active".to_string()]);
        let trash_after = db.list_trash().unwrap();
        assert_eq!(trash_after.takes.len(), 1);
        assert_eq!(trash_after.takes[0].id, "t_old_trash");
    }

    #[test]
    fn empty_trash_cleans_unreferenced_original_file_and_state_rows() {
        let db = StudioDb::open_in_memory().unwrap();
        let sess = db.create_session("Orig Clean", "", None).unwrap();
        let now = Utc::now().to_rfc3339();
        let t1 = TakeRecord {
            id: "t_orig_del".to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            title_en: "t1".to_string(),
            title_cs: "t1".to_string(),
            prompt: "p".to_string(),
            lyrics: None,
            genre: "jazz".to_string(),
            mood: "warm".to_string(),
            tags: vec![],
            bpm: 100,
            duration_sec: 10,
            requested_duration_sec: Some(10),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 1,
            provider_id: "import".to_string(),
            provider_origin: "import:local".to_string(),
            model_revision: "import".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some("/tmp/t_orig_del.wav".to_string()),
            audio_format: "wav".to_string(),
            file_bytes: 10,
            sha256: Some("s1".to_string()),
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
            original_file_path: Some("/tmp/unique_orig.flac".to_string()),
            mix_sources: vec![],
            source_origin_kind: "imported".to_string(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        db.insert_take(&t1).unwrap();
        let mut t2 = t1.clone();
        t2.id = "t_orig_shared".to_string();
        t2.file_path = Some("/tmp/t_shared.wav".to_string());
        t2.original_file_path = Some("/tmp/shared_orig.flac".to_string());
        db.insert_take(&t2).unwrap();
        let mut t3 = t2.clone();
        t3.id = "t_orig_keep".to_string();
        t3.file_path = Some("/tmp/t_keep.wav".to_string());
        db.insert_take(&t3).unwrap();

        db.save_take_edit_state("t_orig_del", r#"{"a":1}"#).unwrap();
        db.save_take_analysis("t_orig_del", r#"{"b":2}"#).unwrap();
        db.save_mixer_state(&sess.id, Some("t_orig_del"), r#"{"c":3}"#).unwrap();

        db.trash_take("t_orig_del").unwrap();
        db.trash_take("t_orig_shared").unwrap();

        let (_cnt, safe_paths, _, _) = db.empty_trash().unwrap();
        assert!(safe_paths.contains(&"/tmp/unique_orig.flac".to_string()));
        assert!(safe_paths.contains(&"/tmp/t_orig_del.wav".to_string()));
        assert!(
            !safe_paths.contains(&"/tmp/shared_orig.flac".to_string()),
            "Shared original must stay protected while active take references it"
        );
        assert!(db.get_take_edit_state("t_orig_del").unwrap().is_none());
        assert!(db.get_take_analysis("t_orig_del").unwrap().is_none());
        assert!(db.get_mixer_state(&sess.id, Some("t_orig_del")).unwrap().is_none());
    }

    #[test]
    fn empty_trash_protects_files_referenced_by_other_session_video_timeline() {
        let db = StudioDb::open_in_memory().unwrap();
        let sess_a = db.create_session("A", "", None).unwrap();
        let sess_b = db.create_session("B", "", None).unwrap();
        let now = Utc::now().to_rfc3339();
        let shared_path = "/tmp/sess_a_clip_used_by_b.wav";
        db.insert_take(&TakeRecord {
            id: "t_a".to_string(),
            session_id: sess_a.id.clone(),
            parent_take_id: None,
            title_en: "A".to_string(),
            title_cs: "A".to_string(),
            prompt: "p".to_string(),
            lyrics: None,
            genre: "jazz".to_string(),
            mood: "warm".to_string(),
            tags: vec![],
            bpm: 100,
            duration_sec: 10,
            requested_duration_sec: Some(10),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 1,
            provider_id: "p".to_string(),
            provider_origin: "local:acestep".to_string(),
            model_revision: "m".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some(shared_path.to_string()),
            audio_format: "wav".to_string(),
            file_bytes: 10,
            sha256: Some("s".to_string()),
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
        }).unwrap();

        let vt = serde_json::json!({
            "video_path": "",
            "clips": [{ "id": "c1", "take_id": "t_a", "file_path": shared_path }]
        })
        .to_string();
        db.save_video_timeline(&sess_b.id, &vt).unwrap();

        let impact = db.preview_delete_impact("session", &sess_a.id).unwrap();
        assert_eq!(impact.derived_take_count, 1);

        db.trash_session(&sess_a.id).unwrap();
        let (_cnt, safe_paths, _, _) = db.empty_trash().unwrap();
        assert!(
            !safe_paths.contains(&shared_path.to_string()),
            "File referenced by active session B timeline must NOT be deleted when emptying A"
        );
    }

    #[test]
    fn sync_published_statuses_batch_is_atomic_on_sqlite_error() {
        let db = StudioDb::open_in_memory().unwrap();
        let sess = db.create_session("Atomic Sync", "", None).unwrap();
        let now = Utc::now().to_rfc3339();
        for i in 1..=5 {
            db.insert_take(&TakeRecord {
                id: format!("ts_{i}"),
                session_id: sess.id.clone(),
                parent_take_id: None,
                title_en: format!("T{i}"),
                title_cs: format!("T{i}"),
                prompt: "p".to_string(),
                lyrics: None,
                genre: "jazz".to_string(),
                mood: "warm".to_string(),
                tags: vec![],
                bpm: 100,
                duration_sec: 10,
                requested_duration_sec: Some(10),
                duration_bucket: "short_15".to_string(),
                vocal_mode: "instrumental".to_string(),
                vocal_language: "en".to_string(),
                voiceover_safe: true,
                seed: i,
                provider_id: "p".to_string(),
                provider_origin: "local:acestep".to_string(),
                model_revision: "m".to_string(),
                status: "ready".to_string(),
                progress_pct: 100,
                phase: "ready".to_string(),
                error_message: None,
                external_job_id: None,
                file_path: Some(format!("/tmp/ts_{i}.wav")),
                audio_format: "wav".to_string(),
                file_bytes: 10,
                sha256: Some(format!("s{i}")),
                peaks_hex: None,
                qa_json: None,
                approved: false,
                published_track_id: Some(format!("trk_{i}")),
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
        }

        // Reject update of trk_3 to simulate mid-batch SQLite failure
        db.conn
            .execute_batch(
                "CREATE TRIGGER fail_trk_3 BEFORE UPDATE ON takes
                 WHEN NEW.published_track_id = 'trk_3'
                 BEGIN SELECT RAISE(ABORT, 'simulated sqlite failure'); END;",
            )
            .unwrap();

        let items: Vec<serde_json::Value> = (1..=5)
            .map(|i| {
                serde_json::json!({
                    "id": format!("trk_{i}"),
                    "review_status": "approved",
                    "visibility": "social_library",
                    "rights_status": "active",
                })
            })
            .collect();

        let err = db
            .sync_published_statuses_from_server_items_with_account(&items, Some(&now), Some("usr_1"))
            .unwrap_err();
        assert!(err.contains("simulated sqlite failure"));

        // Batch MUST be rolled back atomically: trk_1 and trk_2 are still pending_review!
        assert_eq!(db.get_take("ts_1").unwrap().unwrap().review_status.as_deref(), Some("pending_review"));
        assert_eq!(db.get_take("ts_2").unwrap().unwrap().review_status.as_deref(), Some("pending_review"));

        // After clearing trigger, retry emits ALL 5 StatusChangeEvents (0 lost)
        db.conn.execute_batch("DROP TRIGGER fail_trk_3;").unwrap();
        let changes = db
            .sync_published_statuses_from_server_items_with_account(&items, Some(&now), Some("usr_1"))
            .unwrap();
        assert_eq!(changes.len(), 5);
    }

    #[test]
    fn generation_job_running_cannot_reenter_and_retry_checks_state() {
        let db = StudioDb::open_in_memory().unwrap();
        let sess = db.create_session("Gen State", "", None).unwrap();
        let now = Utc::now().to_rfc3339();
        db.insert_generation_job(&GenerationJobRecord {
            id: "gj_sm".to_string(),
            batch_id: "b".to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            revision_of_track_id: None,
            provider_id: "p".to_string(),
            provider_kind: "Test".to_string(),
            billing_mode: "credits".to_string(),
            model_revision: None,
            prompt: "p".to_string(),
            payload_json: "{}".to_string(),
            seed: 1,
            variant_index: 1,
            variant_total: 1,
            idempotency_key: "orig_idem_key".to_string(),
            estimated_cost_amount: Some(1.0),
            estimated_cost_unit: "credits".to_string(),
            estimated_cost_source: "test".to_string(),
            estimated_at: now.clone(),
            status: "queued".to_string(),
            progress_pct: 0,
            error_message: None,
            external_job_id: None,
            result_take_id: None,
            started_at: None,
            finished_at: None,
            duration_ms: None,
            created_at: now.clone(),
            updated_at: now,
        }).unwrap();

        assert!(db.update_generation_job_running("gj_sm").unwrap());
        assert!(!db.update_generation_job_running("gj_sm").unwrap());
        assert!(!db.reset_generation_job_for_retry("gj_sm", "bad_key").unwrap());
        assert!(db.trash_session(&sess.id).is_err());
        assert!(db.delete_session(&sess.id).is_err());

        db.update_generation_job_failed("gj_sm", "unknown_outcome", "connection closed").unwrap();
        assert!(db.reset_generation_job_for_retry("gj_sm", "orig_idem_key").unwrap());
        assert_eq!(db.get_generation_job("gj_sm").unwrap().unwrap().idempotency_key, "orig_idem_key");
        let mut job = db.get_generation_job("gj_sm").unwrap().unwrap();
        job.id = "new_job".into();
        db.trash_session(&sess.id).unwrap();
        assert_eq!(db.get_generation_job("gj_sm").unwrap().unwrap().status, "cancelled");
        assert!(!db.update_generation_job_running("gj_sm").unwrap());
        assert!(db.insert_generation_job(&job).is_err());
        db.empty_trash().unwrap();
        assert!(db.get_generation_job("gj_sm").unwrap().is_none());
        assert!(!db.update_generation_job_running("gj_sm").unwrap());
        assert!(db.insert_generation_job(&job).is_err());
    }

    #[test]
    fn list_providers_upgrades_legacy_caps_and_applies_max_duration_override() {
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        let mut legacy_caps = default_capabilities(&ProviderKind::LocalAcestep);
        legacy_caps.max_duration_sec = 240;
        let legacy_caps_json = serde_json::to_string(&legacy_caps).unwrap();

        db.save_provider(&ProviderConfigRecord {
            id: "prov_legacy_ace".into(),
            kind: ProviderKind::LocalAcestep,
            name: "Legacy ACE".into(),
            enabled: true,
            is_default: false,
            base_url: Some("http://127.0.0.1:8000".into()),
            model_id: Some("ace-step".into()),
            endpoint_id: None,
            distribution_rights: "eligible_for_public_library".into(),
            allowed_host: Some("127.0.0.1".into()),
            config_json: "{}".into(),
            capabilities: legacy_caps,
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();
        // Force raw legacy 240s caps into SQLite
        db.conn
            .execute(
                "UPDATE provider_configs SET capabilities_json = ?1 WHERE id = 'prov_legacy_ace'",
                params![legacy_caps_json],
            )
            .unwrap();

        let upgraded = db.get_provider("prov_legacy_ace").unwrap().unwrap();
        assert_eq!(upgraded.capabilities.max_duration_sec, 600);

        // Save Google Lyria 4 with custom max duration override
        let lyria_caps = default_capabilities(&ProviderKind::GoogleLyria);
        db.save_provider(&ProviderConfigRecord {
            id: "prov_lyria4".into(),
            kind: ProviderKind::GoogleLyria,
            name: "Lyria 4".into(),
            enabled: true,
            is_default: false,
            base_url: Some("https://generativelanguage.googleapis.com".into()),
            model_id: Some("lyria-4".into()),
            endpoint_id: None,
            distribution_rights: "eligible_for_public_library".into(),
            allowed_host: Some("generativelanguage.googleapis.com".into()),
            config_json: r#"{"max_duration_sec": 420}"#.into(),
            capabilities: lyria_caps,
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();
        let lyria = db.get_provider("prov_lyria4").unwrap().unwrap();
        assert_eq!(lyria.capabilities.max_duration_sec, 420);
        assert!(lyria.capabilities.supports_reference_audio);
        assert!(lyria.capabilities.supports_vocals);

        // Cloud must ignore max_duration_sec override and stay fixed [15, 30]
        db.conn
            .execute(
                "UPDATE provider_configs SET config_json = '{\"max_duration_sec\": 900}' WHERE id = 'prov_localiosound_cloud'",
                [],
            )
            .unwrap();
        let cloud = db.get_provider("prov_localiosound_cloud").unwrap().unwrap();
        assert_eq!(cloud.capabilities.duration_mode, "fixed_list");
        assert_eq!(cloud.capabilities.allowed_durations_sec, Some(vec![15, 30]));
        assert_eq!(cloud.capabilities.max_duration_sec, 30);
    }
}
