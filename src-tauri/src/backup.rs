use crate::audio::compute_bytes_sha256;
use crate::db::{SessionRecord, StudioDb, TakeCutRecord, TakeRecord};
use crate::voice_db::{
    PronunciationRuleRecord, SpeechChapterRecord, SpeechProjectRecord, SpeechSegmentRecord,
    VoiceProfileRecord,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const BACKUP_FORMAT_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFileEntry {
    pub archive_path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPublishedInfo {
    pub track_id: Option<String>,
    pub review_status: Option<String>,
    pub visibility: Option<String>,
    pub review_note: Option<String>,
    pub reviewed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupStemEntry {
    pub archive_path: String,
    pub filename: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupTakeEditState {
    pub old_take_id: String,
    pub state_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupMixerState {
    pub old_take_id: Option<String>,
    pub state_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupTakeEntry {
    pub old_id: String,
    pub old_parent_take_id: Option<String>,
    pub archive_path: Option<String>,
    #[serde(default)]
    pub original_archive_path: Option<String>,
    #[serde(default)]
    pub stems: Vec<BackupStemEntry>,
    pub record: TakeRecord,
    pub published_info: BackupPublishedInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupCutEntry {
    pub old_id: String,
    pub old_parent_take_id: String,
    pub archive_path: String,
    pub record: TakeCutRecord,
    pub published_info: BackupPublishedInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRefEntry {
    pub archive_path: String,
    pub filename: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupVoiceProfileEntry {
    pub archive_ref_wav_path: Option<String>,
    pub record: VoiceProfileRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSpeechProjectBundle {
    pub project: SpeechProjectRecord,
    pub chapters: Vec<SpeechChapterRecord>,
    pub segments: Vec<SpeechSegmentRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub format_version: u32,
    pub app_version: String,
    pub created_at: String,
    pub session_title: String,
    pub session_description: String,
    pub style_dna_json: Option<String>,
    pub pinned_video_archive_path: Option<String>,
    pub pinned_video_duration_sec: Option<f64>,
    pub takes: Vec<BackupTakeEntry>,
    pub cuts: Vec<BackupCutEntry>,
    pub files: Vec<BackupFileEntry>,
    #[serde(default)]
    pub take_edit_states: Vec<BackupTakeEditState>,
    #[serde(default)]
    pub mixer_states: Vec<BackupMixerState>,
    #[serde(default)]
    pub video_timeline_json: Option<String>,
    #[serde(default)]
    pub extra_refs: Vec<BackupRefEntry>,
    #[serde(default)]
    pub voice_profiles: Vec<BackupVoiceProfileEntry>,
    #[serde(default)]
    pub speech_projects: Vec<BackupSpeechProjectBundle>,
    #[serde(default)]
    pub pronunciation_rules: Vec<PronunciationRuleRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPreview {
    pub session_id: String,
    pub session_title: String,
    pub take_count: usize,
    pub cut_count: usize,
    pub has_video: bool,
    pub include_video: bool,
    pub estimated_bytes: u64,
    pub excluded_sensitive: Vec<String>,
    #[serde(default)]
    pub missing_files: Vec<String>,
    #[serde(default)]
    pub original_file_count: usize,
    #[serde(default)]
    pub stem_file_count: usize,
    #[serde(default)]
    pub edit_state_count: usize,
    #[serde(default)]
    pub mixer_state_count: usize,
    #[serde(default)]
    pub has_video_timeline: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupExportResult {
    pub output_path: String,
    pub output_bytes: u64,
    pub take_count: usize,
    pub cut_count: usize,
    pub included_video: bool,
    pub manifest_sha256: String,
}

fn validate_archive_entry_path(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.starts_with('/')
        || name.contains('\\')
        || name.contains('\0')
        || name.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(format!("Unsafe archive entry path rejected: {name}"));
    }
    Ok(())
}

fn write_tar_header<W: Write>(w: &mut W, name: &str, size: u64) -> Result<(), String> {
    validate_archive_entry_path(name)?;
    let name_bytes = name.as_bytes();
    if name_bytes.len() > 100 {
        return Err(format!("Archive path exceeds POSIX tar limit (100 bytes): {name}"));
    }
    let mut header = [0u8; 512];
    header[..name_bytes.len()].copy_from_slice(name_bytes);
    // mode: 0644
    header[100..108].copy_from_slice(b"0000644\0");
    // uid / gid
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    // size in octal
    let size_str = format!("{size:011o}\0");
    header[124..136].copy_from_slice(size_str.as_bytes());
    // mtime: 0 for deterministic backups
    header[136..148].copy_from_slice(b"00000000000\0");
    // chksum field filled with spaces during calculation
    header[148..156].copy_from_slice(b"        ");
    // typeflag: regular file
    header[156] = b'0';
    // ustar magic & version
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");

    let chksum: u32 = header.iter().map(|&b| b as u32).sum();
    let chk_str = format!("{chksum:06o}\0 ");
    header[148..156].copy_from_slice(chk_str.as_bytes());
    w.write_all(&header).map_err(|e| format!("Tar header write failed: {e}"))
}

fn write_tar_entry<W: Write>(w: &mut W, name: &str, data: &[u8]) -> Result<(), String> {
    write_tar_header(w, name, data.len() as u64)?;
    w.write_all(data).map_err(|e| format!("Tar data write failed: {e}"))?;
    let rem = data.len() % 512;
    if rem != 0 {
        let pad = vec![0u8; 512 - rem];
        w.write_all(&pad).map_err(|e| format!("Tar pad write failed: {e}"))?;
    }
    Ok(())
}

fn parse_octal_field(field: &[u8]) -> Result<u64, String> {
    let s = std::str::from_utf8(field)
        .map_err(|_| "Invalid tar numeric field encoding".to_string())?
        .trim_matches(|c: char| c == '\0' || c == ' ');
    if s.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(s, 8).map_err(|_| format!("Invalid tar octal number: {s}"))
}

fn read_tar_entries(archive_path: &Path) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut file = File::open(archive_path).map_err(|e| format!("Cannot open backup archive: {e}"))?;
    let mut entries = HashMap::new();
    let mut header = [0u8; 512];

    loop {
        match file.read_exact(&mut header) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("Failed reading tar header: {e}")),
        }
        if header.iter().all(|&b| b == 0) {
            break;
        }
        let name_raw = &header[..100];
        let name_end = name_raw.iter().position(|&b| b == 0).unwrap_or(100);
        let name = std::str::from_utf8(&name_raw[..name_end])
            .map_err(|_| "Invalid UTF-8 tar entry name".to_string())?
            .to_string();
        validate_archive_entry_path(&name)?;

        let size = parse_octal_field(&header[124..136])?;
        if size > 2 * 1024 * 1024 * 1024 {
            return Err(format!("Archive entry exceeds 2 GiB safety cap: {name}"));
        }
        let mut buf = vec![0u8; size as usize];
        file.read_exact(&mut buf)
            .map_err(|e| format!("Truncated backup archive at '{name}': {e}"))?;
        let rem = (size as usize) % 512;
        if rem != 0 {
            let mut skip = vec![0u8; 512 - rem];
            file.read_exact(&mut skip)
                .map_err(|e| format!("Truncated backup padding at '{name}': {e}"))?;
        }
        if entries.insert(name.clone(), buf).is_some() {
            return Err(format!("Duplicate archive entry rejected: {name}"));
        }
    }
    Ok(entries)
}

fn safe_ext(path: &Path, default_ext: &str) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.len() <= 8 && s.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| default_ext.to_string())
}

fn safe_stem_filename(name: &str, max_bytes: usize) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim_matches('_');
    let fallback = if trimmed.is_empty() { "stem.wav" } else { trimmed };
    if fallback.len() <= max_bytes {
        return fallback.to_string();
    }
    let ext = Path::new(fallback)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let keep = max_bytes.saturating_sub(ext.len()).max(4);
    format!("{}{ext}", &fallback[..keep.min(fallback.len())])
}

fn rewrite_mixer_state_paths(raw_json: &str, path_map: &HashMap<String, String>) -> String {
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return raw_json.to_string();
    };
    if let Some(channels) = val["channels"].as_array_mut() {
        for ch in channels {
            if let Some(fp) = ch["file_path"].as_str() {
                if let Some(mapped) = path_map.get(fp) {
                    ch["file_path"] = serde_json::Value::String(mapped.clone());
                }
            }
        }
    }
    serde_json::to_string(&val).unwrap_or_else(|_| raw_json.to_string())
}

fn rewrite_video_timeline_paths(
    raw_json: &str,
    path_map: &HashMap<String, String>,
    take_id_map: Option<&HashMap<String, String>>,
    fallback_video_path: Option<&str>,
) -> String {
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return raw_json.to_string();
    };
    if let Some(vp) = val["video_path"].as_str() {
        if let Some(mapped) = path_map.get(vp) {
            val["video_path"] = serde_json::Value::String(mapped.clone());
        } else if let Some(fb) = fallback_video_path {
            val["video_path"] = serde_json::Value::String(fb.to_string());
        } else if take_id_map.is_none() {
            // Do not leak host absolute video path when video is excluded from backup
            val["video_path"] = serde_json::Value::String(String::new());
        }
    }
    if let Some(clips) = val["clips"].as_array_mut() {
        for clip in clips {
            let restored_media = clip["file_path"]
                .as_str()
                .and_then(|path| path_map.get(path));
            if let Some(mapped) = restored_media {
                clip["file_path"] = serde_json::Value::String(mapped.clone());
            }
            if let Some(tid_map) = take_id_map {
                if let Some(new_id) = clip["take_id"].as_str().and_then(|id| tid_map.get(id)) {
                    clip["take_id"] = serde_json::Value::String(new_id.clone());
                } else if restored_media.is_some() {
                    // Legacy clips without a restored take use the archived audio as standalone media.
                    clip["take_id"] = serde_json::Value::String(String::new());
                }
            }
        }
    }
    serde_json::to_string(&val).unwrap_or_else(|_| raw_json.to_string())
}

fn collect_files_recursive(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(root) else {
        return out;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            out.extend(collect_files_recursive(&p));
        } else if p.is_file() {
            out.push(p);
        }
    }
    out.sort();
    out
}

pub fn preview_backup(
    db: &StudioDb,
    media_dir: &Path,
    session_id: &str,
    include_video: bool,
) -> Result<BackupPreview, String> {
    let sess = db
        .get_session(session_id)?
        .ok_or_else(|| "Projekt nebyl nalezen.".to_string())?;
    let takes = db.list_takes(Some(session_id))?;
    let mut cut_count = 0usize;
    let mut original_file_count = 0usize;
    let mut stem_file_count = 0usize;
    let mut edit_state_count = 0usize;
    let mut missing_files = Vec::new();
    let mut estimated_bytes = 4096u64; // manifest allowance

    for t in &takes {
        if let Some(fp) = t.file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(fp);
            if p.is_file() {
                if let Ok(m) = fs::metadata(p) {
                    estimated_bytes = estimated_bytes.saturating_add(m.len());
                }
            } else {
                missing_files.push(format!("take:{}: {fp}", t.title_en));
            }
        }
        if let Some(orig) = t.original_file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(orig);
            if p.is_file() {
                original_file_count += 1;
                if let Ok(m) = fs::metadata(p) {
                    estimated_bytes = estimated_bytes.saturating_add(m.len());
                }
            } else {
                missing_files.push(format!("original:{}: {orig}", t.title_en));
            }
        }
        let stems_dir = media_dir.join(session_id).join("stems").join(&t.id);
        if stems_dir.is_dir() {
            for sp in collect_files_recursive(&stems_dir) {
                stem_file_count += 1;
                if let Ok(m) = fs::metadata(&sp) {
                    estimated_bytes = estimated_bytes.saturating_add(m.len());
                }
            }
        }
        if db.get_take_edit_state(&t.id)?.is_some() {
            edit_state_count += 1;
        }
        let cuts = db.list_cuts(&t.id)?;
        cut_count += cuts.len();
        for c in cuts {
            let cp = Path::new(&c.file_path);
            if cp.is_file() {
                if let Ok(m) = fs::metadata(cp) {
                    estimated_bytes = estimated_bytes.saturating_add(m.len());
                }
            } else {
                missing_files.push(format!("cut:{}: {}", c.label, c.file_path));
            }
        }
    }

    let mixer_states_raw = db.list_mixer_states_for_session(session_id)?;
    let mixer_state_count = mixer_states_raw.len();
    let vt_raw_opt = db.get_video_timeline(session_id)?;
    let has_video_timeline = vt_raw_opt.is_some();

    let mut known_paths: std::collections::HashSet<String> = std::collections::HashSet::new();
    for t in &takes {
        if let Some(fp) = t.file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            known_paths.insert(fp.to_string());
        }
        if let Some(op) = t.original_file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            known_paths.insert(op.to_string());
        }
        let stems_dir = media_dir.join(session_id).join("stems").join(&t.id);
        for sp in collect_files_recursive(&stems_dir) {
            known_paths.insert(sp.to_string_lossy().to_string());
        }
        if let Ok(cs) = db.list_cuts(&t.id) {
            for c in cs {
                known_paths.insert(c.file_path);
            }
        }
    }
    if let Some(vp) = sess.pinned_video_path.as_deref().filter(|s| !s.trim().is_empty()) {
        known_paths.insert(vp.to_string());
    }

    let mut extra_checked = std::collections::HashSet::new();
    let mut check_ref = |p_str: &str| {
        if p_str.trim().is_empty() || known_paths.contains(p_str) || !extra_checked.insert(p_str.to_string()) {
            return;
        }
        let p = Path::new(p_str);
        if p.is_file() {
            if let Ok(m) = fs::metadata(p) {
                estimated_bytes = estimated_bytes.saturating_add(m.len());
            }
        } else {
            missing_files.push(format!("timeline_or_mixer_ref: {p_str}"));
        }
    };
    if let Some(ref vt_raw) = vt_raw_opt {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(vt_raw) {
            if let Some(clips) = val["clips"].as_array() {
                for c in clips {
                    if let Some(fp) = c["file_path"].as_str() {
                        check_ref(fp);
                    }
                }
            }
        }
    }
    for (_, raw) in &mixer_states_raw {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
            if let Some(chs) = val["channels"].as_array() {
                for ch in chs {
                    if let Some(fp) = ch["file_path"].as_str() {
                        check_ref(fp);
                    }
                }
            }
        }
    }

    let has_video = sess
        .pinned_video_path
        .as_deref()
        .map(|p| Path::new(p).is_file())
        .unwrap_or(false);
    if include_video {
        if let Some(vp) = sess.pinned_video_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(vp);
            if p.is_file() {
                if let Ok(m) = fs::metadata(p) {
                    estimated_bytes = estimated_bytes.saturating_add(m.len());
                }
            } else {
                missing_files.push(format!("video: {vp}"));
            }
        }
    }
    Ok(BackupPreview {
        session_id: sess.id,
        session_title: sess.title,
        take_count: takes.len(),
        cut_count,
        has_video,
        include_video: include_video && has_video,
        estimated_bytes,
        excluded_sensitive: vec![
            "API keys & OS keychain secrets".to_string(),
            "Account tokens & email".to_string(),
            "Local provider URLs".to_string(),
            "Active upload queue jobs".to_string(),
        ],
        missing_files,
        original_file_count,
        stem_file_count,
        edit_state_count,
        mixer_state_count,
        has_video_timeline,
    })
}

pub fn export_backup(
    db: &StudioDb,
    media_dir: &Path,
    session_id: &str,
    include_video: bool,
    output_path: &Path,
) -> Result<BackupExportResult, String> {
    let sess = db
        .get_session(session_id)?
        .ok_or_else(|| "Projekt nebyl nalezen.".to_string())?;
    let takes = db.list_takes(Some(session_id))?;

    let mut archive_blobs: Vec<(String, Vec<u8>)> = Vec::new();
    let mut files: Vec<BackupFileEntry> = Vec::new();
    let mut take_entries: Vec<BackupTakeEntry> = Vec::new();
    let mut cut_entries: Vec<BackupCutEntry> = Vec::new();
    let mut take_edit_states: Vec<BackupTakeEditState> = Vec::new();
    let mut missing_files: Vec<String> = Vec::new();
    let mut host_to_archive: HashMap<String, String> = HashMap::new();

    for (t_idx, mut take) in takes.into_iter().enumerate() {
        let old_id = take.id.clone();
        let old_parent_take_id = take.parent_take_id.clone();
        let mut archive_path = None;
        if let Some(fp) = take.file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(fp);
            if p.is_file() {
                let bytes = fs::read(p).map_err(|e| format!("Failed reading take audio: {e}"))?;
                let sha = compute_bytes_sha256(&bytes);
                let ext = safe_ext(p, "wav");
                let ap = format!("media/takes/t{t_idx:04}.{ext}");
                files.push(BackupFileEntry {
                    archive_path: ap.clone(),
                    sha256: sha,
                    bytes: bytes.len() as u64,
                });
                host_to_archive.insert(fp.to_string(), ap.clone());
                archive_blobs.push((ap.clone(), bytes));
                archive_path = Some(ap);
            } else {
                missing_files.push(format!("take:{}: {fp}", take.title_en));
            }
        }

        let mut original_archive_path = None;
        if let Some(orig) = take.original_file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(orig);
            if p.is_file() {
                let bytes = fs::read(p).map_err(|e| format!("Failed reading original audio: {e}"))?;
                let sha = compute_bytes_sha256(&bytes);
                let ext = safe_ext(p, "flac");
                let ap = format!("media/originals/t{t_idx:04}.{ext}");
                files.push(BackupFileEntry {
                    archive_path: ap.clone(),
                    sha256: sha,
                    bytes: bytes.len() as u64,
                });
                host_to_archive.insert(orig.to_string(), ap.clone());
                archive_blobs.push((ap.clone(), bytes));
                original_archive_path = Some(ap);
            } else {
                missing_files.push(format!("original:{}: {orig}", take.title_en));
            }
        }

        let mut stems: Vec<BackupStemEntry> = Vec::new();
        let stems_dir = media_dir.join(session_id).join("stems").join(&old_id);
        if stems_dir.is_dir() {
            let stem_paths = collect_files_recursive(&stems_dir);
            for (s_idx, sp) in stem_paths.into_iter().enumerate() {
                let raw_name = sp
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("stem.wav");
                let prefix = format!("media/stems/t{t_idx:04}/");
                let max_name = 100usize.saturating_sub(prefix.len()).max(8);
                let safe_name = safe_stem_filename(raw_name, max_name);
                let ap = format!("{prefix}{safe_name}");
                // Avoid archive path collisions across nested folders or truncation
                let final_ap = if files.iter().any(|f| f.archive_path == ap) {
                    let ext = safe_ext(&sp, "wav");
                    format!("{prefix}s{s_idx:02}.{ext}")
                } else {
                    ap
                };
                let bytes = fs::read(&sp).map_err(|e| format!("Failed reading stem audio: {e}"))?;
                let sha = compute_bytes_sha256(&bytes);
                files.push(BackupFileEntry {
                    archive_path: final_ap.clone(),
                    sha256: sha,
                    bytes: bytes.len() as u64,
                });
                host_to_archive.insert(sp.to_string_lossy().to_string(), final_ap.clone());
                archive_blobs.push((final_ap.clone(), bytes));
                let stored_name = Path::new(&final_ap)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("stem.wav")
                    .to_string();
                stems.push(BackupStemEntry {
                    archive_path: final_ap,
                    filename: stored_name,
                });
            }
        }

        if let Some(edit_json) = db.get_take_edit_state(&old_id)? {
            take_edit_states.push(BackupTakeEditState {
                old_take_id: old_id.clone(),
                state_json: edit_json,
            });
        }

        let published_info = BackupPublishedInfo {
            track_id: take.published_track_id.clone(),
            review_status: take.review_status.clone(),
            visibility: take.published_visibility.clone(),
            review_note: take.review_note.clone(),
            reviewed_at: take.reviewed_at.clone(),
        };
        // Strip local absolute paths & account IDs from archived record
        take.file_path = None;
        take.original_file_path = None;
        take.verified_account_id = None;
        take_entries.push(BackupTakeEntry {
            old_id: old_id.clone(),
            old_parent_take_id,
            archive_path,
            original_archive_path,
            stems,
            record: take,
            published_info,
        });

        let cuts = db.list_cuts(&old_id)?;
        for (c_idx, mut cut) in cuts.into_iter().enumerate() {
            let p = Path::new(&cut.file_path);
            if !p.is_file() {
                missing_files.push(format!("cut:{}: {}", cut.label, cut.file_path));
                continue;
            }
            let bytes = fs::read(p).map_err(|e| format!("Failed reading cut audio: {e}"))?;
            let sha = compute_bytes_sha256(&bytes);
            let ext = safe_ext(p, "wav");
            let ap = format!("media/cuts/t{t_idx:04}_c{c_idx:03}.{ext}");
            files.push(BackupFileEntry {
                archive_path: ap.clone(),
                sha256: sha,
                bytes: bytes.len() as u64,
            });
            host_to_archive.insert(cut.file_path.clone(), ap.clone());
            archive_blobs.push((ap.clone(), bytes));
            let c_pub = BackupPublishedInfo {
                track_id: cut.published_track_id.clone(),
                review_status: cut.review_status.clone(),
                visibility: cut.published_visibility.clone(),
                review_note: cut.review_note.clone(),
                reviewed_at: cut.reviewed_at.clone(),
            };
            cut.file_path = String::new();
            cut.verified_account_id = None;
            cut_entries.push(BackupCutEntry {
                old_id: cut.id.clone(),
                old_parent_take_id: old_id.clone(),
                archive_path: ap,
                record: cut,
                published_info: c_pub,
            });
        }
    }

    let mut pinned_video_archive_path = None;
    let mut included_video = false;
    if include_video {
        if let Some(vp) = sess.pinned_video_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(vp);
            if p.is_file() {
                let bytes = fs::read(p).map_err(|e| format!("Failed reading pinned video: {e}"))?;
                let sha = compute_bytes_sha256(&bytes);
                let ext = safe_ext(p, "mp4");
                let ap = format!("media/video/source.{ext}");
                files.push(BackupFileEntry {
                    archive_path: ap.clone(),
                    sha256: sha,
                    bytes: bytes.len() as u64,
                });
                host_to_archive.insert(vp.to_string(), ap.clone());
                archive_blobs.push((ap.clone(), bytes));
                pinned_video_archive_path = Some(ap);
                included_video = true;
            } else {
                missing_files.push(format!("video: {vp}"));
            }
        }
    }

    let mixer_states_raw = db.list_mixer_states_for_session(session_id)?;
    let vt_raw_opt = db.get_video_timeline(session_id)?;
    let mut extra_refs: Vec<BackupRefEntry> = Vec::new();
    let mut ref_idx = 0usize;
    let mut archive_extra_ref = |fp: &str| -> Result<(), String> {
        let trimmed = fp.trim();
        if trimmed.is_empty() || host_to_archive.contains_key(trimmed) {
            return Ok(());
        }
        let p = Path::new(trimmed);
        if !p.is_file() {
            missing_files.push(format!("timeline_or_mixer_ref: {trimmed}"));
            return Ok(());
        }
        let bytes = fs::read(p).map_err(|e| format!("Failed reading referenced media '{trimmed}': {e}"))?;
        let sha = compute_bytes_sha256(&bytes);
        let ext = safe_ext(p, "wav");
        let ap = format!("media/refs/r{ref_idx:04}.{ext}");
        let stored_name = format!("r{ref_idx:04}.{ext}");
        ref_idx += 1;
        files.push(BackupFileEntry {
            archive_path: ap.clone(),
            sha256: sha,
            bytes: bytes.len() as u64,
        });
        host_to_archive.insert(trimmed.to_string(), ap.clone());
        archive_blobs.push((ap.clone(), bytes));
        extra_refs.push(BackupRefEntry {
            archive_path: ap,
            filename: stored_name,
        });
        Ok(())
    };
    if let Some(ref vt_raw) = vt_raw_opt {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(vt_raw) {
            if let Some(clips) = val["clips"].as_array() {
                for c in clips {
                    if let Some(fp) = c["file_path"].as_str() {
                        archive_extra_ref(fp)?;
                    }
                }
            }
        }
    }
    for (_, raw) in &mixer_states_raw {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
            if let Some(chs) = val["channels"].as_array() {
                for ch in chs {
                    if let Some(fp) = ch["file_path"].as_str() {
                        archive_extra_ref(fp)?;
                    }
                }
            }
        }
    }

    if !missing_files.is_empty() {
        return Err(format!(
            "BACKUP_MISSING_MEDIA: Cannot create complete backup; missing referenced files: {}",
            missing_files.join(", ")
        ));
    }

    let mixer_states: Vec<BackupMixerState> = mixer_states_raw
        .into_iter()
        .map(|(old_tid, raw)| BackupMixerState {
            old_take_id: old_tid,
            state_json: rewrite_mixer_state_paths(&raw, &host_to_archive),
        })
        .collect();

    let video_timeline_json = vt_raw_opt
        .map(|raw| rewrite_video_timeline_paths(&raw, &host_to_archive, None, None));

    // v2: Archive local voice profiles (with prepared WAV samples) & speech projects (never API keys!)
    let mut voice_profiles = Vec::new();
    if let Ok(all_vp) = db.list_voice_profiles() {
        for (idx, vp) in all_vp.into_iter().filter(|v| v.kind != "preset").enumerate() {
            let mut archive_ref_wav_path = None;
            if let Some(ref p) = vp.prepared_ref_wav_path {
                let pbuf = Path::new(p);
                if pbuf.exists() {
                    if let Ok(data) = fs::read(pbuf) {
                        let ap = format!("voices/vp_{idx:03}.wav");
                        if ap.len() <= 96 {
                            let sha = compute_bytes_sha256(&data);
                            files.push(BackupFileEntry {
                                archive_path: ap.clone(),
                                sha256: sha,
                                bytes: data.len() as u64,
                            });
                            archive_blobs.push((ap.clone(), data));
                            archive_ref_wav_path = Some(ap);
                        }
                    }
                }
            }
            voice_profiles.push(BackupVoiceProfileEntry {
                archive_ref_wav_path,
                record: vp,
            });
        }
    }

    let mut speech_projects = Vec::new();
    if let Ok(all_sp) = db.list_speech_projects() {
        for sp in all_sp {
            let chapters = db.list_speech_chapters(&sp.id).unwrap_or_default();
            let segments = db.list_speech_segments(&sp.id).unwrap_or_default();
            speech_projects.push(BackupSpeechProjectBundle {
                project: sp,
                chapters,
                segments,
            });
        }
    }
    let pronunciation_rules = db.list_pronunciation_rules(None).unwrap_or_default();

    let manifest = BackupManifest {
        format_version: BACKUP_FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        created_at: Utc::now().to_rfc3339(),
        session_title: sess.title,
        session_description: sess.description,
        style_dna_json: sess.style_dna_json,
        pinned_video_archive_path,
        pinned_video_duration_sec: if included_video { sess.pinned_video_duration_sec } else { None },
        takes: take_entries,
        cuts: cut_entries,
        files,
        take_edit_states,
        mixer_states,
        video_timeline_json,
        extra_refs,
        voice_profiles,
        speech_projects,
        pronunciation_rules,
    };

    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|e| format!("Failed serializing manifest: {e}"))?;
    let manifest_sha256 = compute_bytes_sha256(&manifest_bytes);

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create backup output dir: {e}"))?;
    }
    let tmp_path = output_path.with_extension("tar.tmp");
    {
        let mut out = File::create(&tmp_path).map_err(|e| format!("Cannot create backup file: {e}"))?;
        write_tar_entry(&mut out, "manifest.json", &manifest_bytes)?;
        for (ap, data) in &archive_blobs {
            write_tar_entry(&mut out, ap, data)?;
        }
        // POSIX tar terminator (two 512-byte zero blocks)
        out.write_all(&[0u8; 1024])
            .map_err(|e| format!("Failed finalizing tar archive: {e}"))?;
        out.flush().map_err(|e| format!("Failed flushing tar archive: {e}"))?;
    }
    fs::rename(&tmp_path, output_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed committing backup archive: {e}")
    })?;

    let output_bytes = fs::metadata(output_path).map(|m| m.len()).unwrap_or(0);
    Ok(BackupExportResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes,
        take_count: manifest.takes.len(),
        cut_count: manifest.cuts.len(),
        included_video,
        manifest_sha256,
    })
}

pub fn restore_backup(
    db: &StudioDb,
    media_dir: &Path,
    archive_path: &Path,
) -> Result<SessionRecord, String> {
    let entries = read_tar_entries(archive_path)?;
    let manifest_bytes = entries
        .get("manifest.json")
        .ok_or_else(|| "Backup archive is missing manifest.json.".to_string())?;
    let manifest: BackupManifest = serde_json::from_slice(manifest_bytes)
        .map_err(|e| format!("Invalid backup manifest.json: {e}"))?;
    if manifest.format_version == 0 || manifest.format_version > BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Unsupported backup format version {} (supported 1..={}).",
            manifest.format_version, BACKUP_FORMAT_VERSION
        ));
    }

    // Verify all SHA-256 checksums before touching disk or DB
    for f in &manifest.files {
        validate_archive_entry_path(&f.archive_path)?;
        let blob = entries
            .get(&f.archive_path)
            .ok_or_else(|| format!("Backup is missing referenced file '{}'.", f.archive_path))?;
        if blob.len() as u64 != f.bytes {
            return Err(format!("Backup file size mismatch for '{}'.", f.archive_path));
        }
        let actual_sha = compute_bytes_sha256(blob);
        if actual_sha != f.sha256 {
            return Err(format!("Backup checksum verification failed for '{}'.", f.archive_path));
        }
    }

    let restored_title = if manifest.session_title.trim().is_empty() {
        "Restored Project".to_string()
    } else {
        manifest.session_title.clone()
    };

    // Allocate fresh IDs and extract into a staging folder first
    let staging_dir = media_dir.join(format!("restore_tmp_{}", Uuid::new_v4()));
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Cannot create restore staging dir: {e}"))?;
    let cleanup_staging = || {
        let _ = fs::remove_dir_all(&staging_dir);
    };

    let mut take_id_map: HashMap<String, String> = HashMap::new();
    for t in &manifest.takes {
        take_id_map.insert(t.old_id.clone(), format!("take_{}", Uuid::new_v4()));
    }

    type StagedTake = (TakeRecord, Option<String>, Option<String>, Vec<(String, String)>);
    let mut staged_takes: Vec<StagedTake> = Vec::new();
    for t in &manifest.takes {
        let new_id = take_id_map
            .get(&t.old_id)
            .cloned()
            .unwrap_or_else(|| format!("take_{}", Uuid::new_v4()));
        let mut rec = t.record.clone();
        rec.id = new_id.clone();
        rec.parent_take_id = t
            .old_parent_take_id
            .as_deref()
            .and_then(|pid| take_id_map.get(pid).cloned());
        rec.file_path = None;
        rec.original_file_path = None;
        rec.deleted_at = None;
        // Keep publication metadata read-only / informational until verified by account
        rec.verified_at = None;
        rec.verified_account_id = None;
        rec.published_track_id = t.published_info.track_id.clone();
        rec.review_status = t.published_info.review_status.clone();
        rec.published_visibility = t.published_info.visibility.clone();
        rec.review_note = t.published_info.review_note.clone();
        rec.reviewed_at = t.published_info.reviewed_at.clone();

        let mut take_ap = None;
        if let Some(ap) = t.archive_path.as_deref() {
            if let Some(blob) = entries.get(ap) {
                let ext = safe_ext(Path::new(ap), "wav");
                let out_file = staging_dir.join(format!("{new_id}.{ext}"));
                fs::write(&out_file, blob).map_err(|e| {
                    cleanup_staging();
                    format!("Failed extracting restored take audio: {e}")
                })?;
                rec.file_bytes = blob.len() as i64;
                rec.sha256 = Some(compute_bytes_sha256(blob));
                rec.file_path = Some(out_file.to_string_lossy().to_string());
                take_ap = Some(ap.to_string());
            }
        }

        let mut orig_ap = None;
        if let Some(oap) = t.original_archive_path.as_deref() {
            if let Some(blob) = entries.get(oap) {
                let orig_dir = staging_dir.join("originals");
                fs::create_dir_all(&orig_dir).map_err(|e| {
                    cleanup_staging();
                    format!("Failed creating originals dir: {e}")
                })?;
                let ext = safe_ext(Path::new(oap), "flac");
                let out_orig = orig_dir.join(format!("{new_id}.{ext}"));
                fs::write(&out_orig, blob).map_err(|e| {
                    cleanup_staging();
                    format!("Failed extracting restored original audio: {e}")
                })?;
                rec.original_file_path = Some(out_orig.to_string_lossy().to_string());
                orig_ap = Some(oap.to_string());
            }
        }

        let mut stem_mappings: Vec<(String, String)> = Vec::new();
        if !t.stems.is_empty() {
            let stems_dir = staging_dir.join("stems").join(&new_id);
            fs::create_dir_all(&stems_dir).map_err(|e| {
                cleanup_staging();
                format!("Failed creating stems dir: {e}")
            })?;
            for st in &t.stems {
                if let Some(blob) = entries.get(&st.archive_path) {
                    let safe_fn = safe_stem_filename(&st.filename, 64);
                    let out_stem = stems_dir.join(&safe_fn);
                    fs::write(&out_stem, blob).map_err(|e| {
                        cleanup_staging();
                        format!("Failed extracting restored stem audio: {e}")
                    })?;
                    stem_mappings.push((
                        st.archive_path.clone(),
                        out_stem.to_string_lossy().to_string(),
                    ));
                }
            }
        }
        staged_takes.push((rec, take_ap, orig_ap, stem_mappings));
    }

    let mut staged_cuts: Vec<(TakeCutRecord, String)> = Vec::new();
    let cuts_stage = staging_dir.join("cuts");
    if !manifest.cuts.is_empty() {
        let _ = fs::create_dir_all(&cuts_stage);
    }
    for c in &manifest.cuts {
        let Some(new_parent) = take_id_map.get(&c.old_parent_take_id).cloned() else {
            continue;
        };
        let Some(blob) = entries.get(&c.archive_path) else {
            cleanup_staging();
            return Err(format!("Missing cut audio '{}' in backup.", c.archive_path));
        };
        let new_cut_id = format!("cut_{}", Uuid::new_v4());
        let ext = safe_ext(Path::new(&c.archive_path), "wav");
        let out_file = cuts_stage.join(format!("{new_cut_id}.{ext}"));
        fs::write(&out_file, blob).map_err(|e| {
            cleanup_staging();
            format!("Failed extracting restored cut audio: {e}")
        })?;
        let mut rec = c.record.clone();
        rec.id = new_cut_id;
        rec.parent_take_id = new_parent;
        rec.file_path = out_file.to_string_lossy().to_string();
        rec.file_bytes = blob.len() as i64;
        rec.sha256 = compute_bytes_sha256(blob);
        rec.deleted_at = None;
        rec.verified_at = None;
        rec.verified_account_id = None;
        rec.published_track_id = c.published_info.track_id.clone();
        rec.review_status = c.published_info.review_status.clone();
        rec.published_visibility = c.published_info.visibility.clone();
        rec.review_note = c.published_info.review_note.clone();
        rec.reviewed_at = c.published_info.reviewed_at.clone();
        staged_cuts.push((rec, c.archive_path.clone()));
    }

    let mut restored_video_stage: Option<PathBuf> = None;
    if let Some(vap) = manifest.pinned_video_archive_path.as_deref() {
        if let Some(blob) = entries.get(vap) {
            let ext = safe_ext(Path::new(vap), "mp4");
            let v_out = staging_dir.join(format!("video.{ext}"));
            fs::write(&v_out, blob).map_err(|e| {
                cleanup_staging();
                format!("Failed extracting restored video: {e}")
            })?;
            restored_video_stage = Some(v_out);
        }
    }

    // Create new session and move staging folder atomically to media_dir/<new_session_id>
    let new_sess = match db.create_session(&restored_title, &manifest.session_description, None) {
        Ok(s) => s,
        Err(e) => {
            cleanup_staging();
            return Err(e);
        }
    };
    let final_dir = media_dir.join(&new_sess.id);
    if let Err(e) = fs::rename(&staging_dir, &final_dir) {
        let _ = db.delete_session(&new_sess.id);
        cleanup_staging();
        return Err(format!("Failed finalizing restored media directory: {e}"));
    }

    let rewrite_path = |p: &str| -> String {
        let old = Path::new(p);
        if let Ok(rel) = old.strip_prefix(&staging_dir) {
            final_dir.join(rel).to_string_lossy().to_string()
        } else {
            p.to_string()
        }
    };

    if let Some(ref dna_raw) = manifest.style_dna_json {
        if let Ok(mut dna_val) = serde_json::from_str::<serde_json::Value>(dna_raw) {
            if let Some(arr) = dna_val["anchor_take_ids"].as_array() {
                let mapped: Vec<serde_json::Value> = arr
                    .iter()
                    .filter_map(|v| v.as_str())
                    .filter_map(|old| take_id_map.get(old))
                    .map(|id| serde_json::Value::String(id.clone()))
                    .collect();
                dna_val["anchor_take_ids"] = serde_json::Value::Array(mapped);
            }
            if let Ok(js) = serde_json::to_string(&dna_val) {
                let _ = db.save_session_style_dna(&new_sess.id, &js);
            }
        }
    }

    let mut archive_to_final: HashMap<String, String> = HashMap::new();
    let mut restored_video_final: Option<String> = None;
    if let Some(v_stage) = restored_video_stage {
        let final_v = rewrite_path(&v_stage.to_string_lossy());
        if let Some(ref vap) = manifest.pinned_video_archive_path {
            archive_to_final.insert(vap.clone(), final_v.clone());
        }
        let _ = db.update_session(
            &new_sess.id,
            None,
            None,
            None,
            Some(Some(&final_v)),
            Some(manifest.pinned_video_duration_sec),
        );
        restored_video_final = Some(final_v);
    }

    for (mut t, take_ap, orig_ap, stem_mappings) in staged_takes {
        t.session_id = new_sess.id.clone();
        if let Some(fp) = t.file_path.as_deref() {
            let final_fp = rewrite_path(fp);
            if let Some(ap) = take_ap {
                archive_to_final.insert(ap, final_fp.clone());
            }
            t.file_path = Some(final_fp);
        }
        if let Some(op) = t.original_file_path.as_deref() {
            let final_op = rewrite_path(op);
            if let Some(oap) = orig_ap {
                archive_to_final.insert(oap, final_op.clone());
            }
            t.original_file_path = Some(final_op);
        }
        for (sap, sp) in stem_mappings {
            archive_to_final.insert(sap, rewrite_path(&sp));
        }
        if let Err(e) = db.insert_take(&t) {
            let _ = db.delete_session(&new_sess.id);
            let _ = fs::remove_dir_all(&final_dir);
            return Err(format!("Failed inserting restored take: {e}"));
        }
    }

    for (mut c, cap) in staged_cuts {
        let final_cp = rewrite_path(&c.file_path);
        archive_to_final.insert(cap, final_cp.clone());
        c.file_path = final_cp;
        if let Err(e) = db.insert_cut(&c) {
            let _ = db.delete_session(&new_sess.id);
            let _ = fs::remove_dir_all(&final_dir);
            return Err(format!("Failed inserting restored cut: {e}"));
        }
    }

    if !manifest.extra_refs.is_empty() {
        let refs_dir = final_dir.join("refs");
        fs::create_dir_all(&refs_dir).map_err(|e| format!("Failed creating refs dir: {e}"))?;
        for r in &manifest.extra_refs {
            if let Some(blob) = entries.get(&r.archive_path) {
                let safe_fn = safe_stem_filename(&r.filename, 64);
                let out_ref = refs_dir.join(&safe_fn);
                fs::write(&out_ref, blob).map_err(|e| format!("Failed extracting ref media: {e}"))?;
                archive_to_final.insert(r.archive_path.clone(), out_ref.to_string_lossy().to_string());
            }
        }
    }

    for es in &manifest.take_edit_states {
        if let Some(new_tid) = take_id_map.get(&es.old_take_id) {
            let _ = db.save_take_edit_state(new_tid, &es.state_json);
        }
    }

    for ms in &manifest.mixer_states {
        let new_tid = ms
            .old_take_id
            .as_deref()
            .and_then(|old| take_id_map.get(old).map(String::as_str));
        let remapped = rewrite_mixer_state_paths(&ms.state_json, &archive_to_final);
        let _ = db.save_mixer_state(&new_sess.id, new_tid, &remapped);
    }

    if let Some(ref vt_raw) = manifest.video_timeline_json {
        let remapped = rewrite_video_timeline_paths(
            vt_raw,
            &archive_to_final,
            Some(&take_id_map),
            restored_video_final.as_deref(),
        );
        let _ = db.save_video_timeline(&new_sess.id, &remapped);
    }

    // v2: Restore voice profiles, pronunciation rules, and speech projects safely with fresh IDs
    let mut voice_id_map: HashMap<String, String> = HashMap::new();
    if !manifest.voice_profiles.is_empty() {
        let voices_dir = media_dir.join("voices");
        let _ = fs::create_dir_all(&voices_dir);
        for vpe in &manifest.voice_profiles {
            let mut rec = vpe.record.clone();
            let old_vid = rec.id.clone();
            let new_vid = format!("vp_{}", Uuid::new_v4().simple());
            rec.id = new_vid.clone();
            rec.prepared_ref_wav_path = None;
            if let Some(ref ap) = vpe.archive_ref_wav_path {
                if let Some(blob) = entries.get(ap) {
                    let out_wav = voices_dir.join(format!("{new_vid}_ref.wav"));
                    if fs::write(&out_wav, blob).is_ok() {
                        rec.prepared_ref_wav_path = Some(out_wav.to_string_lossy().to_string());
                    }
                }
            }
            if db.upsert_voice_profile(&rec).is_ok() {
                voice_id_map.insert(old_vid, new_vid);
            }
        }
    }
    for rule in &manifest.pronunciation_rules {
        let mut r = rule.clone();
        r.id = format!("pr_{}", Uuid::new_v4().simple());
        r.project_id = None;
        let _ = db.upsert_pronunciation_rule(&r);
    }
    for spb in &manifest.speech_projects {
        let mapped_vp = spb
            .project
            .default_voice_profile_id
            .as_deref()
            .and_then(|old| voice_id_map.get(old).map(String::as_str).or(Some(old)));
        if let Ok(restored_sp) = db.create_speech_project(
            &spb.project.kind,
            &format!("{} (Restored)", spb.project.title),
            &spb.project.source_language,
            &spb.project.target_language,
            None,
            mapped_vp,
        ) {
            let mut ch_map: HashMap<String, String> = HashMap::new();
            for ch in &spb.chapters {
                let mut new_ch = ch.clone();
                let old_ch_id = new_ch.id.clone();
                new_ch.id = format!("ch_{}", Uuid::new_v4().simple());
                new_ch.project_id = restored_sp.id.clone();
                if db.insert_speech_chapter(&new_ch).is_ok() {
                    ch_map.insert(old_ch_id, new_ch.id);
                }
            }
            for seg in &spb.segments {
                let mut new_seg = seg.clone();
                new_seg.id = format!("seg_{}", Uuid::new_v4().simple());
                new_seg.project_id = restored_sp.id.clone();
                new_seg.chapter_id = new_seg
                    .chapter_id
                    .as_deref()
                    .and_then(|old| ch_map.get(old).cloned());
                new_seg.voice_profile_id = new_seg
                    .voice_profile_id
                    .as_deref()
                    .and_then(|old| voice_id_map.get(old).cloned().or_else(|| Some(old.to_string())));
                new_seg.audio_path = None;
                new_seg.status = "draft".into();
                let _ = db.upsert_speech_segment(&new_seg);
            }
        }
    }

    db.get_session(&new_sess.id)?
        .ok_or_else(|| "Restored session could not be loaded.".to_string())
}

pub fn pick_backup_archive_file() -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("osascript")
            .args([
                "-e",
                "try",
                "-e",
                "POSIX path of (choose file with prompt \"Vyberte zálohu projektu LocalioSound (.tar)\")",
                "-e",
                "on error number -128",
                "-e",
                "return \"\"",
                "-e",
                "end try",
            ])
            .output()
            .map_err(|e| format!("Cannot open file picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            Ok(None)
        } else {
            Ok(Some(path))
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Select LocalioSound backup archive'; $d.Filter = 'Backup archives (*.tar)|*.tar|All files (*.*)|*.*'; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.FileName }";
        let out = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-STA", "-Command", script])
            .output()
            .map_err(|e| format!("Cannot open file picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            Ok(None)
        } else {
            Ok(Some(path))
        }
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        if let Ok(out) = std::process::Command::new("zenity")
            .args(["--file-selection", "--title=Select LocalioSound backup archive", "--file-filter=*.tar"])
            .output()
        {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Ok(if path.is_empty() { None } else { Some(path) });
        }
        Err("File picker is not available on this desktop environment.".to_string())
    }
}

pub(crate) fn read_backup_manifest_only(archive_path: &Path) -> Result<BackupManifest, String> {
    let entries = read_tar_entries(archive_path)?;
    let raw = entries
        .get("manifest.json")
        .ok_or_else(|| "Backup archive is missing manifest.json.".to_string())?;
    let manifest: BackupManifest = serde_json::from_slice(raw)
        .map_err(|e| format!("Invalid backup manifest.json: {e}"))?;
    if manifest.format_version == 0 || manifest.format_version > BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Unsupported backup format version {} (supported 1..={}).",
            manifest.format_version, BACKUP_FORMAT_VERSION
        ));
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_roundtrip_preserves_czech_project_branches_anchors_and_hashes() {
        let root = std::env::temp_dir().join(format!("ls_backup_rt_{}", Uuid::new_v4()));
        let media = root.join("media");
        fs::create_dir_all(&media).unwrap();
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();

        let sess = db
            .create_session("Příběh 1925 • žluťoučký kůň", "Test zálohy", Some("prov_local_acestep"))
            .unwrap();
        let f1 = media.join(&sess.id).join("t1.wav");
        let f2 = media.join(&sess.id).join("t2.wav");
        let fc = media.join(&sess.id).join("cut1.wav");
        fs::create_dir_all(f1.parent().unwrap()).unwrap();
        let b1 = b"RIFF\x24\x00\x00\x00WAVEfmt branch-one-audio";
        let b2 = b"RIFF\x24\x00\x00\x00WAVEfmt branch-two-audio";
        let bc = b"RIFF\x24\x00\x00\x00WAVEfmt social-cut-audio";
        fs::write(&f1, b1).unwrap();
        fs::write(&f2, b2).unwrap();
        fs::write(&fc, bc).unwrap();

        let mk_take = |id: &str, parent: Option<&str>, fp: &Path, bytes: &[u8]| TakeRecord {
            id: id.to_string(),
            session_id: sess.id.clone(),
            parent_take_id: parent.map(String::from),
            title_en: id.to_string(),
            title_cs: "Český název".to_string(),
            prompt: "warm piano".to_string(),
            lyrics: Some("řeka teče".to_string()),
            genre: "cinematic".to_string(),
            mood: "warm".to_string(),
            tags: vec!["piano".to_string()],
            bpm: 100,
            duration_sec: 15,
            requested_duration_sec: Some(15),
            duration_bucket: "short_15".to_string(),
            vocal_mode: "instrumental".to_string(),
            vocal_language: "cs".to_string(),
            voiceover_safe: true,
            seed: 7,
            provider_id: "prov_local_acestep".to_string(),
            provider_origin: "local:acestep-mps".to_string(),
            model_revision: "ace-step".to_string(),
            status: "ready".to_string(),
            progress_pct: 100,
            phase: "ready".to_string(),
            error_message: None,
            external_job_id: None,
            file_path: Some(fp.to_string_lossy().to_string()),
            audio_format: "wav".to_string(),
            file_bytes: bytes.len() as i64,
            sha256: Some(compute_bytes_sha256(bytes)),
            peaks_hex: Some("aa".to_string()),
            qa_json: None,
            approved: true,
            published_track_id: Some("trk_info".to_string()),
            review_status: Some("approved".to_string()),
            published_visibility: Some("social_library".to_string()),
            review_note: Some("OK".to_string()),
            reviewed_at: Some(now.clone()),
            verified_at: Some(now.clone()),
            verified_account_id: Some("usr_secret_123".to_string()),
            deleted_at: None,
            style_match_json: None,
            take_role: "main".to_string(),
            branch_name: None,
            user_notes: None,
            rating: None,
            color_label: None,
            revision_of_track_id: None,
            original_file_path: None,
            source_origin_kind: "generated".to_string(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        db.insert_take(&mk_take("orig_t1", None, &f1, b1)).unwrap();
        db.insert_take(&mk_take("orig_t2", Some("orig_t1"), &f2, b2)).unwrap();
        db.save_session_style_dna(&sess.id, r#"{"enabled":true,"anchor_take_ids":["orig_t1"]}"#).unwrap();
        db.insert_cut(&TakeCutRecord {
            id: "orig_c1".to_string(),
            parent_take_id: "orig_t1".to_string(),
            label: "Cut 15s".to_string(),
            start_sec: 0.0,
            duration_sec: 15,
            duration_bucket: "short_15".to_string(),
            fade_in_sec: 0.1,
            fade_out_sec: 0.1,
            file_path: fc.to_string_lossy().to_string(),
            file_bytes: bc.len() as i64,
            sha256: compute_bytes_sha256(bc),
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

        let archive_path = root.join("backup.lsstudio.tar");
        let exp = export_backup(&db, &media, &sess.id, false, &archive_path).unwrap();
        assert_eq!(exp.take_count, 2);
        assert_eq!(exp.cut_count, 1);

        // Restore into a fresh DB on another media root
        let db2 = StudioDb::open_in_memory().unwrap();
        let media2 = root.join("media2");
        fs::create_dir_all(&media2).unwrap();
        let restored = restore_backup(&db2, &media2, &archive_path).unwrap();
        assert_eq!(restored.title, "Příběh 1925 • žluťoučký kůň");
        assert_ne!(restored.id, sess.id);

        let rtakes = db2.list_takes(Some(&restored.id)).unwrap();
        assert_eq!(rtakes.len(), 2);
        let root_take = rtakes.iter().find(|t| t.parent_take_id.is_none()).unwrap();
        let child_take = rtakes.iter().find(|t| t.parent_take_id.is_some()).unwrap();
        assert_eq!(child_take.parent_take_id.as_deref(), Some(root_take.id.as_str()));
        assert_ne!(root_take.id, "orig_t1");
        assert!(root_take.verified_account_id.is_none());
        assert_eq!(
            compute_bytes_sha256(&fs::read(root_take.file_path.as_deref().unwrap()).unwrap()),
            compute_bytes_sha256(b1)
        );
        let dna: serde_json::Value =
            serde_json::from_str(restored.style_dna_json.as_deref().unwrap()).unwrap();
        assert_eq!(dna["anchor_take_ids"][0].as_str(), Some(root_take.id.as_str()));

        let rcuts = db2.list_cuts(&root_take.id).unwrap();
        assert_eq!(rcuts.len(), 1);
        assert_eq!(
            compute_bytes_sha256(&fs::read(&rcuts[0].file_path).unwrap()),
            compute_bytes_sha256(bc)
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn restore_rejects_path_traversal_and_corrupted_checksum() {
        let root = std::env::temp_dir().join(format!("ls_backup_sec_{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let db = StudioDb::open_in_memory().unwrap();

        // 1. Corrupt manifest checksum check
        let bad_tar = root.join("bad_sha.tar");
        let manifest = BackupManifest {
            format_version: 1,
            app_version: "1.0.0".to_string(),
            created_at: Utc::now().to_rfc3339(),
            session_title: "Bad".to_string(),
            session_description: String::new(),
            style_dna_json: None,
            pinned_video_archive_path: None,
            pinned_video_duration_sec: None,
            takes: vec![],
            cuts: vec![],
            files: vec![BackupFileEntry {
                archive_path: "media/takes/t0000.wav".to_string(),
                sha256: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
                bytes: 5,
            }],
            take_edit_states: vec![],
            mixer_states: vec![],
            video_timeline_json: None,
            extra_refs: vec![],
            voice_profiles: vec![],
            speech_projects: vec![],
            pronunciation_rules: vec![],
        };
        {
            let mut out = File::create(&bad_tar).unwrap();
            write_tar_entry(&mut out, "manifest.json", &serde_json::to_vec(&manifest).unwrap()).unwrap();
            write_tar_entry(&mut out, "media/takes/t0000.wav", b"hello").unwrap();
            out.write_all(&[0u8; 1024]).unwrap();
        }
        let err = restore_backup(&db, &root, &bad_tar).unwrap_err();
        assert!(err.contains("checksum"));

        // 2. Path traversal entry rejected
        assert!(validate_archive_entry_path("../evil.wav").is_err());
        assert!(validate_archive_entry_path("/etc/passwd").is_err());
        assert!(validate_archive_entry_path("a\\b.wav").is_err());
        assert!(validate_archive_entry_path("media/takes/t0000.wav").is_ok());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn backup_roundtrip_includes_originals_stems_edit_mixer_timeline_and_rejects_missing_media() {
        let root = std::env::temp_dir().join(format!("ls_backup_full_{}", Uuid::new_v4()));
        let media = root.join("media");
        fs::create_dir_all(&media).unwrap();
        let db = StudioDb::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();

        let sess = db.create_session("Full Backup", "desc", None).unwrap();
        let sess_dir = media.join(&sess.id);
        let stems_dir = sess_dir.join("stems").join("t_imp").join("htdemucs").join("src");
        fs::create_dir_all(&stems_dir).unwrap();
        let f_wav = sess_dir.join("t_imp.wav");
        let f_orig = sess_dir.join("orig.flac");
        let f_stem = stems_dir.join("drums.wav");
        fs::write(&f_wav, b"RIFF_WAV_DATA").unwrap();
        fs::write(&f_orig, b"FLAC_ORIGINAL_DATA").unwrap();
        fs::write(&f_stem, b"RIFF_STEM_DRUMS").unwrap();

        db.insert_take(&TakeRecord {
            id: "t_imp".to_string(),
            session_id: sess.id.clone(),
            parent_take_id: None,
            title_en: "Imported".to_string(),
            title_cs: "Import".to_string(),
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
            file_path: Some(f_wav.to_string_lossy().to_string()),
            audio_format: "wav".to_string(),
            file_bytes: 13,
            sha256: Some(compute_bytes_sha256(b"RIFF_WAV_DATA")),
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
            rating: Some(5),
            color_label: None,
            revision_of_track_id: None,
            original_file_path: Some(f_orig.to_string_lossy().to_string()),
            source_origin_kind: "imported".to_string(),
            created_at: now.clone(),
            updated_at: now,
        }).unwrap();

        db.save_take_edit_state("t_imp", r#"{"gain_db":1.5}"#).unwrap();
        let mixer_json = serde_json::json!({
            "channels": [{ "id": "ch1", "file_path": f_stem.to_string_lossy() }],
            "master_gain_db": -1.0
        })
        .to_string();
        db.save_mixer_state(&sess.id, Some("t_imp"), &mixer_json).unwrap();
        let timeline_json = serde_json::json!({
            "video_path": "",
            "clips": [{ "id": "c1", "take_id": "t_imp", "file_path": f_wav.to_string_lossy() }]
        })
        .to_string();
        db.save_video_timeline(&sess.id, &timeline_json).unwrap();

        let prev = preview_backup(&db, &media, &sess.id, false).unwrap();
        assert_eq!(prev.original_file_count, 1);
        assert_eq!(prev.stem_file_count, 1);
        assert_eq!(prev.edit_state_count, 1);
        assert_eq!(prev.mixer_state_count, 1);
        assert!(prev.has_video_timeline);
        assert!(prev.missing_files.is_empty());

        let archive = root.join("full.tar");
        export_backup(&db, &media, &sess.id, false, &archive).unwrap();

        // Missing file must be rejected cleanly
        fs::remove_file(&f_orig).unwrap();
        let prev_missing = preview_backup(&db, &media, &sess.id, false).unwrap();
        assert_eq!(prev_missing.missing_files.len(), 1);
        let err = export_backup(&db, &media, &sess.id, false, &root.join("fail.tar")).unwrap_err();
        assert!(err.contains("BACKUP_MISSING_MEDIA"));

        // Restore full archive into fresh DB & media root
        let db2 = StudioDb::open_in_memory().unwrap();
        let media2 = root.join("media2");
        fs::create_dir_all(&media2).unwrap();
        let restored = restore_backup(&db2, &media2, &archive).unwrap();
        let rtakes = db2.list_takes(Some(&restored.id)).unwrap();
        assert_eq!(rtakes.len(), 1);
        let rt = &rtakes[0];
        let orig_restored = rt.original_file_path.as_deref().unwrap();
        assert!(orig_restored.starts_with(&media2.to_string_lossy().to_string()));
        assert_eq!(fs::read(orig_restored).unwrap(), b"FLAC_ORIGINAL_DATA");
        assert_eq!(db2.get_take_edit_state(&rt.id).unwrap().as_deref(), Some(r#"{"gain_db":1.5}"#));
        let rm_raw = db2.get_mixer_state(&restored.id, Some(&rt.id)).unwrap().unwrap();
        let rm: serde_json::Value = serde_json::from_str(&rm_raw).unwrap();
        let r_stem = rm["channels"][0]["file_path"].as_str().unwrap();
        assert!(r_stem.starts_with(&media2.to_string_lossy().to_string()));
        assert_eq!(fs::read(r_stem).unwrap(), b"RIFF_STEM_DRUMS");
        let rvt_raw = db2.get_video_timeline(&restored.id).unwrap().unwrap();
        let rvt: serde_json::Value = serde_json::from_str(&rvt_raw).unwrap();
        assert_eq!(rvt["clips"][0]["take_id"].as_str(), Some(rt.id.as_str()));
        assert_eq!(rvt["clips"][0]["file_path"].as_str(), rt.file_path.as_deref());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn backup_rejects_missing_timeline_clip_and_bundles_cross_ref_when_present() {
        let root = std::env::temp_dir().join(format!("ls_backup_xref_{}", Uuid::new_v4()));
        let media = root.join("media");
        fs::create_dir_all(&media).unwrap();
        let db = StudioDb::open_in_memory().unwrap();
        let sess_b = db.create_session("B", "", None).unwrap();

        let ext_dir = root.join("other");
        fs::create_dir_all(&ext_dir).unwrap();
        let ext_clip = ext_dir.join("clip_from_a.wav");
        fs::write(&ext_clip, b"EXTERNAL_CLIP_BYTES").unwrap();

        let vt = serde_json::json!({
            "video_path": "",
            "clips": [{ "id": "c1", "take_id": "t_a", "file_path": ext_clip.to_string_lossy() }]
        })
        .to_string();
        db.save_video_timeline(&sess_b.id, &vt).unwrap();

        // When present, backup bundles it into media/refs/ and remaps cleanly on restore
        let prev = preview_backup(&db, &media, &sess_b.id, false).unwrap();
        assert!(prev.missing_files.is_empty());
        let archive = root.join("b.tar");
        export_backup(&db, &media, &sess_b.id, false, &archive).unwrap();

        // Remove original external file BEFORE restore to prove restored backup is self-contained
        fs::remove_file(&ext_clip).unwrap();

        // Now backup of B MUST fail loudly because the timeline reference is missing!
        let prev_missing = preview_backup(&db, &media, &sess_b.id, false).unwrap();
        assert_eq!(prev_missing.missing_files.len(), 1);
        let err = export_backup(&db, &media, &sess_b.id, false, &root.join("fail.tar")).unwrap_err();
        assert!(err.contains("BACKUP_MISSING_MEDIA"));

        let db2 = StudioDb::open_in_memory().unwrap();
        let media2 = root.join("media2");
        fs::create_dir_all(&media2).unwrap();
        let restored = restore_backup(&db2, &media2, &archive).unwrap();
        let rvt_raw = db2.get_video_timeline(&restored.id).unwrap().unwrap();
        let rvt: serde_json::Value = serde_json::from_str(&rvt_raw).unwrap();
        let restored_clip = rvt["clips"][0]["file_path"].as_str().unwrap();
        assert_eq!(rvt["clips"][0]["take_id"].as_str(), Some(""));
        assert!(restored_clip.starts_with(&media2.to_string_lossy().to_string()));
        assert_eq!(fs::read(restored_clip).unwrap(), b"EXTERNAL_CLIP_BYTES");

        let _ = fs::remove_dir_all(&root);
    }
}
