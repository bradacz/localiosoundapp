use crate::audio::compute_bytes_sha256;
use crate::db::{SessionRecord, StudioDb, TakeCutRecord, TakeRecord};
use crate::voice::SpeechTakeHistoryEntry;
use crate::voice_db::{
    PronunciationRuleRecord, SpeechChapterRecord, SpeechProjectRecord, SpeechSegmentRecord,
    VoiceProfileRecord,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const BACKUP_FORMAT_VERSION: u32 = 3;
const MEDIA_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const MANIFEST_LIMIT: u64 = 64 * 1024 * 1024;

fn check_size(name: &str, size: u64) -> Result<(), String> {
    if name == "manifest.json" && size > MANIFEST_LIMIT {
        return Err("Backup manifest exceeds 64 MiB.".into());
    }
    if size > MEDIA_LIMIT {
        return Err(format!("BACKUP_FILE_TOO_LARGE: {name} exceeds 2 GiB."));
    }
    Ok(())
}

fn tar_entry_size(size: u64) -> u64 {
    512 + size.div_ceil(512) * 512
}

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
pub struct BackupPreviewFile {
    pub archive_path: String,
    pub source_name: Option<String>,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPreview {
    pub include_voice_studio: bool,
    pub voice_profiles: Vec<String>,
    pub speech_projects: Vec<String>,
    pub speech_segment_count: usize,
    pub excluded_reference_count: usize,
    pub pronunciation_rule_count: usize,
    pub files: Vec<BackupPreviewFile>,
    pub preview_id: String,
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

fn validate_tar_entry(name: &str, size: u64) -> Result<(), String> {
    validate_archive_entry_path(name)?;
    if name.len() > 100 {
        return Err(format!("Archive path exceeds POSIX tar limit (100 bytes): {name}"));
    }
    check_size(name, size)
}

fn write_tar_header<W: Write>(w: &mut W, name: &str, size: u64) -> Result<(), String> {
    validate_tar_entry(name, size)?;
    let name_bytes = name.as_bytes();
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

// Copy exactly one entry without allocating a buffer proportional to its size.
fn copy_hashed(input: &mut File, out: &mut File, mut remaining: u64) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buf = [0; 65536];
    while remaining > 0 {
        let n = remaining.min(buf.len() as u64) as usize;
        input.read_exact(&mut buf[..n]).map_err(|e| format!("Cannot read backup media: {e}"))?;
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| format!("Cannot write backup media: {e}"))?;
        remaining -= n as u64;
    }
    Ok(hex::encode(hasher.finalize()))
}

struct TarArchive {
    file: File,
    // offset and length, never the media bytes
    entries: HashMap<String, (u64, u64)>,
}

impl TarArchive {
    fn open(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| format!("Cannot open backup archive: {e}"))?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        let mut entries = HashMap::new();
        let mut offset = 0;
        let mut header = [0; 512];
        while offset < len {
            file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
            file.read_exact(&mut header).map_err(|e| format!("Truncated tar header: {e}"))?;
            if header.iter().all(|&b| b == 0) {
                break;
            }
            let name_end = header[..100].iter().position(|&b| b == 0).unwrap_or(100);
            let name = std::str::from_utf8(&header[..name_end])
                .map_err(|_| "Invalid UTF-8 tar entry name".to_string())?;
            let size = parse_octal_field(&header[124..136])?;
            validate_tar_entry(name, size)?;
            if entries.insert(name.into(), (offset + 512, size)).is_some() {
                return Err(format!("Duplicate archive entry rejected: {name}"));
            }
            offset += tar_entry_size(size);
            if offset > len {
                return Err(format!("Truncated backup archive at '{name}'"));
            }
        }
        Ok(Self { file, entries })
    }

    fn manifest(&mut self) -> Result<BackupManifest, String> {
        let &(offset, size) = self.entries.get("manifest.json")
            .ok_or_else(|| "Backup archive is missing manifest.json.".to_string())?;
        self.file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
        let mut buf = vec![0; size as usize];
        self.file.read_exact(&mut buf).map_err(|e| e.to_string())?;
        let manifest: BackupManifest = serde_json::from_slice(&buf)
            .map_err(|e| format!("Invalid backup manifest.json: {e}"))?;
        if !(1..=BACKUP_FORMAT_VERSION).contains(&manifest.format_version) {
            return Err(format!("Unsupported backup format version {}.", manifest.format_version));
        }
        Ok(manifest)
    }

    // Only named, verified files are eligible for restoration. All paths on disk
    // are generated locally, including paths for files from older archives.
    fn stage(&mut self, files: &[BackupFileEntry], root: &Path) -> Result<StagedFiles, String> {
        let mut staged = HashMap::new();
        for (i, entry) in files.iter().enumerate() {
            let name = &entry.archive_path;
            if name == "manifest.json" || staged.contains_key(name) {
                return Err(format!("Invalid or duplicate manifest entry: {name}"));
            }
            let &(offset, size) = self.entries.get(name)
                .ok_or_else(|| format!("Backup is missing referenced file '{name}'."))?;
            if size != entry.bytes {
                return Err(format!("Backup file size mismatch for '{name}'."));
            }
            let path = root.join(format!("entry_{i}"));
            let mut out = File::create(&path).map_err(|e| e.to_string())?;
            self.file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
            if copy_hashed(&mut self.file, &mut out, size)? != entry.sha256 {
                return Err(format!("Backup checksum verification failed for '{name}'."));
            }
            staged.insert(name.clone(), (path, entry.clone()));
        }
        Ok(StagedFiles(staged))
    }
}

struct StagedFiles(HashMap<String, (PathBuf, BackupFileEntry)>);

impl StagedFiles {
    fn place(&mut self, name: &str, target: &Path) -> Result<BackupFileEntry, String> {
        let (source, entry) = self.0.remove(name)
            .ok_or_else(|| format!("Missing or unverified archive entry: {name}"))?;
        let parent = target.parent().ok_or("Missing restore directory")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        if target.exists() {
            return Err(format!("Duplicate restore target for {name}"));
        }
        fs::rename(source, target).map_err(|e| format!("Cannot restore {name}: {e}"))?;
        Ok(entry)
    }
}

#[derive(Default)]
struct RestoreDirs(Vec<PathBuf>);

impl Drop for RestoreDirs {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = fs::remove_dir_all(dir);
        }
    }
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
                let mapped = path_map.get(fp).or_else(|| path_map.get(fp.trim()));
                ch["file_path"] = serde_json::Value::String(mapped.cloned().unwrap_or_default());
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
        } else {
            // Only archive references may supply a path on the restored host.
            val["video_path"] = serde_json::Value::String(String::new());
        }
    }
    if let Some(clips) = val["clips"].as_array_mut() {
        for clip in clips {
            let restored_media = clip["file_path"]
                .as_str()
                .and_then(|path| path_map.get(path).or_else(|| path_map.get(path.trim())));
            if clip["file_path"].is_string() {
                clip["file_path"] = serde_json::Value::String(restored_media.cloned().unwrap_or_default());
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
        if p.is_symlink() {
            continue;
        } else if p.is_dir() {
            out.extend(collect_files_recursive(&p));
        } else if p.is_file() {
            out.push(p);
        }
    }
    out.sort();
    out
}

// Voice synthesis and editing use 16-bit PCM WAV. Inspect chunk boundaries
// and the format without loading potentially long takes into memory.
fn check_speech_wav(path: &Path) -> Result<(), String> {
    fn valid(file: &mut File) -> std::io::Result<bool> {
        let len = file.metadata()?.len();
        let mut header = [0; 12];
        file.read_exact(&mut header)?;
        if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
            return Ok(false);
        }
        let mut offset = 12;
        let mut frame_size = 0;
        while offset + 8 <= len {
            file.seek(SeekFrom::Start(offset))?;
            let mut chunk = [0; 8];
            file.read_exact(&mut chunk)?;
            let size = u32::from_le_bytes(chunk[4..].try_into().unwrap()) as u64;
            offset += 8 + size;
            if offset > len {
                return Ok(false);
            }
            if &chunk[..4] == b"fmt " && size >= 16 {
                let mut fmt = [0; 16];
                file.read_exact(&mut fmt)?;
                if fmt[..2] != [1, 0] || fmt[4..8] == [0; 4] || fmt[14..] != [16, 0] {
                    return Ok(false);
                }
                frame_size = u16::from_le_bytes([fmt[2], fmt[3]]) as u64 * 2;
            } else if &chunk[..4] == b"data" {
                return Ok(frame_size > 0 && size >= frame_size && size % frame_size == 0);
            }
            offset += size % 2;
        }
        Ok(false)
    }
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    if !valid(&mut file).unwrap_or(false) {
        return Err(format!("Invalid or truncated speech WAV: {}", path.display()));
    }
    Ok(())
}

#[derive(Default)]
struct MediaPlan {
    files: Vec<BackupFileEntry>,
    sources: Vec<PathBuf>,
    voice_paths: HashMap<String, String>,
    missing_files: Vec<String>,
}

impl MediaPlan {
    fn add(&mut self, source: &Path, archive_path: &str) -> Result<(), String> {
        let bytes = source.metadata().map_err(|e| e.to_string())?.len();
        // Preflight the same constraints enforced by both TAR writer and reader.
        validate_tar_entry(archive_path, bytes)?;
        self.files.push(BackupFileEntry {
            archive_path: archive_path.into(),
            sha256: "0".repeat(64), // fixed width for the exact manifest size
            bytes,
        });
        self.sources.push(source.to_owned());
        Ok(())
    }

    fn voice_media(&mut self, source: Option<&str>, stem: &str, default_ext: &str, speech: bool)
        -> Result<Option<String>, String>
    {
        let Some(source) = source.filter(|s| !s.trim().is_empty()) else {
            return Ok(None);
        };
        let path = Path::new(source);
        if !path.is_file() {
            self.missing_files.push(format!("{stem}: {source}"));
            return Ok(None);
        }
        if let Some(previous) = self.voice_paths.get(source) {
            if speech {
                check_speech_wav(path)?;
            }
            return Ok(Some(previous.clone()));
        }
        let name = format!("{stem}.{}", safe_ext(path, default_ext));
        self.add(path, &name)?;
        if speech {
            check_speech_wav(path)?;
        }
        self.voice_paths.insert(source.into(), name.clone());
        Ok(Some(name))
    }
}

struct BackupPlan {
    manifest: BackupManifest,
    sources: Vec<PathBuf>,
    preview: BackupPreview,
}

#[cfg(test)]
fn preview_backup(
    db: &StudioDb,
    media_dir: &Path,
    session_id: &str,
    include_video: bool,
) -> Result<BackupPreview, String> {
    preview_with_options(db, media_dir, session_id, include_video, false)
}

pub fn preview_with_options(
    db: &StudioDb,
    media_dir: &Path,
    session_id: &str,
    include_video: bool,
    include_voice_studio: bool,
) -> Result<BackupPreview, String> {
    Ok(plan_backup(db, media_dir, session_id, include_video, include_voice_studio)?.preview)
}

fn plan_backup(
    db: &StudioDb,
    media_dir: &Path,
    session_id: &str,
    include_video: bool,
    include_voice_studio: bool,
) -> Result<BackupPlan, String> {
    let sess = db
        .get_session(session_id)?
        .ok_or_else(|| "Projekt nebyl nalezen.".to_string())?;
    let takes = db.list_takes(Some(session_id))?;

    let mut media = MediaPlan::default();
    let mut take_entries: Vec<BackupTakeEntry> = Vec::new();
    let mut cut_entries: Vec<BackupCutEntry> = Vec::new();
    let mut take_edit_states: Vec<BackupTakeEditState> = Vec::new();
    let mut host_to_archive: HashMap<String, String> = HashMap::new();

    for (t_idx, mut take) in takes.into_iter().enumerate() {
        let old_id = take.id.clone();
        let old_parent_take_id = take.parent_take_id.clone();
        let mut archive_path = None;
        if let Some(fp) = take.file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(fp);
            if p.is_file() {
                let ext = safe_ext(p, "wav");
                let ap = format!("media/takes/t{t_idx:04}.{ext}");
                media.add(p, &ap)?;
                host_to_archive.insert(fp.to_string(), ap.clone());
                archive_path = Some(ap);
            } else {
                media.missing_files.push(format!("take:{}: {fp}", take.title_en));
            }
        }

        let mut original_archive_path = None;
        if let Some(orig) = take.original_file_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let p = Path::new(orig);
            if p.is_file() {
                let ext = safe_ext(p, "flac");
                let ap = format!("media/originals/t{t_idx:04}.{ext}");
                media.add(p, &ap)?;
                host_to_archive.insert(orig.to_string(), ap.clone());
                original_archive_path = Some(ap);
            } else {
                media.missing_files.push(format!("original:{}: {orig}", take.title_en));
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
                let mut final_ap = ap;
                let mut index = s_idx;
                while media.files.iter().any(|f| f.archive_path.eq_ignore_ascii_case(&final_ap)) {
                    let ext = safe_ext(&sp, "wav");
                    final_ap = format!("{prefix}s{index:02}.{ext}");
                    index += 1;
                }
                media.add(&sp, &final_ap)?;
                host_to_archive.insert(sp.to_string_lossy().to_string(), final_ap.clone());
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
                media.missing_files.push(format!("cut:{}: {}", cut.label, cut.file_path));
                continue;
            }
            let ext = safe_ext(p, "wav");
            let ap = format!("media/cuts/t{t_idx:04}_c{c_idx:03}.{ext}");
            media.add(p, &ap)?;
            host_to_archive.insert(cut.file_path.clone(), ap.clone());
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
                let ext = safe_ext(p, "mp4");
                let ap = format!("media/video/source.{ext}");
                media.add(p, &ap)?;
                host_to_archive.insert(vp.to_string(), ap.clone());
                pinned_video_archive_path = Some(ap);
                included_video = true;
            } else {
                media.missing_files.push(format!("video: {vp}"));
            }
        }
    }

    let mut extra_refs = Vec::new();
    let mut excluded_reference_count = 0;
    let media_root = media_dir.canonicalize().unwrap_or_else(|_| media_dir.to_owned());
    let restored_refs = media_root.join(session_id).join("refs");
    // Mixer channels can reference session media and previously restored refs.
    // Only the timeline supports standalone external audio clips. Neither may
    // pull files out of other sessions or the private Voice Studio folders.
    let mut filter_references = |raw: &str, key: &str, external_clips: bool| -> Result<String, String> {
        let mut state: serde_json::Value = serde_json::from_str(raw)
            .map_err(|e| format!("Invalid backup state ({key}): {e}"))?;
        if let Some(rows) = state[key].as_array_mut() {
            for row in std::mem::take(rows) {
                let fp = row["file_path"].as_str().unwrap_or("").trim();
                if fp.is_empty() || host_to_archive.contains_key(fp) {
                    rows.push(row);
                    continue;
                }
                let path = Path::new(fp);
                let resolved = path.canonicalize().unwrap_or_else(|_| path.to_owned());
                let ext = safe_ext(path, "");
                let audio = matches!(ext.as_str(), "wav" | "flac" | "aif" | "aiff" | "mp3"
                    | "ogg" | "opus" | "m4a" | "aac" | "wma");
                let local_ref = resolved.parent() == Some(restored_refs.as_path());
                let external = external_clips && !resolved.starts_with(&media_root);
                if !audio || !(local_ref || external) {
                    excluded_reference_count += 1;
                    continue;
                }
                if !path.is_file() {
                    media.missing_files.push(format!("timeline_or_mixer_ref: {fp}"));
                    continue;
                }
                let filename = format!("r{:04}.{ext}", extra_refs.len());
                let archive_path = format!("media/refs/{filename}");
                media.add(path, &archive_path)?;
                host_to_archive.insert(fp.into(), archive_path.clone());
                extra_refs.push(BackupRefEntry { archive_path, filename });
                rows.push(row);
            }
        }
        serde_json::to_string(&state).map_err(|e| e.to_string())
    };
    let mut mixer_states_raw = db.list_mixer_states_for_session(session_id)?;
    for (_, raw) in &mut mixer_states_raw {
        *raw = filter_references(raw, "channels", false)?;
    }
    let vt_raw_opt = db.get_video_timeline(session_id)?
        .map(|raw| filter_references(&raw, "clips", true)).transpose()?;

    let mixer_states: Vec<BackupMixerState> = mixer_states_raw
        .into_iter()
        .map(|(old_tid, raw)| BackupMixerState {
            old_take_id: old_tid,
            state_json: rewrite_mixer_state_paths(&raw, &host_to_archive),
        })
        .collect();

    let video_timeline_json = vt_raw_opt
        .map(|raw| rewrite_video_timeline_paths(&raw, &host_to_archive, None, None));

    // Voice Studio is global, independent of the selected music session.
    // V3 stores only archive-relative references, never paths on the host.
    let mut voice_profiles = Vec::new();
    let mut speech_projects = Vec::new();
    let mut pronunciation_rules = Vec::new();
    if include_voice_studio {
        pronunciation_rules = db.list_pronunciation_rules(None)?;
        for (i, mut profile) in db.list_voice_profiles()?.into_iter()
            .filter(|v| v.kind != "preset").enumerate()
        {
            let archive_ref_wav_path = media.voice_media(
                profile.prepared_ref_wav_path.as_deref(), &format!("voices/vp_{i:03}"), "wav", false,
            )?;
            profile.sample_paths_json = "[]".into();
            profile.prepared_ref_wav_path = None;
            profile.checkpoint_path = None;
            voice_profiles.push(BackupVoiceProfileEntry { archive_ref_wav_path, record: profile });
        }
        for (i, mut project) in db.list_speech_projects()?.into_iter().enumerate() {
            let chapters = db.list_speech_chapters(&project.id)?;
            let mut segments = db.list_speech_segments(&project.id)?;
            pronunciation_rules.extend(db.list_pronunciation_rules(Some(&project.id))?
                .into_iter().filter(|r| r.project_id.as_ref() == Some(&project.id)));
            let base = format!("speech/p{i:04}");
            project.source_video_path = media.voice_media(
                project.source_video_path.as_deref(), &format!("{base}/video"), "mp4", false,
            )?;
            project.source_vocals_path = media.voice_media(
                project.source_vocals_path.as_deref(), &format!("{base}/vocals"), "wav", false,
            )?;
            project.source_me_path = media.voice_media(
                project.source_me_path.as_deref(), &format!("{base}/me"), "wav", false,
            )?;
            for (j, seg) in segments.iter_mut().enumerate() {
                let stem = format!("{base}/s{j:05}");
                if seg.audio_path.as_deref().is_none_or(|p| p.trim().is_empty())
                    && matches!(seg.status.as_str(), "ready" | "approved" | "qa_warning")
                {
                    media.missing_files.push(format!("{} / {}", project.title, seg.id));
                }
                seg.audio_path = media.voice_media(seg.audio_path.as_deref(), &stem, "wav", true)?;
                let mut history: Vec<SpeechTakeHistoryEntry> = serde_json::from_str(&seg.take_history_json)
                    .map_err(|e| format!("Invalid speech history for {}: {e}", seg.id))?;
                for (k, take) in history.iter_mut().enumerate() {
                    let archived = media.voice_media(
                        Some(&take.audio_path), &format!("{stem}_t{k:03}"), "wav", true,
                    )?;
                    if take.audio_path.trim().is_empty() {
                        media.missing_files.push(format!("{stem}_t{k:03}"));
                    }
                    take.audio_path = archived.unwrap_or_default();
                }
                seg.take_history_json = serde_json::to_string(&history).map_err(|e| e.to_string())?;
            }
            speech_projects.push(BackupSpeechProjectBundle { project, chapters, segments });
        }
    }

    let manifest = BackupManifest {
        format_version: if include_voice_studio { BACKUP_FORMAT_VERSION } else { 2 },
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        // Fixed-width timestamp so preview size and scope are stable across calls.
        created_at: "1970-01-01T00:00:00Z".into(),
        session_title: sess.title,
        session_description: sess.description,
        style_dna_json: sess.style_dna_json,
        pinned_video_archive_path,
        pinned_video_duration_sec: if included_video { sess.pinned_video_duration_sec } else { None },
        takes: take_entries,
        cuts: cut_entries,
        files: media.files,
        take_edit_states,
        mixer_states,
        video_timeline_json,
        extra_refs,
        voice_profiles,
        speech_projects,
        pronunciation_rules,
    };
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    check_size("manifest.json", bytes.len() as u64)?;
    let estimated_bytes = 1024 + tar_entry_size(bytes.len() as u64)
        + manifest.files.iter().map(|f| tar_entry_size(f.bytes)).sum::<u64>();
    let mut scope = Sha256::new();
    scope.update(&bytes);
    for source in &media.sources {
        scope.update(source.as_os_str().as_encoded_bytes());
        scope.update([0]);
        if let Ok(time) = source.metadata().and_then(|m| m.modified()) {
            if let Ok(delta) = time.duration_since(std::time::UNIX_EPOCH) {
                scope.update(delta.as_nanos().to_le_bytes());
            }
        }
    }
    let preview = BackupPreview {
        session_id: sess.id,
        session_title: manifest.session_title.clone(),
        take_count: manifest.takes.len(),
        cut_count: manifest.cuts.len(),
        has_video: sess.pinned_video_path.is_some(),
        include_video,
        estimated_bytes,
        excluded_sensitive: vec![
            "API keys & OS keychain secrets".into(),
            "Account tokens & email".into(),
            "Local provider URLs".into(),
            "Active upload queue jobs".into(),
            "Voice training data & checkpoints".into(),
        ],
        missing_files: media.missing_files,
        excluded_reference_count,
        original_file_count: manifest.takes.iter().filter(|t| t.original_archive_path.is_some()).count(),
        stem_file_count: manifest.takes.iter().map(|t| t.stems.len()).sum(),
        edit_state_count: manifest.take_edit_states.len(),
        mixer_state_count: manifest.mixer_states.len(),
        has_video_timeline: manifest.video_timeline_json.is_some(),
        include_voice_studio,
        voice_profiles: manifest.voice_profiles.iter().map(|v| v.record.name.clone()).collect(),
        speech_projects: manifest.speech_projects.iter().map(|p| p.project.title.clone()).collect(),
        speech_segment_count: manifest.speech_projects.iter().map(|p| p.segments.len()).sum(),
        pronunciation_rule_count: manifest.pronunciation_rules.len(),
        files: std::iter::once(BackupPreviewFile {
            archive_path: "manifest.json".into(),
            source_name: None,
            bytes: bytes.len() as u64,
        }).chain(manifest.files.iter().zip(&media.sources).map(|(entry, source)| BackupPreviewFile {
            archive_path: entry.archive_path.clone(),
            source_name: source.file_name().map(|name| name.to_string_lossy().to_string()),
            bytes: entry.bytes,
        })).collect(),
        preview_id: hex::encode(scope.finalize()),
    };
    Ok(BackupPlan { manifest, sources: media.sources, preview })
}

#[cfg(test)]
pub fn export_backup(
    db: &StudioDb,
    media_dir: &Path,
    session_id: &str,
    include_video: bool,
    output_path: &Path,
) -> Result<BackupExportResult, String> {
    export_with_options(db, media_dir, session_id, include_video, false, None, output_path)
}

pub fn export_with_options(
    db: &StudioDb,
    media_dir: &Path,
    session_id: &str,
    include_video: bool,
    include_voice_studio: bool,
    preview_id: Option<&str>,
    output_path: &Path,
) -> Result<BackupExportResult, String> {
    let BackupPlan { mut manifest, sources, preview } =
        plan_backup(db, media_dir, session_id, include_video, include_voice_studio)?;
    if !preview.missing_files.is_empty() {
        return Err(format!("BACKUP_MISSING_MEDIA: Cannot create complete backup: {}",
            preview.missing_files.join(", ")));
    }
    if (include_voice_studio || preview_id.is_some()) && preview_id != Some(&preview.preview_id) {
        return Err("BACKUP_PREVIEW_CHANGED: Review the backup contents again.".into());
    }
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create backup output dir: {e}"))?;
    }
    let tmp_path = output_path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let mut out = File::create_new(&tmp_path).map_err(|e| format!("Cannot create backup: {e}"))?;
    let result = (|| -> Result<String, String> {
        // Reserve the first entry and fill it in after hashing each file as it is copied.
        let first_media = tar_entry_size(preview.files[0].bytes);
        out.seek(SeekFrom::Start(first_media)).map_err(|e| e.to_string())?;
        for (entry, path) in manifest.files.iter_mut().zip(&sources) {
            let mut source = File::open(path).map_err(|e| format!("Cannot read backup source: {e}"))?;
            write_tar_header(&mut out, &entry.archive_path, entry.bytes)?;
            entry.sha256 = copy_hashed(&mut source, &mut out, entry.bytes)?;
            if source.metadata().map_err(|e| e.to_string())?.len() != entry.bytes {
                return Err("Backup media changed during export.".into());
            }
            let pad = (tar_entry_size(entry.bytes) - 512 - entry.bytes) as usize;
            out.write_all(&[0; 512][..pad]).map_err(|e| e.to_string())?;
        }
        out.write_all(&[0; 1024]).map_err(|e| e.to_string())?;
        manifest.created_at = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        if tar_entry_size(bytes.len() as u64) != first_media {
            return Err("Backup manifest changed during export.".into());
        }
        out.rewind().map_err(|e| e.to_string())?;
        write_tar_entry(&mut out, "manifest.json", &bytes)?;
        out.sync_all().map_err(|e| format!("Cannot flush backup: {e}"))?;
        drop(out);
        fs::rename(&tmp_path, output_path).map_err(|e| format!("Cannot commit backup: {e}"))?;
        Ok(compute_bytes_sha256(&bytes))
    })();
    let manifest_sha256 = result.inspect_err(|_| {
        let _ = fs::remove_file(&tmp_path);
    })?;
    Ok(BackupExportResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: preview.estimated_bytes,
        take_count: manifest.takes.len(),
        cut_count: manifest.cuts.len(),
        included_video: manifest.pinned_video_archive_path.is_some(),
        manifest_sha256,
    })
}

pub fn restore_backup(
    db: &StudioDb,
    media_dir: &Path,
    archive_path: &Path,
) -> Result<SessionRecord, String> {
    let mut archive = TarArchive::open(archive_path)?;
    let manifest = archive.manifest()?;
    let staging_dir = media_dir.join(format!("restore_tmp_{}", Uuid::new_v4()));
    fs::create_dir_all(&staging_dir).map_err(|e| e.to_string())?;
    let _staging = RestoreDirs(vec![staging_dir.clone()]);
    let mut entries = archive.stage(&manifest.files, &staging_dir)?;

    // All files are verified. Keep the new rows invisible until all remapping
    // succeeds, and roll back both the rows and their media on a failed restore.
    let tx = db.conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let restored_title = if manifest.session_title.trim().is_empty() {
        "Restored Project"
    } else {
        &manifest.session_title
    };
    let new_sess = db.create_session(restored_title, &manifest.session_description, None)?;
    let final_dir = media_dir.join(&new_sess.id);
    fs::create_dir(&final_dir).map_err(|e| e.to_string())?;
    let mut rollback = RestoreDirs(vec![final_dir.clone()]);
    let take_id_map: HashMap<String, String> = manifest.takes.iter()
        .map(|t| (t.old_id.clone(), format!("take_{}", Uuid::new_v4()))).collect();
    let mut archive_to_final = HashMap::new();
    let mut place = |name: &str, target: PathBuf| -> Result<(String, BackupFileEntry), String> {
        let entry = entries.place(name, &target)?;
        let path = target.to_string_lossy().to_string();
        archive_to_final.insert(name.to_string(), path.clone());
        Ok((path, entry))
    };
    for t in &manifest.takes {
        let mut rec = t.record.clone();
        let new_id = &take_id_map[&t.old_id];
        rec.id = new_id.clone();
        rec.session_id = new_sess.id.clone();
        rec.parent_take_id = t.old_parent_take_id.as_ref().and_then(|id| take_id_map.get(id).cloned());
        for source in &mut rec.mix_sources {
            source.take_id = source.take_id.as_ref().and_then(|id| take_id_map.get(id).cloned());
        }
        rec.file_path = None;
        rec.original_file_path = None;
        rec.deleted_at = None;
        rec.verified_at = None;
        rec.verified_account_id = None;
        rec.published_track_id = t.published_info.track_id.clone();
        rec.review_status = t.published_info.review_status.clone();
        rec.published_visibility = t.published_info.visibility.clone();
        rec.review_note = t.published_info.review_note.clone();
        rec.reviewed_at = t.published_info.reviewed_at.clone();

        if let Some(ap) = &t.archive_path {
            let ext = safe_ext(Path::new(ap), "wav");
            let (path, entry) = place(ap, final_dir.join(format!("{new_id}.{ext}")))?;
            rec.file_path = Some(path);
            rec.file_bytes = entry.bytes as i64;
            rec.sha256 = Some(entry.sha256);
        }
        if let Some(ap) = &t.original_archive_path {
            let ext = safe_ext(Path::new(ap), "flac");
            let target = final_dir.join("originals").join(format!("{new_id}.{ext}"));
            rec.original_file_path = Some(place(ap, target)?.0);
        }
        for stem in &t.stems {
            let name = safe_stem_filename(&stem.filename, 100);
            place(&stem.archive_path, final_dir.join("stems").join(new_id).join(name))?;
        }
        db.insert_take(&rec)?;
    }
    for c in &manifest.cuts {
        let new_parent = take_id_map.get(&c.old_parent_take_id)
            .ok_or("Missing parent for restored cut")?;
        let new_cut_id = format!("cut_{}", Uuid::new_v4());
        let ext = safe_ext(Path::new(&c.archive_path), "wav");
        let target = final_dir.join("cuts").join(format!("{new_cut_id}.{ext}"));
        let (path, entry) = place(&c.archive_path, target)?;
        let mut rec = c.record.clone();
        rec.id = new_cut_id;
        rec.parent_take_id = new_parent.clone();
        rec.file_path = path;
        rec.file_bytes = entry.bytes as i64;
        rec.sha256 = entry.sha256;
        rec.deleted_at = None;
        rec.verified_at = None;
        rec.verified_account_id = None;
        rec.published_track_id = c.published_info.track_id.clone();
        rec.review_status = c.published_info.review_status.clone();
        rec.published_visibility = c.published_info.visibility.clone();
        rec.review_note = c.published_info.review_note.clone();
        rec.reviewed_at = c.published_info.reviewed_at.clone();
        db.insert_cut(&rec)?;
    }
    for r in &manifest.extra_refs {
        let name = safe_stem_filename(&r.filename, 64);
        place(&r.archive_path, final_dir.join("refs").join(name))?;
    }
    let mut restored_video_final = None;
    if let Some(ap) = &manifest.pinned_video_archive_path {
        let ext = safe_ext(Path::new(ap), "mp4");
        let (path, _) = place(ap, final_dir.join(format!("video.{ext}")))?;
        db.update_session(&new_sess.id, None, None, None, Some(Some(&path)),
            Some(manifest.pinned_video_duration_sec))?;
        restored_video_final = Some(path);
    }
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
                db.save_session_style_dna(&new_sess.id, &js)?;
            }
        }
    }

    for es in &manifest.take_edit_states {
        if let Some(new_tid) = take_id_map.get(&es.old_take_id) {
            db.save_take_edit_state(new_tid, &es.state_json)?;
        }
    }

    for ms in &manifest.mixer_states {
        let new_tid = ms
            .old_take_id
            .as_deref()
            .and_then(|old| take_id_map.get(old).map(String::as_str));
        let remapped = rewrite_mixer_state_paths(&ms.state_json, &archive_to_final);
        db.save_mixer_state(&new_sess.id, new_tid, &remapped)?;
    }

    if let Some(ref vt_raw) = manifest.video_timeline_json {
        let remapped = rewrite_video_timeline_paths(
            vt_raw,
            &archive_to_final,
            Some(&take_id_map),
            restored_video_final.as_deref(),
        );
        db.save_video_timeline(&new_sess.id, &remapped)?;
    }

    if !manifest.voice_profiles.is_empty() || !manifest.speech_projects.is_empty() {
        // These projects survive deletion of the independently restored music session.
        let speech_dir = media_dir.join("speech").join(format!("restored_{}", Uuid::new_v4()));
        fs::create_dir_all(&speech_dir).map_err(|e| e.to_string())?;
        rollback.0.push(speech_dir.clone());
        restore_voice_studio(db, &manifest, &mut entries, &speech_dir)?;
    } else {
        restore_rules(db, &manifest.pronunciation_rules, &HashMap::new())?;
    }

    let restored = db.get_session(&new_sess.id)?
        .ok_or_else(|| "Restored session could not be loaded.".to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    rollback.0.clear();
    Ok(restored)
}

fn restore_rules(
    db: &StudioDb,
    rules: &[PronunciationRuleRecord],
    projects: &HashMap<String, String>,
) -> Result<(), String> {
    for rule in rules {
        let mut r = rule.clone();
        r.id = format!("pr_{}", Uuid::new_v4().simple());
        if let Some(id) = &rule.project_id {
            r.project_id = Some(projects.get(id).ok_or("Unknown pronunciation project")?.clone());
        }
        db.upsert_pronunciation_rule(&r)?;
    }
    Ok(())
}

fn restore_voice_studio(
    db: &StudioDb,
    manifest: &BackupManifest,
    entries: &mut StagedFiles,
    root: &Path,
) -> Result<(), String> {
    let mut restored_paths: HashMap<String, String> = HashMap::new();
    let mut restore_media = |name: &str, speech: bool| -> Result<String, String> {
        if let Some(path) = restored_paths.get(name) {
            if speech {
                check_speech_wav(Path::new(path))?;
            }
            return Ok(path.clone());
        }
        if !name.starts_with("speech/") && !name.starts_with("voices/") {
            return Err(format!("Invalid voice media reference: {name}"));
        }
        let ext = safe_ext(Path::new(name), "wav");
        let target = root.join(format!("{}.{}", Uuid::new_v4(), ext));
        entries.place(name, &target)?;
        if speech {
            check_speech_wav(&target)?;
        }
        let path = target.to_string_lossy().to_string();
        restored_paths.insert(name.into(), path.clone());
        Ok(path)
    };
    let mut voice_ids = HashMap::new();
    for vpe in &manifest.voice_profiles {
        let mut profile = vpe.record.clone();
        profile.id = format!("vp_{}", Uuid::new_v4().simple());
        profile.checkpoint_path = None;
        profile.prepared_ref_wav_path = vpe.archive_ref_wav_path.as_deref()
            .map(|name| restore_media(name, false)).transpose()?;
        profile.sample_paths_json = serde_json::to_string(&profile.prepared_ref_wav_path.iter().collect::<Vec<_>>())
            .map_err(|e| e.to_string())?;
        db.upsert_voice_profile(&profile)?;
        voice_ids.insert(vpe.record.id.clone(), profile.id);
    }
    for preset in db.list_voice_profiles()?.into_iter().filter(|p| p.kind == "preset") {
        voice_ids.insert(preset.id.clone(), preset.id);
    }
    let mut project_ids = HashMap::new();
    for bundle in &manifest.speech_projects {
        let project = &bundle.project;
        let mut video = None;
        let mut vocals = None;
        let mut me = None;
        // V1/V2 contained stale absolute paths, not archived speech project media.
        if manifest.format_version >= 3 {
            video = project.source_video_path.as_deref().map(|n| restore_media(n, false)).transpose()?;
            vocals = project.source_vocals_path.as_deref().map(|n| restore_media(n, false)).transpose()?;
            me = project.source_me_path.as_deref().map(|n| restore_media(n, false)).transpose()?;
        }
        let default_voice = project.default_voice_profile_id.as_ref().and_then(|id| voice_ids.get(id));
        let restored = db.create_speech_project(
            &project.kind, &format!("{} (Restored)", project.title),
            &project.source_language, &project.target_language, video.as_deref(),
            default_voice.map(String::as_str),
        )?;
        db.update_speech_project_media(&restored.id, None, vocals.as_deref(), me.as_deref())?;
        project_ids.insert(project.id.clone(), restored.id.clone());
        let mut chapter_ids = HashMap::new();
        for ch in &bundle.chapters {
            let mut chapter = ch.clone();
            chapter.id = format!("ch_{}", Uuid::new_v4().simple());
            chapter.project_id = restored.id.clone();
            db.insert_speech_chapter(&chapter)?;
            chapter_ids.insert(ch.id.clone(), chapter.id);
        }
        for seg in &bundle.segments {
            let mut row = seg.clone();
            row.id = format!("seg_{}", Uuid::new_v4().simple());
            row.project_id = restored.id.clone();
            row.chapter_id = seg.chapter_id.as_ref().and_then(|id| chapter_ids.get(id).cloned());
            row.voice_profile_id = seg.voice_profile_id.as_ref().and_then(|id| voice_ids.get(id).cloned());
            if manifest.format_version >= 3 {
                row.audio_path = seg.audio_path.as_deref().map(|n| restore_media(n, true)).transpose()?;
                if row.audio_path.is_none() && matches!(row.status.as_str(), "ready" | "approved" | "qa_warning") {
                    return Err(format!("Missing speech audio for {}", seg.id));
                }
                let mut history: Vec<SpeechTakeHistoryEntry> = serde_json::from_str(&seg.take_history_json)
                    .map_err(|e| format!("Invalid speech history: {e}"))?;
                for take in &mut history {
                    take.audio_path = restore_media(&take.audio_path, true)?;
                }
                row.take_history_json = serde_json::to_string(&history).map_err(|e| e.to_string())?;
                if row.status == "queued" {
                    row.status = "draft".into();
                }
            } else {
                row.audio_path = None;
                row.audio_duration_sec = None;
                row.peaks_hex = None;
                row.take_count = 0;
                row.active_take_index = 0;
                row.take_history_json = "[]".into();
                row.status = "draft".into();
            }
            db.upsert_speech_segment(&row)?;
        }
    }
    restore_rules(db, &manifest.pronunciation_rules, &project_ids)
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
    TarArchive::open(archive_path)?.manifest()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_voice_studio_is_opt_in_and_restores_playable_takes_and_video() {
        let root = std::env::temp_dir().join(format!("ls_voice_backup_{}", Uuid::new_v4()));
        let _cleanup = RestoreDirs(vec![root.clone()]);
        let media = root.join("private_media");
        fs::create_dir_all(&media).unwrap();
        let db = StudioDb::open_in_memory().unwrap();
        let session = db.create_session("Music only", "", None).unwrap();
        let wav = crate::audio::encode_stereo_f64_to_wav_plain(
            24000, &vec![0.1; 24000], &vec![0.1; 24000]);
        let source = |name: &str| media.join(name).to_string_lossy().to_string();
        let sample = source("sample.wav");
        let active = source("active.wav");
        let older = source("older.wav");
        let video = source("source.mp4");
        for file in [&sample, &active, &older] {
            fs::write(file, &wav).unwrap();
        }
        fs::write(&video, b"VIDEO_MEDIA").unwrap();
        db.conn.execute(
            "INSERT INTO voice_profiles (id,name,sample_paths_json,prepared_ref_wav_path,checkpoint_path,created_at,updated_at)
             VALUES ('private_voice','Private narrator',?1,?2,?3,'now','now')",
            rusqlite::params![serde_json::json!([sample]).to_string(), &sample, source("model.pt")],
        ).unwrap();
        let book = db.create_speech_project("audiobook", "Private book", "en", "cs", None, Some("private_voice")).unwrap();
        let dub = db.create_speech_project("video_dub", "Private dub", "en", "cs", Some(&video), None).unwrap();
        db.update_speech_project_media(&dub.id, None, Some(&sample), Some(&older)).unwrap();
        let history: Vec<_> = [&older, &active].iter().enumerate().map(|(i, path)| SpeechTakeHistoryEntry {
            take_index: i as i32 + 1, audio_path: path.to_string(), duration_sec: 1.0,
            peaks_hex: "12".into(), engine_name: "test".into(), created_at: "now".into(), stale: false,
        }).collect();
        db.conn.execute(
            "INSERT INTO speech_segments (id, project_id, voice_profile_id, source_text, audio_path, status,
             take_count, active_take_index, take_history_json, created_at, updated_at)
             VALUES ('seg1',?1,'private_voice','Secret text',?2,'ready',2,2,?3,'now','now')",
            rusqlite::params![&book.id, &active, serde_json::to_string(&history).unwrap()],
        ).unwrap();
        db.conn.execute(
            "INSERT INTO pronunciation_rules (id, project_id, pattern, replacement, created_at)
             VALUES ('global',NULL,'Secret rule','replacement','now'), ('book',?1,'word','reading','now')",
            [&book.id],
        ).unwrap();

        let local = preview_backup(&db, &media, &session.id, false).unwrap();
        assert_eq!(local.files.len(), 1);
        assert_eq!(local.files[0].archive_path, "manifest.json");
        let project_path = root.join("project.tar");
        export_backup(&db, &media, &session.id, false, &project_path).unwrap();
        assert_eq!(local.estimated_bytes, project_path.metadata().unwrap().len());
        let bytes = fs::read(&project_path).unwrap();
        let raw = String::from_utf8_lossy(&bytes);
        for secret in ["Private", "Secret", "voices/", "speech/", "private_media"] {
            assert!(!raw.contains(secret));
        }
        let clean = StudioDb::open_in_memory().unwrap();
        restore_backup(&clean, &root.join("music"), &project_path).unwrap();
        assert!(clean.list_speech_projects().unwrap().is_empty());
        assert!(clean.list_pronunciation_rules(None).unwrap().is_empty());
        assert!(clean.list_voice_profiles().unwrap().iter().all(|v| v.kind == "preset"));

        let archive = root.join("studio.tar");
        let preview = preview_with_options(&db, &media, &session.id, false, true).unwrap();
        assert_eq!(preview.voice_profiles, ["Private narrator"]);
        assert_eq!(preview.speech_projects.len(), 2);
        assert_eq!(preview.speech_segment_count, 1);
        assert_eq!(preview.pronunciation_rule_count, 2);
        assert_eq!(preview.files.len(), 5);
        let export = |token| export_with_options(&db, &media, &session.id, false, true, token, &archive);
        assert!(export(None).unwrap_err().contains("BACKUP_PREVIEW_CHANGED"));
        assert!(export(Some(&local.preview_id)).unwrap_err().contains("BACKUP_PREVIEW_CHANGED"));
        assert!(!archive.exists());
        export(Some(&preview.preview_id)).unwrap();
        assert_eq!(archive.metadata().unwrap().len(), preview.estimated_bytes);
        let manifest = read_backup_manifest_only(&archive).unwrap();
        assert!(!serde_json::to_string(&manifest).unwrap().contains("private_media"));
        fs::remove_dir_all(&media).unwrap();
        let missing = preview_with_options(&db, &media, &session.id, false, true).unwrap();
        assert!(!missing.missing_files.is_empty());
        assert!(export(Some(&preview.preview_id)).unwrap_err().contains("BACKUP_MISSING_MEDIA"));

        let restored = StudioDb::open_in_memory().unwrap();
        let target = root.join("restored");
        restore_backup(&restored, &target, &archive).unwrap();
        let projects = restored.list_speech_projects().unwrap();
        let book = projects.iter().find(|p| p.kind == "audiobook").unwrap();
        let dub = projects.iter().find(|p| p.kind == "video_dub").unwrap();
        assert_eq!(fs::read(dub.source_video_path.as_ref().unwrap()).unwrap(), b"VIDEO_MEDIA");
        assert_eq!(fs::read(dub.source_vocals_path.as_ref().unwrap()).unwrap(), wav);
        assert_eq!(fs::read(dub.source_me_path.as_ref().unwrap()).unwrap(), wav);
        assert_eq!(restored.list_pronunciation_rules(None).unwrap().len(), 1);
        assert_eq!(restored.list_pronunciation_rules(Some(&book.id)).unwrap().len(), 2);
        let segment = restored.list_speech_segments(&book.id).unwrap().remove(0);
        assert_eq!(segment.status, "ready");
        let voice = restored.get_voice_profile(book.default_voice_profile_id.as_ref().unwrap()).unwrap().unwrap();
        assert_eq!(segment.voice_profile_id, Some(voice.id));
        assert_eq!(fs::read(voice.prepared_ref_wav_path.unwrap()).unwrap(), wav);
        assert!(voice.checkpoint_path.is_none());
        assert!(!voice.sample_paths_json.contains("private_media"));
        let takes: Vec<SpeechTakeHistoryEntry> = serde_json::from_str(&segment.take_history_json).unwrap();
        assert_eq!(takes.len(), 2);
        assert_eq!(segment.audio_path.as_deref(), Some(takes[1].audio_path.as_str()));
        assert_ne!(takes[0].audio_path, takes[1].audio_path);
        for take in takes {
            let bytes = fs::read(&take.audio_path).unwrap();
            assert!(crate::audio::is_valid_pcm_wav(&bytes));
            assert_eq!(bytes, wav);
        }
    }

    #[test]
    fn backup_excludes_unrelated_mixer_and_private_timeline_sources() {
        let root = std::env::temp_dir().join(format!("ls_backup_scope_{}", Uuid::new_v4()));
        let _cleanup = RestoreDirs(vec![root.clone()]);
        let db = StudioDb::open_in_memory().unwrap();
        let music = db.create_session("Music", "", None).unwrap();
        let other = db.create_session("Other", "", None).unwrap();
        let media = root.join("media");
        let other_track = media.join(other.id).join("track.wav");
        let private_voice = media.join("speech").join("segment.wav");
        let external = root.join("private.wav");
        for file in [&other_track, &private_voice, &external] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"private-audio").unwrap();
        }
        db.save_mixer_state(&music.id, None, &serde_json::json!({
            "channels": [
                {"file_path":other_track,"label":"private-track"},
                {"file_path":private_voice,"label":"private-voice"},
                {"file_path":external,"label":"private-external"}
            ]
        }).to_string()).unwrap();
        db.save_video_timeline(&music.id, &serde_json::json!({
            "video_path": "", "clips": [{"file_path":private_voice,"label":"private-voice"}]
        }).to_string()).unwrap();
        let preview = preview_backup(&db, &media, &music.id, false).unwrap();
        assert_eq!(preview.excluded_reference_count, 4);
        assert_eq!(preview.files.len(), 1);
        let archive = root.join("music.tar");
        export_backup(&db, &media, &music.id, false, &archive).unwrap();
        let bytes = fs::read(&archive).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("private-"));
    }

    #[test]
    fn oversized_media_is_rejected_before_writing_and_on_import() {
        let root = std::env::temp_dir().join(format!("ls_backup_size_{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let _cleanup = RestoreDirs(vec![root.clone()]);
        let db = StudioDb::open_in_memory().unwrap();
        let session = db.create_session("Video", "", None).unwrap();
        let video = root.join("large.mp4");
        let mut sparse = File::create(&video).unwrap();
        sparse.seek(SeekFrom::Start(MEDIA_LIMIT)).unwrap();
        sparse.write_all(&[1]).unwrap();
        db.update_session(&session.id, None, None, None, Some(Some(video.to_str().unwrap())), None).unwrap();
        let output = root.join("backup.tar");
        assert!(preview_backup(&db, &root, &session.id, false).is_ok());
        assert!(preview_backup(&db, &root, &session.id, true).unwrap_err().contains("2 GiB"));
        assert!(export_backup(&db, &root, &session.id, true, &output).unwrap_err().contains("2 GiB"));
        assert!(!output.exists());
        let mut header = Vec::new();
        write_tar_header(&mut header, "video.mp4", MEDIA_LIMIT).unwrap();
        header[124..136].copy_from_slice(format!("{:011o}\0", MEDIA_LIMIT + 1).as_bytes());
        fs::write(&output, header).unwrap();
        assert!(read_backup_manifest_only(&output).unwrap_err().contains("2 GiB"));
        assert!(write_tar_header(&mut Vec::new(), "too-big", u64::MAX).is_err());
    }

    #[test]
    fn restore_does_not_trust_legacy_host_paths_or_invalid_v3_audio() {
        let root = std::env::temp_dir().join(format!("ls_backup_legacy_{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let _cleanup = RestoreDirs(vec![root.clone()]);
        let db = StudioDb::open_in_memory().unwrap();
        let session = db.create_session("Legacy", "", None).unwrap();
        let book = db.create_speech_project("audiobook", "Legacy", "en", "cs", None, None).unwrap();
        db.conn.execute(
            "INSERT INTO speech_segments (id, project_id, created_at, updated_at) VALUES ('seg1',?1,'now','now')",
            [&book.id],
        ).unwrap();
        let mut manifest = plan_backup(&db, &root, &session.id, false, true).unwrap().manifest;
        let archive = root.join("legacy.tar");
        let restored = StudioDb::open_in_memory().unwrap();
        let target = root.join("restored");
        let seg = &mut manifest.speech_projects[0].segments[0];
        seg.audio_path = Some("speech/bad.wav".into());
        seg.status = "ready".into();
        let invalid = b"invalid speech wav";
        manifest.files.push(BackupFileEntry {
            archive_path: "speech/bad.wav".into(), bytes: invalid.len() as u64,
            sha256: compute_bytes_sha256(invalid),
        });
        {
            let mut out = File::create(&archive).unwrap();
            write_tar_entry(&mut out, "manifest.json", &serde_json::to_vec(&manifest).unwrap()).unwrap();
            write_tar_entry(&mut out, "speech/bad.wav", invalid).unwrap();
        }
        let before = restored.list_sessions().unwrap().len();
        assert!(restore_backup(&restored, &target, &archive).unwrap_err().contains("speech WAV"));
        assert!(restored.list_speech_projects().unwrap().is_empty());
        assert_eq!(restored.list_sessions().unwrap().len(), before);

        manifest.format_version = 2;
        manifest.files.clear();
        let bundle = &mut manifest.speech_projects[0];
        bundle.project.source_video_path = Some("/old/host/video.mp4".into());
        bundle.segments[0].audio_path = Some("/old/host/audio.wav".into());
        bundle.segments[0].take_history_json = r#"[{"audio_path":"/old/host/audio.wav"}]"#.into();
        write_tar_entry(&mut File::create(&archive).unwrap(), "manifest.json",
            &serde_json::to_vec(&manifest).unwrap()).unwrap();
        restore_backup(&restored, &target, &archive).unwrap();
        let project = restored.list_speech_projects().unwrap().remove(0);
        assert!(project.source_video_path.is_none());
        let seg = restored.list_speech_segments(&project.id).unwrap().remove(0);
        assert_eq!(seg.status, "draft");
        assert!(seg.audio_path.is_none());
        assert_eq!(seg.take_history_json, "[]");
    }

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
            mix_sources: vec![],
            source_origin_kind: "generated".to_string(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        db.insert_take(&mk_take("orig_t1", None, &f1, b1)).unwrap();
        let mut mix = mk_take("orig_t2", Some("orig_t1"), &f2, b2);
        mix.mix_sources = ["orig_t1", "external"].into_iter().map(|id| crate::db::MixSource {
            take_id: Some(id.into()),
            provider_origin: "voice:local-speech".into(),
            sha256: compute_bytes_sha256(b1),
            public_eligible: false,
        }).collect();
        db.insert_take(&mix).unwrap();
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
        assert_eq!(child_take.mix_sources[0].take_id.as_deref(), Some(root_take.id.as_str()));
        assert!(child_take.mix_sources[1].take_id.is_none());
        assert!(!child_take.mix_sources[1].public_eligible);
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
            mix_sources: vec![],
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
