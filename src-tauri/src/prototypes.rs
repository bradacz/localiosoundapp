use crate::backup::read_backup_manifest_only;
use crate::db::{StudioDb, TakeRecord};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalHardwareReport {
    pub os: String,
    pub arch: String,
    pub cpu_cores: usize,
    pub total_ram_mb: Option<u64>,
    pub gpu_summary: String,
    pub recommended_tier: String,
    pub recommended_model: String,
    pub manual_override_allowed: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveDiffItem {
    pub take_title: String,
    pub status: String, // "unchanged" | "only_in_archive" | "only_local" | "conflict_modified"
    pub archive_sha256: Option<String>,
    pub local_sha256: Option<String>,
    pub delta_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveSyncPreview {
    pub archive_path: String,
    pub session_id: String,
    pub unchanged_count: usize,
    pub delta_file_count: usize,
    pub delta_bytes: u64,
    pub conflict_count: usize,
    pub items: Vec<ArchiveDiffItem>,
    pub grants_public_rights: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalioBuzzDraftPreview {
    pub take_id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub bpm: i32,
    pub duration_sec: i32,
    pub audio_filename: String,
    pub output_dir: String,
    pub idempotency_key: String,
    pub auto_publish: bool,
    pub provenance_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalioBuzzDraftResult {
    pub output_dir: String,
    pub manifest_path: String,
    pub audio_path: String,
    pub auto_publish: bool,
}

fn detect_total_ram_mb() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()?;
        let bytes = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>().ok()?;
        Some(bytes / (1024 * 1024))
    }
    #[cfg(target_os = "linux")]
    {
        let text = fs::read_to_string("/proc/meminfo").ok()?;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
                return Some(kb / 1024);
            }
        }
        None
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

fn detect_gpu_summary() -> String {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "Apple Silicon GPU (Metal / MPS)".to_string()
    }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        if let Ok(out) = Command::new("nvidia-smi")
            .args(["--query-gpu=name,memory.total", "--format=csv,noheader"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_string();
                if !s.is_empty() {
                    return s;
                }
            }
        }
        "Unknown / CPU fallback".to_string()
    }
}

pub fn inspect_local_hardware() -> LocalHardwareReport {
    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let total_ram_mb = detect_total_ram_mb();
    let gpu_summary = detect_gpu_summary();

    let (recommended_tier, recommended_model, notes) = if total_ram_mb.unwrap_or(0) >= 24_000 {
        (
            "high",
            "ACE-Step 1.5 XL Turbo (local)",
            "Dostatek paměti pro lokální GPU/MPS běh bez externího účtování.",
        )
    } else if total_ram_mb.unwrap_or(0) >= 12_000 {
        (
            "standard",
            "ACE-Step 1.5 Base / Turbo (quantized)",
            "Vhodné pro střední lokální konfiguraci nebo hybridní cloud.",
        )
    } else {
        (
            "cloud_recommended",
            "Cloud / BYOK endpoint",
            "Detekovaná paměť je nižší nebo neznámá. Ruční konfigurace lokálního modelu zůstává povolena.",
        )
    };

    LocalHardwareReport {
        os,
        arch,
        cpu_cores,
        total_ram_mb,
        gpu_summary,
        recommended_tier: recommended_tier.to_string(),
        recommended_model: recommended_model.to_string(),
        manual_override_allowed: true,
        notes: notes.to_string(),
    }
}

pub fn compare_backup_archive_with_session(
    db: &StudioDb,
    session_id: &str,
    archive_path: &Path,
) -> Result<ArchiveSyncPreview, String> {
    let manifest = read_backup_manifest_only(archive_path)?;
    let local_takes = db.list_takes(Some(session_id))?;

    let mut local_by_title: HashMap<String, &TakeRecord> = HashMap::new();
    for t in &local_takes {
        local_by_title.insert(t.title_cs.trim().to_lowercase(), t);
    }

    let mut arch_seen = std::collections::HashSet::new();
    let mut items = Vec::new();
    let mut unchanged_count = 0usize;
    let mut delta_file_count = 0usize;
    let mut delta_bytes = 0u64;
    let mut conflict_count = 0usize;

    for entry in &manifest.takes {
        let key = entry.record.title_cs.trim().to_lowercase();
        arch_seen.insert(key.clone());
        let arch_sha = entry.record.sha256.clone();
        let entry_bytes = entry.record.file_bytes.max(0) as u64;

        if let Some(local) = local_by_title.get(&key) {
            if local.sha256 == arch_sha && arch_sha.is_some() {
                unchanged_count += 1;
                items.push(ArchiveDiffItem {
                    take_title: entry.record.title_cs.clone(),
                    status: "unchanged".to_string(),
                    archive_sha256: arch_sha,
                    local_sha256: local.sha256.clone(),
                    delta_bytes: 0,
                });
            } else {
                conflict_count += 1;
                delta_file_count += 1;
                delta_bytes += entry_bytes;
                items.push(ArchiveDiffItem {
                    take_title: entry.record.title_cs.clone(),
                    status: "conflict_modified".to_string(),
                    archive_sha256: arch_sha,
                    local_sha256: local.sha256.clone(),
                    delta_bytes: entry_bytes,
                });
            }
        } else {
            delta_file_count += 1;
            delta_bytes += entry_bytes;
            items.push(ArchiveDiffItem {
                take_title: entry.record.title_cs.clone(),
                status: "only_in_archive".to_string(),
                archive_sha256: arch_sha,
                local_sha256: None,
                delta_bytes: entry_bytes,
            });
        }
    }

    for t in &local_takes {
        let key = t.title_cs.trim().to_lowercase();
        if !arch_seen.contains(&key) {
            items.push(ArchiveDiffItem {
                take_title: t.title_cs.clone(),
                status: "only_local".to_string(),
                archive_sha256: None,
                local_sha256: t.sha256.clone(),
                delta_bytes: 0,
            });
        }
    }

    Ok(ArchiveSyncPreview {
        archive_path: archive_path.to_string_lossy().to_string(),
        session_id: session_id.to_string(),
        unchanged_count,
        delta_file_count,
        delta_bytes,
        conflict_count,
        items,
        grants_public_rights: false, // Transfer never grants public publishing rights
    })
}

pub fn preview_localiobuzz_draft(
    take: &TakeRecord,
    description: &str,
    tags: &[String],
    output_dir: &Path,
) -> LocalioBuzzDraftPreview {
    let ext = if take.audio_format.is_empty() {
        "wav"
    } else {
        take.audio_format.as_str()
    };
    let safe_id: String = take
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let audio_filename = format!("{safe_id}.{ext}");
    let idempotency_key = format!(
        "lbuzz_draft_{}_{}",
        safe_id,
        take.sha256.as_deref().unwrap_or("nosha").chars().take(12).collect::<String>()
    );
    LocalioBuzzDraftPreview {
        take_id: take.id.clone(),
        title: take.title_cs.clone(),
        description: description.trim().to_string(),
        tags: tags.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
        bpm: take.bpm,
        duration_sec: take.duration_sec,
        audio_filename,
        output_dir: output_dir.to_string_lossy().to_string(),
        idempotency_key,
        auto_publish: false,
        provenance_note: format!("{} / {}", take.provider_origin, take.model_revision),
    }
}

pub fn export_localiobuzz_draft_bundle(
    take: &TakeRecord,
    description: &str,
    tags: &[String],
    output_dir: &Path,
) -> Result<LocalioBuzzDraftResult, String> {
    let src_path = take
        .file_path
        .as_deref()
        .ok_or_else(|| "Skladba nemá uložený audio soubor.".to_string())?;
    let preview = preview_localiobuzz_draft(take, description, tags, output_dir);
    let out_dir = PathBuf::from(&preview.output_dir);
    fs::create_dir_all(&out_dir).map_err(|e| format!("Cannot create LocalioBuzz draft dir: {e}"))?;

    let audio_dst = out_dir.join(&preview.audio_filename);
    fs::copy(src_path, &audio_dst).map_err(|e| format!("Failed copying audio for draft: {e}"))?;

    let manifest_path = out_dir.join("localiobuzz-draft.json");
    let manifest = serde_json::json!({
        "format": "localiobuzz-draft-handoff-v1",
        "auto_publish": false,
        "idempotency_key": preview.idempotency_key,
        "title": preview.title,
        "description": preview.description,
        "tags": preview.tags,
        "bpm": preview.bpm,
        "duration_sec": preview.duration_sec,
        "audio_filename": preview.audio_filename,
        "provenance": preview.provenance_note,
    });
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Failed writing draft manifest: {e}"))?;

    Ok(LocalioBuzzDraftResult {
        output_dir: out_dir.to_string_lossy().to_string(),
        manifest_path: manifest_path.to_string_lossy().to_string(),
        audio_path: audio_dst.to_string_lossy().to_string(),
        auto_publish: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::export_backup;
    use chrono::Utc;

    #[test]
    fn hardware_inspection_never_blocks_manual_override() {
        let rep = inspect_local_hardware();
        assert!(rep.cpu_cores >= 1);
        assert!(rep.manual_override_allowed);
        assert!(!rep.recommended_tier.is_empty());
    }

    #[test]
    fn archive_diff_detects_unchanged_delta_and_offline_conflicts_without_granting_public_rights() {
        let dir = std::env::temp_dir().join(format!("ls_proto_sync_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let db = StudioDb::open_in_memory().unwrap();
        let sess = db.create_session("Sync Proto", "", None).unwrap();
        let now = Utc::now().to_rfc3339();
        let f1 = dir.join("t1.wav");
        let f2 = dir.join("t2.wav");
        fs::write(&f1, b"RIFF\x24\x00\x00\x00WAVEfmt same-audio").unwrap();
        fs::write(&f2, b"RIFF\x24\x00\x00\x00WAVEfmt orig-audio").unwrap();

        let mk = |id: &str, title: &str, fp: &Path, sha: &str| TakeRecord {
            id: id.to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            title_en: title.to_string(),
            title_cs: title.to_string(),
            prompt: "p".to_string(),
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
            file_path: Some(fp.to_string_lossy().to_string()),
            audio_format: "wav".to_string(),
            file_bytes: 28,
            sha256: Some(sha.to_string()),
            peaks_hex: None,
            qa_json: None,
            approved: true,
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
        db.insert_take(&mk("t1", "Same Track", &f1, "sha_same")).unwrap();
        db.insert_take(&mk("t2", "Edited Track", &f2, "sha_v1")).unwrap();

        let archive = dir.join("proj.lsbackup.tar");
        export_backup(&db, &dir, &sess.id, false, &archive).unwrap();

        // Simulate offline edit on another session
        let sess2 = db.create_session("Device 2", "", None).unwrap();
        let mut t1_d2 = mk("t1b", "Same Track", &f1, "sha_same");
        t1_d2.session_id = sess2.id.clone();
        let mut t2_d2 = mk("t2b", "Edited Track", &f2, "sha_v2_offline");
        t2_d2.session_id = sess2.id.clone();
        db.insert_take(&t1_d2).unwrap();
        db.insert_take(&t2_d2).unwrap();

        let diff = compare_backup_archive_with_session(&db, &sess2.id, &archive).unwrap();
        assert!(!diff.grants_public_rights);
        assert_eq!(diff.unchanged_count, 1);
        assert_eq!(diff.conflict_count, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn localiobuzz_draft_bundle_writes_manifest_and_never_auto_publishes() {
        let dir = std::env::temp_dir().join(format!("ls_lbuzz_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("master.wav");
        fs::write(&src, b"RIFF\x24\x00\x00\x00WAVEfmt buzz-audio").unwrap();
        let now = Utc::now().to_rfc3339();
        let take = TakeRecord {
            id: "take_buzz".to_string(),
            session_id: "s".to_string(),
            parent_take_id: None,
            title_en: "Buzz Track".to_string(),
            title_cs: "Buzz Skladba".to_string(),
            prompt: "p".to_string(),
            lyrics: None,
            genre: "pop".to_string(),
            mood: "upbeat".to_string(),
            tags: vec![],
            bpm: 120,
            duration_sec: 15,
            requested_duration_sec: Some(15),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            voiceover_safe: true,
            seed: 1,
            provider_id: "p".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "m1".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some(src.to_string_lossy().to_string()),
            audio_format: "wav".to_string(),
            file_bytes: 28,
            sha256: Some("abcdef1234567890".to_string()),
            peaks_hex: None,
            qa_json: None,
            approved: true,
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
        let out_dir = dir.join("draft_out");
        let res = export_localiobuzz_draft_bundle(&take, "Nový spot", &["promo".into()], &out_dir).unwrap();
        assert!(!res.auto_publish);
        assert!(Path::new(&res.audio_path).exists());
        let raw = fs::read_to_string(&res.manifest_path).unwrap();
        assert!(raw.contains("\"auto_publish\": false"));
        let _ = fs::remove_dir_all(&dir);
    }
}
