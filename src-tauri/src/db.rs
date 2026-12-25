use crate::providers::types::{default_capabilities, default_distribution_rights, ProviderCapabilities, ProviderKind};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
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
    pub style_match_json: Option<String>,
    pub take_role: String,
    pub created_at: String,
    pub updated_at: String,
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
    pub take_id: String,
    pub cut_id: Option<String>,
    pub target_visibility: String,
    pub idempotency_key: String,
    pub status: String,
    pub error_message: Option<String>,
    pub upload_id: Option<String>,
    pub track_id: Option<String>,
    pub attempts: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStats {
    pub total_bytes: i64,
    pub take_count: i64,
    pub approved_count: i64,
    pub unapproved_bytes: i64,
    pub unapproved_count: i64,
}

pub struct StudioDb {
    conn: Connection,
}

impl StudioDb {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create app data directory: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Cannot open SQLite DB: {e}"))?;
        let db = Self { conn };
        db.init()?;
        db.seed_defaults()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("Cannot open memory DB: {e}"))?;
        let db = Self { conn };
        db.init()?;
        db.seed_defaults()?;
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
                 );",
            )
            .map_err(|e| format!("Failed to initialize SQLite schema: {e}"))?;
        self.ensure_column("sessions", "style_dna_json", "TEXT")?;
        self.ensure_column("takes", "style_match_json", "TEXT")?;
        self.ensure_column("takes", "take_role", "TEXT NOT NULL DEFAULT 'main'")?;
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
                        COALESCE(SUM(CASE WHEN t.approved = 1 THEN 1 ELSE 0 END), 0) AS approved_count
                 FROM sessions s
                 LEFT JOIN takes t ON t.session_id = s.id
                 WHERE s.archived = 0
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
                        (SELECT COUNT(*) FROM takes t WHERE t.session_id = s.id) AS take_count,
                        (SELECT COUNT(*) FROM takes t WHERE t.session_id = s.id AND t.approved = 1) AS approved_count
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

    pub fn delete_session(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM sessions WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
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
        })
    }

    pub fn list_takes(&self, session_id: Option<&str>) -> Result<Vec<TakeRecord>, String> {
        let sql_all = "SELECT id, session_id, parent_take_id, title_en, title_cs, prompt, lyrics, genre, mood, tags_json,
                              bpm, duration_sec, duration_bucket, vocal_mode, vocal_language, voiceover_safe, seed,
                              provider_id, provider_origin, model_revision, status, progress_pct, phase, error_message,
                              external_job_id, file_path, audio_format, file_bytes, sha256, peaks_hex, qa_json,
                              approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at
                       FROM takes ORDER BY created_at DESC";
        let sql_one = "SELECT id, session_id, parent_take_id, title_en, title_cs, prompt, lyrics, genre, mood, tags_json,
                              bpm, duration_sec, duration_bucket, vocal_mode, vocal_language, voiceover_safe, seed,
                              provider_id, provider_origin, model_revision, status, progress_pct, phase, error_message,
                              external_job_id, file_path, audio_format, file_bytes, sha256, peaks_hex, qa_json,
                              approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at
                       FROM takes WHERE session_id = ?1 ORDER BY created_at ASC";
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
                        approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at
                 FROM takes WHERE id = ?1",
                params![id],
                Self::map_take,
            )
            .optional()
            .map_err(|e| e.to_string())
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
                   approved, published_track_id, review_status, style_match_json, take_role, created_at, updated_at
                 ) VALUES (
                   ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                   ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                   ?18, ?19, ?20, ?21, ?22, ?23, ?24,
                   ?25, ?26, ?27, ?28, ?29, ?30, ?31,
                   ?32, ?33, ?34, ?35, ?36, ?37, ?38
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

    pub fn update_take_metadata(
        &self,
        id: &str,
        title_en: &str,
        title_cs: &str,
        genre: &str,
        mood: &str,
        tags: &[String],
        voiceover_safe: bool,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "UPDATE takes SET title_en = ?2, title_cs = ?3, genre = ?4, mood = ?5, tags_json = ?6,
                 voiceover_safe = ?7, updated_at = ?8 WHERE id = ?1",
                params![id, title_en, title_cs, genre, mood, tags_json, if voiceover_safe { 1 } else { 0 }, now],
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

    pub fn mark_take_published(&self, id: &str, track_id: &str, review_status: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE takes SET published_track_id = ?2, review_status = ?3, updated_at = ?4 WHERE id = ?1",
                params![id, track_id, review_status, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_take(&self, id: &str) -> Result<Option<String>, String> {
        let path: Option<String> = self
            .conn
            .query_row("SELECT file_path FROM takes WHERE id = ?1", params![id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        self.conn
            .execute("DELETE FROM takes WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(path)
    }

    // ---------- Cuts ----------

    pub fn insert_cut(&self, cut: &TakeCutRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO take_cuts (id, parent_take_id, label, start_sec, duration_sec, duration_bucket,
                  fade_in_sec, fade_out_sec, file_path, file_bytes, sha256, peaks_hex, published_track_id, review_status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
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
                    cut.created_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_cuts(&self, parent_take_id: &str) -> Result<Vec<TakeCutRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, parent_take_id, label, start_sec, duration_sec, duration_bucket,
                        fade_in_sec, fade_out_sec, file_path, file_bytes, sha256, peaks_hex,
                        published_track_id, review_status, created_at
                 FROM take_cuts WHERE parent_take_id = ?1 ORDER BY created_at DESC",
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
                        published_track_id, review_status, created_at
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
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn mark_cut_published(&self, id: &str, track_id: &str, review_status: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE take_cuts SET published_track_id = ?2, review_status = ?3 WHERE id = ?1",
                params![id, track_id, review_status],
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
                let caps_raw: String = r.get(11)?;
                let capabilities: ProviderCapabilities = serde_json::from_str(&caps_raw)
                    .unwrap_or_else(|_| default_capabilities(&kind));
                Ok(ProviderConfigRecord {
                    id: r.get(0)?,
                    kind,
                    name: r.get(2)?,
                    enabled: r.get::<_, i64>(3)? != 0,
                    is_default: r.get::<_, i64>(4)? != 0,
                    base_url: r.get(5)?,
                    model_id: r.get(6)?,
                    endpoint_id: r.get(7)?,
                    distribution_rights: r.get(8)?,
                    allowed_host: r.get(9)?,
                    config_json: r.get(10)?,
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
        Ok(())
    }

    // ---------- Upload Queue ----------

    pub fn upsert_upload_queue(&self, item: &UploadQueueRecord) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO upload_queue
                 (id, take_id, cut_id, target_visibility, idempotency_key, status, error_message, upload_id, track_id, attempts, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(idempotency_key) DO UPDATE SET
                   status = excluded.status,
                   error_message = excluded.error_message,
                   upload_id = excluded.upload_id,
                   track_id = excluded.track_id,
                   attempts = excluded.attempts,
                   updated_at = excluded.updated_at",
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
                    item.updated_at
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_upload_queue(&self) -> Result<Vec<UploadQueueRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, take_id, cut_id, target_visibility, idempotency_key, status,
                        error_message, upload_id, track_id, attempts, created_at, updated_at
                 FROM upload_queue ORDER BY updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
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
                })
            })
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

    pub fn storage_stats(&self) -> Result<StorageStats, String> {
        self.conn
            .query_row(
                "SELECT
                   COALESCE(SUM(file_bytes), 0),
                   COUNT(*),
                   COALESCE(SUM(CASE WHEN approved = 1 THEN 1 ELSE 0 END), 0),
                   COALESCE(SUM(CASE WHEN approved = 0 AND published_track_id IS NULL THEN file_bytes ELSE 0 END), 0),
                   COALESCE(SUM(CASE WHEN approved = 0 AND published_track_id IS NULL THEN 1 ELSE 0 END), 0)
                 FROM takes",
                [],
                |r| {
                    Ok(StorageStats {
                        total_bytes: r.get(0)?,
                        take_count: r.get(1)?,
                        approved_count: r.get(2)?,
                        unapproved_bytes: r.get(3)?,
                        unapproved_count: r.get(4)?,
                    })
                },
            )
            .map_err(|e| e.to_string())
    }

    pub fn cleanup_unapproved_takes(&self) -> Result<(usize, Vec<String>), String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, file_path FROM takes WHERE approved = 0 AND published_track_id IS NULL")
            .map_err(|e| e.to_string())?;
        let pairs: Vec<(String, Option<String>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);

        let mut paths = Vec::new();
        for (id, fp) in &pairs {
            self.conn
                .execute("DELETE FROM takes WHERE id = ?1", params![id])
                .map_err(|e| e.to_string())?;
            if let Some(p) = fp {
                paths.push(p.clone());
            }
        }
        Ok((pairs.len(), paths))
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
            style_match_json: None,
            take_role: "main".to_string(),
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
}
