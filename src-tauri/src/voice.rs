use crate::audio::{
    analyze_wav_qa, compute_bytes_sha256, ensure_wav_ai_act_metadata, extract_wav_peaks_hex,
    parse_wav_pcm_stereo_f64, separate_stems_wav_with_provenance, DEFAULT_WAVEFORM_PEAK_BINS,
};
use crate::db::LlmConfigRecord;
use crate::media::{check_media_tools, decode_audio_to_pcm_wav_with_ffmpeg, recommended_video_encoder};
use crate::providers::llm::run_llm_completion;
use crate::providers::security::validate_provider_url;
use crate::providers::types::ConnectionTestResult;
use crate::secrets::redact_secrets;
use crate::voice_db::{PronunciationRuleRecord, SpeechSegmentRecord, VoiceEngineRecord, VoiceProfileRecord};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use uuid::Uuid;

fn quiet_cmd(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSampleQaReport {
    pub duration_sec: f64,
    pub sample_rate_hz: u32,
    pub peak_dbfs: f64,
    pub estimated_snr_db: f64,
    pub noise_level: String, // "low" | "medium" | "high"
    pub clipping_detected: bool,
    pub recommended_ok: bool,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedVoiceSample {
    pub wav_path: String,
    pub peaks_hex: String,
    pub qa: VoiceSampleQaReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedAudiobookChapter {
    pub title: String,
    pub segments: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttCue {
    pub start_sec: f64,
    pub end_sec: f64,
    pub speaker: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttTranscriptionResult {
    pub text: String,
    pub language: String,
    pub cues: Vec<SttCue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudiobookExportResult {
    pub output_path: String,
    pub format: String,
    pub duration_sec: f64,
    pub chapter_count: usize,
    pub segment_count: usize,
    pub target_lufs: f64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoDubStemsResult {
    pub vocals_isolated: bool,
    pub vocals_path: String,
    pub me_background_path: String,
    pub engine: String,
    pub duration_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoDubRenderResult {
    pub output_path: String,
    pub duration_sec: f64,
    pub bytes: u64,
    pub cue_count: usize,
    pub overflow_cues: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechTakeHistoryEntry {
    #[serde(default)]
    pub stale: bool,
    pub take_index: i32,
    pub audio_path: String,
    pub duration_sec: f64,
    pub peaks_hex: String,
    pub engine_name: String,
    pub created_at: String,
}

// =============================================================================
// 1. Text Normalization (EN-first, extensible to CS and other languages)
// =============================================================================

pub fn normalize_speech_text(
    raw: &str,
    language: &str,
    rules: &[PronunciationRuleRecord],
) -> String {
    let mut text = raw.replace('\r', " ").replace('\n', " ");

    // Apply user pronunciation dictionary rules first (case-insensitive literal replace)
    for rule in rules.iter().filter(|r| r.enabled) {
        if !rule.language.eq_ignore_ascii_case(language) && rule.language != "*" {
            continue;
        }
        let pat = rule.pattern.trim();
        if pat.is_empty() {
            continue;
        }
        text = replace_case_insensitive(&text, pat, &rule.replacement);
    }

    // Typographic punctuation normalization for natural TTS pauses
    text = text
        .replace('—', ", ")
        .replace('–', ", ")
        .replace("...", ", ")
        .replace('…', ", ")
        .replace('“', "\"")
        .replace('”', "\"")
        .replace('’', "'");

    if language.eq_ignore_ascii_case("en") {
        text = normalize_english_tokens(&text);
    } else if language.eq_ignore_ascii_case("cs") {
        text = normalize_czech_tokens(&text);
    }

    // Collapse multiple spaces cleanly
    let mut out = String::with_capacity(text.len());
    let mut prev_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let lower_h = haystack.to_lowercase();
    let lower_n = needle.to_lowercase();
    if lower_h.len() != haystack.len() {
        // Fallback for multi-byte case folding length changes
        return haystack.replace(needle, replacement);
    }
    let mut out = String::with_capacity(haystack.len());
    let mut pos = 0usize;
    while let Some(idx) = lower_h[pos..].find(&lower_n) {
        let abs = pos + idx;
        out.push_str(&haystack[pos..abs]);
        out.push_str(replacement);
        pos = abs + lower_n.len();
    }
    out.push_str(&haystack[pos..]);
    out
}

fn normalize_english_tokens(input: &str) -> String {
    let abbrevs = [
        ("Dr.", "Doctor"),
        ("Mr.", "Mister"),
        ("Mrs.", "Missus"),
        ("Ms.", "Miz"),
        ("Prof.", "Professor"),
        ("vs.", "versus"),
        ("etc.", "etcetera"),
        ("e.g.", "for example"),
        ("i.e.", "that is"),
    ];
    let mut out = input.to_string();
    for (short, full) in abbrevs {
        out = out.replace(short, full);
    }

    // Token-level currency ($42.50 -> 42 dollars and 50 cents) and percentage (75% -> 75 percent)
    let words: Vec<String> = out
        .split_whitespace()
        .map(|tok| {
            let trimmed_end = tok.trim_end_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':'));
            let punct = &tok[trimmed_end.len()..];
            if let Some(rest) = trimmed_end.strip_prefix('$') {
                if let Some((dollars, cents)) = rest.split_once('.') {
                    if !dollars.is_empty()
                        && dollars.chars().all(|c| c.is_ascii_digit() || c == ',')
                        && cents.chars().all(|c| c.is_ascii_digit())
                        && !cents.is_empty()
                    {
                        let d_clean = dollars.replace(',', "");
                        let c_num: u32 = cents.parse().unwrap_or(0);
                        if c_num == 0 {
                            return format!("{d_clean} dollars{punct}");
                        }
                        return format!("{d_clean} dollars and {c_num} cents{punct}");
                    }
                } else if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == ',') {
                    let d_clean = rest.replace(',', "");
                    return format!("{d_clean} dollars{punct}");
                }
            }
            if let Some(num_part) = trimmed_end.strip_suffix('%') {
                if !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit() || c == '.') {
                    return format!("{num_part} percent{punct}");
                }
            }
            tok.to_string()
        })
        .collect();
    words.join(" ")
}

const CZECH_MONTHS_GENITIVE: [&str; 12] = [
    "ledna", "února", "března", "dubna", "května", "června",
    "července", "srpna", "září", "října", "listopadu", "prosince",
];

fn normalize_czech_tokens(input: &str) -> String {
    let abbrevs = [
        ("tj.", "to jest"),
        ("např.", "například"),
        ("tzv.", "takzvaný"),
        ("atd.", "a tak dále"),
        ("apod.", "a podobně"),
        ("Ing.", "inženýr"),
        ("Mgr.", "magistr"),
        ("MUDr.", "doktor"),
        ("PhDr.", "doktor"),
        ("Bc.", "bakalář"),
        ("s.r.o.", "es er ó"),
        ("a.s.", "á es"),
        ("str.", "strana"),
        ("č.", "číslo"),
    ];
    let mut out = input.to_string();
    for (short, full) in abbrevs {
        out = out.replace(short, full);
    }

    // Compact dates like 31.12.2026 -> 31. 12. 2026 for uniform token parsing
    let raw_tokens: Vec<String> = out.split_whitespace().map(str::to_string).collect();
    let mut expanded: Vec<String> = Vec::with_capacity(raw_tokens.len());
    for tok in raw_tokens {
        let parts: Vec<&str> = tok.split('.').collect();
        if parts.len() == 3
            && !parts[0].is_empty()
            && parts[0].chars().all(|c| c.is_ascii_digit())
            && !parts[1].is_empty()
            && parts[1].chars().all(|c| c.is_ascii_digit())
        {
            let year_clean = parts[2].trim_end_matches(|c: char| !c.is_ascii_digit());
            let punct = &parts[2][year_clean.len()..];
            if year_clean.len() == 4 {
                if let (Ok(d), Ok(m)) = (parts[0].parse::<u32>(), parts[1].parse::<usize>()) {
                    if (1..=31).contains(&d) && (1..=12).contains(&m) {
                        expanded.push(format!("{d}. {} {year_clean}{punct}", CZECH_MONTHS_GENITIVE[m - 1]));
                        continue;
                    }
                }
            }
        }
        expanded.push(tok);
    }

    let mut result: Vec<String> = Vec::with_capacity(expanded.len());
    let mut i = 0usize;
    while i < expanded.len() {
        let tok = &expanded[i];
        // Spaced Czech date: "31." "12." "2026"
        if i + 2 < expanded.len() {
            if let (Some(day_s), Some(mon_s)) = (tok.strip_suffix('.'), expanded[i + 1].strip_suffix('.')) {
                let y_raw = &expanded[i + 2];
                let y_clean = y_raw.trim_end_matches(|c: char| !c.is_ascii_digit());
                let y_punct = &y_raw[y_clean.len()..];
                if day_s.chars().all(|c| c.is_ascii_digit())
                    && mon_s.chars().all(|c| c.is_ascii_digit())
                    && y_clean.len() == 4
                {
                    if let (Ok(d), Ok(m)) = (day_s.parse::<u32>(), mon_s.parse::<usize>()) {
                        if (1..=31).contains(&d) && (1..=12).contains(&m) {
                            result.push(format!("{d}. {} {y_clean}{y_punct}", CZECH_MONTHS_GENITIVE[m - 1]));
                            i += 3;
                            continue;
                        }
                    }
                }
            }
        }

        // Spaced currency / percent: "250" "Kč" or "75" "%"
        if i + 1 < expanded.len() && tok.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
            let next_clean = expanded[i + 1].trim_end_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | ')' | ']' | '"'));
            let next_punct = &expanded[i + 1][next_clean.len()..];
            if next_clean == "Kč" {
                result.push(format!("{tok} korun{next_punct}"));
                i += 2;
                continue;
            }
            if next_clean == "%" {
                result.push(format!("{tok} procent{next_punct}"));
                i += 2;
                continue;
            }
            if next_clean == "€" || next_clean.eq_ignore_ascii_case("EUR") {
                result.push(format!("{} eur{next_punct}", tok.replace(',', " celých ")));
                i += 2;
                continue;
            }
        }

        // Attached suffixes: "250Kč", "75%", "$50"
        let trimmed_end = tok.trim_end_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':'));
        let punct = &tok[trimmed_end.len()..];
        if let Some(num) = trimmed_end.strip_suffix("Kč") {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == ',') {
                result.push(format!("{num} korun{punct}"));
                i += 1;
                continue;
            }
        }
        if let Some(num) = trimmed_end.strip_suffix('%') {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
                result.push(format!("{num} procent{punct}"));
                i += 1;
                continue;
            }
        }
        if let Some(num) = trimmed_end.strip_prefix('$') {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
                result.push(format!("{num} dolarů{punct}"));
                i += 1;
                continue;
            }
        }
        result.push(tok.clone());
        i += 1;
    }
    result.join(" ")
}

// =============================================================================
// 2. Word Error Rate (WER) for Audiobook QA Verification
// =============================================================================

fn tokenize_words_for_wer(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_matches('\'').to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

pub fn compute_wer(reference: &str, hypothesis: &str) -> (f64, Vec<String>) {
    let r = tokenize_words_for_wer(reference);
    let h = tokenize_words_for_wer(hypothesis);
    if r.is_empty() {
        return (if h.is_empty() { 0.0 } else { 1.0 }, vec![]);
    }
    let m = r.len();
    let n = h.len();
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in 0..=m {
        dp[i][0] = i;
    }
    for j in 0..=n {
        dp[0][j] = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = if r[i - 1] == h[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    let missing: Vec<String> = r
        .iter()
        .filter(|w| !h.contains(w))
        .take(5)
        .cloned()
        .collect();
    let wer = (dp[m][n] as f64) / (m as f64);
    ((wer * 1000.0).round() / 1000.0, missing)
}

// =============================================================================
// 3. Audiobook Source Parser (.txt / .md / .epub) + Smart Sentence Chunker
// =============================================================================

pub fn chunk_text_into_segments(text: &str, max_chars: usize) -> Vec<String> {
    let limit = max_chars.clamp(120, 800);
    let mut segments = Vec::new();
    for raw_para in text.split("\n\n") {
        let para = raw_para
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if para.is_empty() {
            continue;
        }
        if para.len() <= limit {
            segments.push(para);
            continue;
        }
        // Split cleanly at sentence boundaries (. ! ?)
        let mut current = String::new();
        let mut sentence = String::new();
        let chars: Vec<char> = para.chars().collect();
        for i in 0..chars.len() {
            let ch = chars[i];
            sentence.push(ch);
            let is_end = matches!(ch, '.' | '!' | '?')
                && (i + 1 == chars.len()
                    || chars[i + 1].is_whitespace()
                    || matches!(chars[i + 1], '"' | '\'' | '”' | ')'));
            if is_end {
                let s_trim = sentence.trim();
                if !s_trim.is_empty() {
                    if !current.is_empty() && current.len() + 1 + s_trim.len() > limit {
                        segments.push(current.trim().to_string());
                        current.clear();
                    }
                    if !current.is_empty() {
                        current.push(' ');
                    }
                    current.push_str(s_trim);
                }
                sentence.clear();
            }
        }
        let rem = sentence.trim();
        if !rem.is_empty() {
            if !current.is_empty() && current.len() + 1 + rem.len() > limit {
                segments.push(current.trim().to_string());
                current.clear();
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(rem);
        }
        if !current.trim().is_empty() {
            segments.push(current.trim().to_string());
        }
    }
    segments
}

pub fn parse_markdown_or_text_book(raw: &str, default_title: &str) -> Vec<ParsedAudiobookChapter> {
    let mut chapters: Vec<(String, String)> = Vec::new();
    let mut cur_title = default_title.to_string();
    let mut cur_body = String::new();

    for line in raw.replace("\r\n", "\n").lines() {
        let trimmed = line.trim();
        let is_heading = trimmed.starts_with("# ")
            || trimmed.starts_with("## ")
            || (trimmed.len() < 70
                && (trimmed.to_ascii_lowercase().starts_with("chapter ")
                    || trimmed.to_ascii_lowercase().starts_with("kapitola ")));
        if is_heading {
            if !cur_body.trim().is_empty() {
                chapters.push((cur_title.clone(), cur_body.trim().to_string()));
                cur_body.clear();
            }
            cur_title = trimmed.trim_start_matches('#').trim().to_string();
        } else {
            cur_body.push_str(line);
            cur_body.push('\n');
        }
    }
    if !cur_body.trim().is_empty() {
        chapters.push((cur_title, cur_body.trim().to_string()));
    }

    chapters
        .into_iter()
        .map(|(title, body)| ParsedAudiobookChapter {
            title,
            segments: chunk_text_into_segments(&body, 320),
        })
        .filter(|c| !c.segments.is_empty())
        .collect()
}

fn strip_html_to_paragraphs(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut in_tag = false;
    let mut tag_buf = String::new();
    let mut skip_depth = 0usize;

    for ch in html.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let lower = tag_buf.trim().to_ascii_lowercase();
                if lower.starts_with("script") || lower.starts_with("style") || lower.starts_with("head") {
                    skip_depth += 1;
                } else if lower.starts_with("/script") || lower.starts_with("/style") || lower.starts_with("/head") {
                    skip_depth = skip_depth.saturating_sub(1);
                } else if skip_depth == 0
                    && (lower.starts_with("/p")
                        || lower.starts_with("/div")
                        || lower.starts_with("/h1")
                        || lower.starts_with("/h2")
                        || lower.starts_with("/h3")
                        || lower.starts_with("br"))
                {
                    out.push_str("\n\n");
                }
            } else {
                tag_buf.push(ch);
            }
            continue;
        }
        if skip_depth == 0 {
            out.push(ch);
        }
    }

    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
}

pub fn parse_audiobook_file(path: &Path) -> Result<Vec<ParsedAudiobookChapter>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Chapter 1")
        .to_string();

    if ext == "epub" {
        let tmp = std::env::temp_dir().join(format!("ls_epub_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&tmp).map_err(|e| format!("Cannot create EPUB temp dir: {e}"))?;
        let extracted = if cfg!(target_os = "windows") {
            quiet_cmd("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                        path.to_string_lossy().replace('\'', "''"),
                        tmp.to_string_lossy().replace('\'', "''")
                    ),
                ])
                .output()
        } else {
            quiet_cmd("unzip")
                .args(["-qq", "-o", &path.to_string_lossy(), "-d", &tmp.to_string_lossy()])
                .output()
        };

        let ok = extracted.map(|o| o.status.success()).unwrap_or(false);
        if !ok {
            let _ = fs::remove_dir_all(&tmp);
            return Err("Could not unpack EPUB archive (install unzip or import as .txt/.md).".to_string());
        }

        let mut html_files: Vec<PathBuf> = Vec::new();
        collect_html_files(&tmp, &mut html_files);
        html_files.sort();

        let mut chapters = Vec::new();
        for (idx, file) in html_files.iter().enumerate() {
            let Ok(raw_html) = fs::read_to_string(file) else {
                continue;
            };
            let plain = strip_html_to_paragraphs(&raw_html);
            let segs = chunk_text_into_segments(&plain, 320);
            if segs.is_empty() {
                continue;
            }
            let title = file
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| format!("Chapter {}: {}", idx + 1, s.replace('_', " ")))
                .unwrap_or_else(|| format!("Chapter {}", idx + 1));
            chapters.push(ParsedAudiobookChapter { title, segments: segs });
        }
        let _ = fs::remove_dir_all(&tmp);
        if chapters.is_empty() {
            return Err("No readable text chapters were found inside this EPUB.".to_string());
        }
        return Ok(chapters);
    }

    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read text file {}: {e}", path.display()))?;
    let chapters = parse_markdown_or_text_book(&raw, &stem);
    if chapters.is_empty() {
        return Err("Imported text file contains no readable sentences.".to_string());
    }
    Ok(chapters)
}

fn collect_html_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_html_files(&p, out);
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            let lower = ext.to_ascii_lowercase();
            if matches!(lower.as_str(), "xhtml" | "html" | "htm") {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
                if !name.contains("nav") && !name.contains("toc") {
                    out.push(p);
                }
            }
        }
    }
}

// =============================================================================
// 4. Voice Sample Preparation & QA (Clean 24kHz Mono WAV, Highpass, Trim, SNR)
// =============================================================================

pub fn prepare_voice_sample_wav(
    source_path: &Path,
    voices_dir: &Path,
    profile_id: &str,
    custom_ffmpeg: Option<&str>,
) -> Result<PreparedVoiceSample, String> {
    fs::create_dir_all(voices_dir).map_err(|e| format!("Cannot create voices dir: {e}"))?;
    let out_path = voices_dir.join(format!("{profile_id}_ref.wav"));

    let tools = check_media_tools(custom_ffmpeg, None);
    let wav_bytes = if let Some(ffmpeg) = tools.ffmpeg_path.as_deref() {
        let status = quiet_cmd(ffmpeg)
            .args([
                "-y",
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                &source_path.to_string_lossy(),
                "-ac",
                "1",
                "-ar",
                "24000",
                "-af",
                "highpass=f=80,silenceremove=start_periods=1:start_silence=0.15:start_threshold=-42dB:stop_periods=1:stop_silence=0.3:stop_threshold=-42dB,alimiter=limit=0.95",
                "-c:a",
                "pcm_s16le",
                &out_path.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("FFmpeg execution failed: {e}"))?;
        if !status.success() || !out_path.exists() {
            // Fallback to raw decode without silence filter if sample was very quiet
            decode_audio_to_pcm_wav_with_ffmpeg(Path::new(ffmpeg), source_path, &out_path)?;
        }
        fs::read(&out_path).map_err(|e| format!("Cannot read prepared voice sample: {e}"))?
    } else {
        let raw = fs::read(source_path).map_err(|e| format!("Cannot read source voice sample: {e}"))?;
        fs::write(&out_path, &raw).map_err(|e| format!("Cannot save voice sample: {e}"))?;
        raw
    };

    let qa = evaluate_voice_sample_qa(&wav_bytes);
    let peaks_hex = extract_wav_peaks_hex(&wav_bytes, DEFAULT_WAVEFORM_PEAK_BINS);
    Ok(PreparedVoiceSample {
        wav_path: out_path.to_string_lossy().to_string(),
        peaks_hex,
        qa,
    })
}

pub fn evaluate_voice_sample_qa(wav_bytes: &[u8]) -> VoiceSampleQaReport {
    let base_qa = analyze_wav_qa(wav_bytes, 15);
    let mut snr_db = 28.0_f64;
    if let Some((_sr, left, _right)) = parse_wav_pcm_stereo_f64(wav_bytes) {
        if left.len() > 2048 {
            let win = 1024usize;
            let mut rms_frames: Vec<f64> = left
                .chunks(win)
                .map(|c| {
                    let s = c.iter().map(|v| v * v).sum::<f64>() / (c.len().max(1) as f64);
                    s.sqrt().max(1e-6)
                })
                .collect();
            rms_frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let floor = rms_frames[(rms_frames.len() as f64 * 0.12) as usize];
            let speech = rms_frames[(rms_frames.len() as f64 * 0.85).min((rms_frames.len() - 1) as f64) as usize];
            snr_db = (20.0 * (speech / floor).log10()).clamp(5.0, 48.0);
        }
    }

    let noise_level = if snr_db >= 24.0 {
        "low"
    } else if snr_db >= 16.0 {
        "medium"
    } else {
        "high"
    };

    let mut issues = Vec::new();
    if base_qa.duration_sec < 4.0 {
        issues.push(format!(
            "Sample is short ({:.1}s) — 8–20 seconds of clean speech gives much better cloning.",
            base_qa.duration_sec
        ));
    } else if base_qa.duration_sec > 45.0 {
        issues.push(format!(
            "Sample is long ({:.1}s) — 10–25 seconds is ideal for fast zero-shot cloning.",
            base_qa.duration_sec
        ));
    }
    if base_qa.clipping_detected {
        issues.push("Clipping detected — try recording slightly farther from the microphone.".into());
    }
    if noise_level == "high" {
        issues.push("High background noise detected — cloning quality may degrade.".into());
    }

    VoiceSampleQaReport {
        duration_sec: (base_qa.duration_sec * 10.0).round() / 10.0,
        sample_rate_hz: base_qa.sample_rate_hz,
        peak_dbfs: (base_qa.peak_dbfs * 10.0).round() / 10.0,
        estimated_snr_db: (snr_db * 10.0).round() / 10.0,
        noise_level: noise_level.to_string(),
        clipping_detected: base_qa.clipping_detected,
        recommended_ok: issues.is_empty(),
        issues,
    }
}

// =============================================================================
// 5. Voice Engine Drivers (Local HTTP/MLX, OpenAI-compatible, ElevenLabs, Whisper)
// =============================================================================

pub fn is_local_voice_engine(kind: &str) -> bool {
    matches!(kind, "local_voice_http" | "local_whisper" | "local_voice_cli")
}

pub async fn test_voice_engine(
    http: &reqwest::Client,
    engine: &VoiceEngineRecord,
    secret: Option<&str>,
) -> ConnectionTestResult {
    let start = Instant::now();
    let local = is_local_voice_engine(&engine.kind)
        || engine
            .base_url
            .as_deref()
            .map(|u| u.contains("127.0.0.1") || u.contains("localhost"))
            .unwrap_or(false);
    let base = engine
        .base_url
        .as_deref()
        .unwrap_or(if engine.kind == "elevenlabs_voice" {
            "https://api.elevenlabs.io"
        } else {
            "http://127.0.0.1:8880"
        })
        .trim_end_matches('/');

    let probe = match engine.kind.as_str() {
        "elevenlabs_voice" => format!("{base}/v1/user/subscription"),
        "openai_compatible_tts" | "openai_whisper_api" => {
            if local {
                format!("{base}/health")
            } else {
                format!("{base}/v1/models")
            }
        }
        _ => format!("{base}/health"),
    };

    let url = match validate_provider_url(&probe, local, engine.allowed_host.as_deref()) {
        Ok(u) => u,
        Err(e) => {
            return ConnectionTestResult {
                ok: false,
                latency_ms: start.elapsed().as_millis(),
                status_code: None,
                message: e,
            };
        }
    };

    let mut req = http.get(url).timeout(Duration::from_secs(10));
    if let Some(key) = secret.filter(|s| !s.trim().is_empty()) {
        req = if engine.kind == "elevenlabs_voice" {
            req.header("xi-api-key", key)
        } else {
            req.bearer_auth(key)
        };
    }

    match req.send().await {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let ok = resp.status().is_success();
            let body_hint = resp.text().await.unwrap_or_default();
            let msg = if ok && !body_hint.is_empty() && body_hint.len() < 180 {
                format!("HTTP {code} · {}", body_hint.trim())
            } else {
                format!("HTTP {code}")
            };
            ConnectionTestResult {
                ok,
                latency_ms: start.elapsed().as_millis(),
                status_code: Some(code),
                message: msg,
            }
        }
        Err(e) => {
            let safe = secret
                .map(|s| redact_secrets(&e.to_string(), &[s]))
                .unwrap_or_else(|| e.to_string());
            ConnectionTestResult {
                ok: false,
                latency_ms: start.elapsed().as_millis(),
                status_code: None,
                message: format!("Voice engine unavailable: {safe}"),
            }
        }
    }
}

pub struct SynthesizeVoiceParams<'a> {
    pub engine: &'a VoiceEngineRecord,
    pub secret: Option<&'a str>,
    pub profile: &'a VoiceProfileRecord,
    pub text: &'a str,
    pub language: &'a str,
    pub speed: f64,
    pub expressiveness: f64,
    pub emotion_hint: &'a str,
    pub job_id: &'a str,
    pub custom_ffmpeg: Option<&'a str>,
}

pub async fn synthesize_voice_wav(params: SynthesizeVoiceParams<'_>) -> Result<Vec<u8>, String> {
    synthesize_with_status(params).await.map(|(wav, _)| wav)
}

pub(crate) async fn synthesize_with_status(params: SynthesizeVoiceParams<'_>) -> Result<(Vec<u8>, bool), String> {
    let mut adapter_applied = false;
    if params.profile.kind != "preset" && !params.profile.consent_confirmed {
        return Err("CONSENT_REQUIRED: Confirm voice owner consent before synthesizing with a cloned voice.".to_string());
    }
    let clean_text = params.text.trim();
    if clean_text.is_empty() {
        return Err("Speech text cannot be empty.".to_string());
    }

    let engine = params.engine;
    let base = engine
        .base_url
        .as_deref()
        .unwrap_or("http://127.0.0.1:8880")
        .trim_end_matches('/');
    let local = is_local_voice_engine(&engine.kind)
        || base.contains("127.0.0.1")
        || base.contains("localhost");
    let model = engine.model_id.as_deref().unwrap_or("chatterbox");

    let raw_bytes: Vec<u8> = match engine.kind.as_str() {
        "local_voice_http" => {
            let url = validate_provider_url(&format!("{base}/v1/tts"), true, engine.allowed_host.as_deref())?;
            let ref_b64 = params
                .profile
                .prepared_ref_wav_path
                .as_deref()
                .and_then(|p| fs::read(p).ok())
                .map(|b| base64::engine::general_purpose::STANDARD.encode(b));

            let adapter = params.profile.checkpoint_path.as_deref()
                .map(Path::new)
                .filter(|p| p.file_name().is_some_and(|s| s == "speaker_adapter.json"))
                .map(|p| crate::colab::read_speaker_adapter(p, &params.profile.id))
                .transpose()?;
            if adapter.is_some() && ref_b64.is_none() {
                return Err("A reference WAV is required for speaker conditioning.".into());
            }
            let resp = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(180))
                .build()
                .map_err(|e| e.to_string())?
                .post(url)
                .json(&json!({
                    "text": clean_text,
                    "model": model,
                    "language": params.language,
                    "voice_id": params.profile.remote_voice_id.as_deref().unwrap_or(&params.profile.id),
                    "speed": params.speed.clamp(0.75, 1.35),
                    "expressiveness": params.expressiveness.clamp(0.0, 1.0),
                    "emotion": params.emotion_hint,
                    "reference_audio_base64": ref_b64,
                    "speaker_adapter": adapter,
                }))
                .send()
                .await
                .map_err(|e| format!("Local Voice Server unreachable ({base}): {e}. Start services/voice-worker/server.py or switch engine."))?;
            if !resp.status().is_success() {
                let code = resp.status().as_u16();
                let txt = resp.text().await.unwrap_or_default();
                return Err(format!("Local Voice Server HTTP {code}: {}", txt.chars().take(240).collect::<String>()));
            }
            if adapter.is_some() {
                adapter_applied = resp.headers().get("X-LocalioSound-Adapter")
                    .is_some_and(|value| value == "speaker-v1");
                if !adapter_applied {
                    return Err("Voice worker did not confirm the speaker adapter. Update the local worker and check the Chatterbox model.".into());
                }
            }
            resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
        }
        "openai_compatible_tts" => {
            let url = validate_provider_url(
                &format!("{base}/v1/audio/speech"),
                local,
                engine.allowed_host.as_deref(),
            )?;
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .map_err(|e| e.to_string())?;
            let mut req = client.post(url).json(&json!({
                "model": model,
                "input": clean_text,
                "voice": params.profile.remote_voice_id.as_deref().unwrap_or("af_bella"),
                "speed": params.speed.clamp(0.75, 1.35),
                "response_format": "wav",
            }));
            if let Some(key) = params.secret.filter(|s| !s.trim().is_empty()) {
                req = req.bearer_auth(key);
            }
            let resp = req.send().await.map_err(|e| {
                let safe = params
                    .secret
                    .map(|s| redact_secrets(&e.to_string(), &[s]))
                    .unwrap_or_else(|| e.to_string());
                format!("TTS API error: {safe}")
            })?;
            if !resp.status().is_success() {
                let code = resp.status().as_u16();
                let txt = resp.text().await.unwrap_or_default();
                return Err(format!("TTS API HTTP {code}: {}", txt.chars().take(240).collect::<String>()));
            }
            resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
        }
        "elevenlabs_voice" => {
            let key = params
                .secret
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Missing ElevenLabs API key in OS Keychain.".to_string())?;
            let voice_id = params
                .profile
                .remote_voice_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("21m00Tcm4TlvDq8ikWAM"); // Rachel default EN voice
            let url = validate_provider_url(
                &format!("{base}/v1/text-to-speech/{voice_id}?output_format=pcm_24000"),
                false,
                engine.allowed_host.as_deref(),
            )?;
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .map_err(|e| e.to_string())?;
            let resp = client
                .post(url)
                .header("xi-api-key", key)
                .json(&json!({
                    "text": clean_text,
                    "model_id": model,
                    "voice_settings": {
                        "stability": (1.0 - params.expressiveness * 0.5).clamp(0.25, 0.85),
                        "similarity_boost": 0.80,
                        "style": (params.expressiveness * 0.5).clamp(0.0, 0.7),
                        "speed": params.speed.clamp(0.75, 1.25)
                    }
                }))
                .send()
                .await
                .map_err(|e| format!("ElevenLabs TTS error: {}", redact_secrets(&e.to_string(), &[key])))?;
            if !resp.status().is_success() {
                let code = resp.status().as_u16();
                let txt = resp.text().await.unwrap_or_default();
                return Err(format!("ElevenLabs HTTP {code}: {}", txt.chars().take(240).collect::<String>()));
            }
            let pcm = resp.bytes().await.map_err(|e| e.to_string())?.to_vec();
            if pcm.len() >= 12 && &pcm[0..4] == b"RIFF" {
                pcm
            } else {
                wrap_pcm16_mono_to_wav(&pcm, 24000)
            }
        }
        other => return Err(format!("Unsupported voice engine kind: {other}")),
    };

    // Ensure PCM WAV (transcode via FFmpeg if remote returned MP3/OGG)
    let wav = if raw_bytes.len() >= 12 && &raw_bytes[0..4] == b"RIFF" && &raw_bytes[8..12] == b"WAVE" {
        raw_bytes
    } else {
        let tools = check_media_tools(params.custom_ffmpeg, None);
        let ffmpeg = tools
            .ffmpeg_path
            .ok_or_else(|| "FFmpeg is required to decode non-WAV TTS response.".to_string())?;
        let tmp_in = std::env::temp_dir().join(format!("ls_tts_in_{}.bin", Uuid::new_v4().simple()));
        let tmp_out = std::env::temp_dir().join(format!("ls_tts_out_{}.wav", Uuid::new_v4().simple()));
        fs::write(&tmp_in, &raw_bytes).map_err(|e| e.to_string())?;
        let res = decode_audio_to_pcm_wav_with_ffmpeg(Path::new(&ffmpeg), &tmp_in, &tmp_out);
        let _ = fs::remove_file(&tmp_in);
        res?;
        let decoded = fs::read(&tmp_out).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp_out);
        decoded
    };

    // Always stamp EU AI Act Art. 50 RIFF metadata on AI-synthesized speech!
    let tagged = ensure_wav_ai_act_metadata(&wav, &format!("{}:{}", engine.kind, model), params.job_id);
    Ok((tagged, adapter_applied))
}

pub fn wrap_pcm16_mono_to_wav(pcm: &[u8], sample_rate: u32) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let byte_rate = sample_rate * 2;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

pub async fn transcribe_audio_stt(
    http: &reqwest::Client,
    engine: &VoiceEngineRecord,
    secret: Option<&str>,
    audio_path: &Path,
    language: &str,
    custom_ffmpeg: Option<&str>,
) -> Result<SttTranscriptionResult, String> {
    let ffmpeg = check_media_tools(custom_ffmpeg, None).ffmpeg_path
        .ok_or_else(|| "FFmpeg is required for speech transcription.".to_string())?;
    transcribe_stt_chunks(&ffmpeg, audio_path, |wav| {
        post_stt_chunk(http, engine, secret, wav, language)
    }).await
}

const STT_RATE: u32 = 16_000;
const STT_CHUNK_BYTES: usize = STT_RATE as usize * 2 * 120;

async fn transcribe_stt_chunks<F, Fut>(
    ffmpeg: &str,
    audio_path: &Path,
    mut transcribe: F,
) -> Result<SttTranscriptionResult, String>
where
    F: FnMut(Vec<u8>) -> Fut,
    Fut: std::future::Future<Output = Result<SttTranscriptionResult, String>>,
{
    use tokio::io::AsyncReadExt;
    // Stream raw mono PCM. Backpressure bounds memory even when STT is slower than decoding.
    let mut child = tokio::process::Command::from(quiet_cmd(ffmpeg))
        .args(["-nostdin", "-v", "error", "-xerror", "-i"])
        .arg(audio_path)
        .args(["-vn", "-ac", "1", "-ar", &STT_RATE.to_string(), "-f", "s16le", "pipe:1"])
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn().map_err(|e| format!("Cannot decode audio for STT: {e}"))?;
    let mut pcm = child.stdout.take().ok_or("Missing FFmpeg audio stream")?;
    let mut result = SttTranscriptionResult { text: String::new(), language: String::new(), cues: Vec::new() };
    let mut buffer = vec![0; STT_CHUNK_BYTES];
    let mut samples = 0u64;
    loop {
        let mut size = 0;
        while size < buffer.len() {
            let count = pcm.read(&mut buffer[size..]).await.map_err(|e| e.to_string())?;
            if count == 0 { break; }
            size += count;
        }
        if size == 0 { break; }
        if size % 2 != 0 { return Err("Incomplete PCM sample in STT input.".into()); }
        let offset = samples as f64 / STT_RATE as f64;
        let duration = (size / 2) as f64 / STT_RATE as f64;
        let part = transcribe(wrap_pcm16_mono_to_wav(&buffer[..size], STT_RATE)).await?;
        if samples == 0 { result.language = part.language; }
        if !result.text.is_empty() && !part.text.is_empty() { result.text.push(' '); }
        result.text.push_str(&part.text);
        for mut cue in part.cues {
            cue.start_sec = offset + cue.start_sec.clamp(0.0, duration);
            cue.end_sec = offset + cue.end_sec.clamp(0.0, duration);
            if cue.end_sec > cue.start_sec { result.cues.push(cue); }
        }
        // Include silence even when the worker emitted no cues for this chunk.
        samples += (size / 2) as u64;
    }
    if !child.wait().await.map_err(|e| e.to_string())?.success() {
        return Err("Incomplete audio decode. No transcript saved.".into());
    }
    if samples == 0 { return Err("No audio to transcribe.".into()); }
    Ok(result)
}

async fn post_stt_chunk(
    http: &reqwest::Client,
    engine: &VoiceEngineRecord,
    secret: Option<&str>,
    bytes: Vec<u8>,
    language: &str,
) -> Result<SttTranscriptionResult, String> {
    let audio_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let base = engine
        .base_url
        .as_deref()
        .unwrap_or("http://127.0.0.1:8880")
        .trim_end_matches('/');
    let local = is_local_voice_engine(&engine.kind)
        || base.contains("127.0.0.1")
        || base.contains("localhost");
    let model = engine.model_id.as_deref().unwrap_or("large-v3-turbo");

    let url = validate_provider_url(&format!("{base}/v1/stt"), local, engine.allowed_host.as_deref())?;
    let mut req = http
        .post(url)
        .timeout(Duration::from_secs(240))
        .json(&json!({
            "audio_base64": audio_b64,
            "model": model,
            "language": language,
            "diarize": true,
        }));
    if let Some(key) = secret.filter(|s| !s.trim().is_empty()) {
        req = req.bearer_auth(key);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("STT server unreachable ({base}): {e}"))?;
    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("STT HTTP {code}: {}", body.chars().take(240).collect::<String>()));
    }
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    let text = val["text"].as_str().unwrap_or("").trim().to_string();
    let lang = val["language"].as_str().unwrap_or(language).to_string();
    let cues: Vec<SttCue> = val["cues"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    Some(SttCue {
                        start_sec: c["start_sec"].as_f64()?,
                        end_sec: c["end_sec"].as_f64()?,
                        speaker: c["speaker"].as_str().unwrap_or("Speaker 1").to_string(),
                        text: c["text"].as_str()?.trim().to_string(),
                    })
                })
                .filter(|c| !c.text.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Ok(SttTranscriptionResult { text, language: lang, cues })
}

// =============================================================================
// 6. Audiobook Mastering & M4B / MP3 / WAV Export
// =============================================================================

fn missing_recording(seg: &SpeechSegmentRecord) -> Option<String> {
    let issue = if seg.audio_path.is_none() && seg.take_count > 0 {
        "outdated"
    } else if !seg.audio_path.as_deref().is_some_and(|p| Path::new(p).is_file()) {
        "missing"
    } else if seg.active_take_index == 0 || matches!(seg.status.as_str(), "draft" | "failed")
        || serde_json::from_str::<Vec<SpeechTakeHistoryEntry>>(&seg.take_history_json)
            .map(|history| history.iter().any(|h| h.take_index == seg.active_take_index && h.stale))
            .unwrap_or(true)
    {
        "outdated"
    } else {
        return None;
    };
    Some(format!("#{} ({issue})", seg.order_index + 1))
}

fn validate_audiobook(chapters: &[(String, Vec<&SpeechSegmentRecord>)]) -> Result<(), String> {
    let mut incomplete = Vec::new();
    if chapters.is_empty() {
        return Err("No chapters to export.".into());
    }
    for (title, segments) in chapters {
        if segments.is_empty() {
            incomplete.push(format!("{title} (empty chapter)"));
        }
        for issue in segments.iter().filter_map(|s| missing_recording(s)) {
            incomplete.push(format!("{title} {issue}"));
        }
    }
    if !incomplete.is_empty() {
        return Err(format!("Complete these recordings before export: {}", incomplete.join(", ")));
    }
    Ok(())
}

pub fn render_audiobook_export(
    title: &str,
    author: &str,
    chapters: &[(String, Vec<&SpeechSegmentRecord>)],
    preset: &str, // "acx" | "podcast" | "wav"
    output_dir: &Path,
    custom_ffmpeg: Option<&str>,
) -> Result<AudiobookExportResult, String> {
    validate_audiobook(chapters)?;
    let tools = check_media_tools(custom_ffmpeg, None);
    let ffmpeg = tools
        .ffmpeg_path
        .ok_or_else(|| "FFmpeg is required to master and export audiobooks.".to_string())?;

    fs::create_dir_all(output_dir).map_err(|e| e.to_string())?;
    let work = std::env::temp_dir().join(format!("ls_ab_{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    // Concatenate all generated segments into one unified 48kHz stereo PCM master + chapter timestamps
    let sr = 48000u32;
    let mut master_l: Vec<f64> = Vec::new();
    let mut master_r: Vec<f64> = Vec::new();
    let mut chapter_marks: Vec<(String, u64, u64)> = Vec::new();
    let mut seg_count = 0usize;

    // ACX standard 0.5s room tone lead-in
    let lead_samples = (sr as f64 * 0.5) as usize;
    master_l.resize(lead_samples, 0.0);
    master_r.resize(lead_samples, 0.0);

    for (ch_title, segs) in chapters {
        let ch_start_ms = ((master_l.len() as f64 / sr as f64) * 1000.0).round() as u64;
        for seg in segs {
            let path = seg.audio_path.as_deref().ok_or("Missing recording.")?;
            let decoded_tmp = work.join(format!("seg_{}.wav", seg_count));
            decode_audio_to_pcm_wav_with_ffmpeg(Path::new(&ffmpeg), Path::new(path), &decoded_tmp)?;
            let bytes = fs::read(&decoded_tmp).map_err(|e| e.to_string())?;
            let (_, l, r) = parse_wav_pcm_stereo_f64(&bytes)
                .filter(|(_, l, _)| !l.is_empty())
                .ok_or_else(|| format!("Unreadable recording: {ch_title} #{}", seg.order_index + 1))?;
            master_l.extend_from_slice(&l);
            master_r.extend_from_slice(&r);
            let pause_samples = ((seg.pause_after_ms.clamp(100, 4000) as f64 / 1000.0) * sr as f64) as usize;
            master_l.resize(master_l.len() + pause_samples, 0.0);
            master_r.resize(master_r.len() + pause_samples, 0.0);
            seg_count += 1;
        }

        // Inter-chapter silence (1.5s)
        let gap = (sr as f64 * 1.5) as usize;
        master_l.resize(master_l.len() + gap, 0.0);
        master_r.resize(master_r.len() + gap, 0.0);
        let ch_end_ms = ((master_l.len() as f64 / sr as f64) * 1000.0).round() as u64;
        chapter_marks.push((ch_title.clone(), ch_start_ms, ch_end_ms));
    }

    // Write raw PCM WAV
    let raw_wav = crate::audio::encode_stereo_f64_to_wav_plain(sr, &master_l, &master_r);
    let tagged_wav = ensure_wav_ai_act_metadata(&raw_wav, "localiosound-audiobook", &format!("ab_{}", compute_bytes_sha256(&raw_wav)[..10].to_string()));
    let raw_path = work.join("master_raw.wav");
    fs::write(&raw_path, &tagged_wav).map_err(|e| e.to_string())?;

    // Write FFMETADATA1 chapters file
    let mut ffmeta = format!(
        ";FFMETADATA1\ntitle={}\nartist={}\ncomment=ai_generated_audio=true;standard=eu-ai-act-art50\n",
        title.replace('\n', " "),
        author.replace('\n', " ")
    );
    for (ct, start_ms, end_ms) in &chapter_marks {
        ffmeta.push_str(&format!(
            "\n[CHAPTER]\nTIMEBASE=1/1000\nSTART={start_ms}\nEND={end_ms}\ntitle={}\n",
            ct.replace('\n', " ")
        ));
    }
    let meta_path = work.join("chapters.ffmeta");
    fs::write(&meta_path, ffmeta).map_err(|e| e.to_string())?;

    let safe_stem: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
        .collect::<String>()
        .trim()
        .to_string();
    let stem = if safe_stem.is_empty() { "Audiobook".to_string() } else { safe_stem };

    let (ext, target_lufs, tp) = match preset {
        "podcast" => ("mp3", -16.0_f64, -1.5_f64),
        "wav" => ("wav", -20.0_f64, -3.0_f64),
        _ => ("m4b", -20.0_f64, -3.0_f64), // ACX / Audible standard
    };
    let out_path = output_dir.join(format!("{stem}.{ext}"));
    let af = format!("loudnorm=I={target_lufs:.1}:TP={tp:.1}:LRA=11");

    let mut args = vec![
        "-y".into(),
        "-nostdin".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        raw_path.to_string_lossy().to_string(),
        "-i".into(),
        meta_path.to_string_lossy().to_string(),
        "-map".into(),
        "0:a".into(),
        "-map_metadata".into(),
        "1".into(),
        "-af".into(),
        af,
    ];
    match ext {
        "m4b" => {
            args.extend([
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "128k".into(),
                "-f".into(),
                "ipod".into(),
            ]);
        }
        "mp3" => {
            args.extend(["-c:a".into(), "libmp3lame".into(), "-b:a".into(), "192k".into()]);
        }
        _ => {
            args.extend(["-c:a".into(), "pcm_s16le".into()]);
        }
    }
    args.push(out_path.to_string_lossy().to_string());

    let output = quiet_cmd(&ffmpeg)
        .args(&args)
        .output()
        .map_err(|e| format!("FFmpeg audiobook export failed: {e}"))?;
    let _ = fs::remove_dir_all(&work);
    if !output.status.success() || !out_path.exists() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Audiobook export failed: {}", stderr.trim()));
    }

    let bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    let duration_sec = (master_l.len() as f64) / (sr as f64);

    Ok(AudiobookExportResult {
        output_path: out_path.to_string_lossy().to_string(),
        format: ext.to_string(),
        duration_sec: (duration_sec * 10.0).round() / 10.0,
        chapter_count: chapter_marks.len(),
        segment_count: seg_count,
        target_lufs,
        bytes,
    })
}

// =============================================================================
// 7. Video Dubbing Pipeline (Demucs M&E Split, Timing Fit, Auto-Duck MP4 Mux)
// =============================================================================

pub fn compute_timing_fit_ratio(slot_sec: f64, dub_sec: f64) -> (f64, bool) {
    if slot_sec <= 0.1 || dub_sec <= 0.05 {
        return (1.0, false);
    }
    let ratio = dub_sec / slot_sec;
    let overflow = ratio > 1.15;
    ((ratio * 100.0).round() / 100.0, overflow)
}

pub fn prepare_video_dub_stems(
    video_path: &Path,
    out_dir: &Path,
    custom_ffmpeg: Option<&str>,
) -> Result<VideoDubStemsResult, String> {
    let tools = check_media_tools(custom_ffmpeg, None);
    let ffmpeg = tools
        .ffmpeg_path
        .ok_or_else(|| "FFmpeg is required for video dubbing preparation.".to_string())?;
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let extracted_wav = out_dir.join("source_audio_48k.wav");
    decode_audio_to_pcm_wav_with_ffmpeg(Path::new(&ffmpeg), video_path, &extracted_wav)?;
    let raw_bytes = fs::read(&extracted_wav).map_err(|e| e.to_string())?;
    let qa = analyze_wav_qa(&raw_bytes, 30);

    // Separate stems (uses neural Demucs if available on PATH, else pure-Rust Mid/Side + 4-band fallback!)
    let stems = separate_stems_wav_with_provenance(&extracted_wav, out_dir, "dub-stems", "dub", false)?;
    mix_dub_stems(&ffmpeg, &stems, &extracted_wav, out_dir, qa.duration_sec)
}

fn mix_dub_stems(
    ffmpeg: &str,
    stems: &[crate::audio::StemFileOutput],
    extracted_wav: &Path,
    out_dir: &Path,
    duration_sec: f64,
) -> Result<VideoDubStemsResult, String> {
    let vocals = stems.iter().find(|s| s.stem_role == "vocals");
    let engine = stems.first().map(|s| s.engine.clone()).unwrap_or_default();
    // Demucs labels its vocals "underscore" for historical reasons. Only the role
    // identifies dialogue. DSP's voice-over bed is already mixed and is not isolated.
    let non_vocals: Vec<&str> = stems.iter()
        .filter(|s| matches!(s.stem_role.as_str(), "drums" | "bass" | "other" | "band_bed"))
        .map(|s| s.file_path.as_str())
        .collect();
    let me_path = out_dir.join("me_background.wav");
    if !non_vocals.is_empty() {
        let mut args = vec!["-y".into(), "-nostdin".into(), "-hide_banner".into(), "-loglevel".into(), "error".into()];
        for nv in &non_vocals {
            args.push("-i".into());
            args.push((*nv).to_string());
        }
        let filter = format!("amix=inputs={}:duration=longest:normalize=0", non_vocals.len());
        args.extend([
            "-filter_complex".into(),
            filter,
            "-c:a".into(),
            "pcm_s16le".into(),
            me_path.to_string_lossy().to_string(),
        ]);
        let st = quiet_cmd(ffmpeg).args(&args).status().map_err(|e| e.to_string())?;
        if !st.success() {
            return Err("Failed to mix the M&E background.".into());
        }
    } else {
        return Err("No background stems available for dubbing.".into());
    }

    Ok(VideoDubStemsResult {
        vocals_isolated: vocals.is_some(),
        vocals_path: vocals.map(|s| s.file_path.clone())
            .unwrap_or_else(|| extracted_wav.to_string_lossy().to_string()),
        me_background_path: me_path.to_string_lossy().to_string(),
        engine,
        duration_sec: (duration_sec * 10.0).round() / 10.0,
    })
}

pub fn extract_speaker_sample_slice(
    vocals_path: &Path,
    start_sec: f64,
    duration_sec: f64,
    out_wav: &Path,
    custom_ffmpeg: Option<&str>,
) -> Result<String, String> {
    let tools = check_media_tools(custom_ffmpeg, None);
    let ffmpeg = tools
        .ffmpeg_path
        .ok_or_else(|| "FFmpeg is required to extract speaker voice sample.".to_string())?;
    let dur = duration_sec.clamp(4.0, 22.0);
    let status = quiet_cmd(&ffmpeg)
        .args([
            "-y",
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", start_sec.max(0.0)),
            "-t",
            &format!("{dur:.3}"),
            "-i",
            &vocals_path.to_string_lossy(),
            "-ac",
            "1",
            "-ar",
            "24000",
            "-c:a",
            "pcm_s16le",
            &out_wav.to_string_lossy(),
        ])
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() || !out_wav.exists() {
        return Err("Failed to slice speaker sample from vocals track.".to_string());
    }
    Ok(out_wav.to_string_lossy().to_string())
}

fn video_stream_duration(ffprobe: &str, path: &Path) -> Result<f64, String> {
    let out = quiet_cmd(ffprobe)
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries",
            "stream=duration:format=duration", "-of", "json"])
        .arg(path).output().map_err(|e| e.to_string())?;
    let probe: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    if !out.status.success() || !probe["streams"][0].is_object() {
        return Err("Cannot read video stream.".into());
    }
    let duration = [&probe["streams"][0]["duration"], &probe["format"]["duration"]]
        .into_iter()
        .filter_map(|v| v.as_str()?.parse::<f64>().ok())
        .find(|d| d.is_finite() && *d > 0.0);
    duration.ok_or_else(|| "Video duration is unknown.".to_string())
}

pub fn render_dubbed_video_mp4(
    video_path: &Path,
    me_background_path: Option<&Path>,
    cues: &[SpeechSegmentRecord],
    dub_gain_db: f64,
    me_duck_db: f64,
    output_path: &Path,
    custom_ffmpeg: Option<&str>,
) -> Result<VideoDubRenderResult, String> {
    let tools = check_media_tools(custom_ffmpeg, None);
    let ffmpeg = tools
        .ffmpeg_path
        .ok_or_else(|| "FFmpeg is required to render dubbed video.".to_string())?;

    let ffprobe = tools.ffprobe_path.ok_or("FFprobe is required to measure video duration.")?;
    let duration_sec = video_stream_duration(&ffprobe, video_path)?;
    let missing: Vec<_> = cues.iter().filter_map(missing_recording).collect();
    if !missing.is_empty() {
        return Err(format!("Complete these dub cues before export: {}", missing.join(", ")));
    }
    let work = std::env::temp_dir().join(format!("ls_dub_mix_{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let sr = 48000u32;
    // Keep only placed dialogue in memory. FFmpeg pads the silent tail to the video length.
    let mut dub_l = Vec::new();
    let mut dub_r = Vec::new();
    let mut overflow_cues = 0usize;
    let mut placed_cues = 0usize;

    let dub_gain = 10.0_f64.powf(dub_gain_db.clamp(-12.0, 12.0) / 20.0);

    for (idx, cue) in cues.iter().enumerate() {
        let audio_p = cue.audio_path.as_deref().ok_or("Missing cue recording.")?;
        let start_s = cue.source_start_sec.unwrap_or(0.0).max(0.0);
        if start_s >= duration_sec {
            return Err(format!("Cue #{} starts beyond the video.", idx + 1));
        }
        let end_s = cue.source_end_sec.unwrap_or(start_s + 3.0).max(start_s + 0.5);
        let slot_dur = end_s - start_s;
        let raw_dur = cue.audio_duration_sec.unwrap_or(slot_dur);
        let (ratio, is_overflow) = compute_timing_fit_ratio(slot_dur, raw_dur);
        if is_overflow {
            overflow_cues += 1;
        }
        // Safe pitch-preserving atempo clamped to 0.88..1.15 (never chipmunk-distorts speech)
        let tempo = ratio.clamp(0.88, 1.15);
        let fitted_wav = work.join(format!("cue_{idx}.wav"));
        let st = quiet_cmd(&ffmpeg)
            .args([
                "-y",
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                audio_p,
                "-ac",
                "2",
                "-ar",
                "48000",
                "-af",
                &format!("atempo={tempo:.3}"),
                "-c:a",
                "pcm_s16le",
                &fitted_wav.to_string_lossy(),
            ])
            .status()
            .map_err(|e| e.to_string())?;
        if !st.success() {
            return Err(format!("Cannot decode cue #{}.", idx + 1));
        }
        if let Ok(bytes) = fs::read(&fitted_wav) {
            if let Some((_s, l, r)) = parse_wav_pcm_stereo_f64(&bytes) {
                let offset = (start_s * sr as f64) as usize;
                let needed = offset + l.len();
                if needed > dub_l.len() {
                    dub_l.resize(needed, 0.0);
                    dub_r.resize(needed, 0.0);
                }
                for i in 0..l.len() {
                    dub_l[offset + i] = (dub_l[offset + i] + l[i] * dub_gain).clamp(-0.98, 0.98);
                    dub_r[offset + i] = (dub_r[offset + i] + r[i] * dub_gain).clamp(-0.98, 0.98);
                }
                placed_cues += 1;
            }
        }
    }

    if placed_cues == 0 || placed_cues != cues.len() {
        let _ = fs::remove_dir_all(&work);
        return Err("Missing or unreadable dubbed audio. Generate all cues before rendering MP4.".into());
    }

    let dub_track_wav = work.join("dub_track_48k.wav");
    let dub_wav_bytes = ensure_wav_ai_act_metadata(
        &crate::audio::encode_stereo_f64_to_wav_plain(sr, &dub_l, &dub_r),
        "localiosound-dubbing",
        &format!("dub_{}", Uuid::new_v4().simple()),
    );
    fs::write(&dub_track_wav, &dub_wav_bytes).map_err(|e| e.to_string())?;

    let mut args = vec![
        "-y".into(),
        "-nostdin".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        video_path.to_string_lossy().to_string(),
        "-i".into(),
        dub_track_wav.to_string_lossy().to_string(),
    ];

    let fit = format!("apad=whole_dur={duration_sec:.6},atrim=duration={duration_sec:.6}");
    if let Some(me) = me_background_path {
        let me_vol = 10.0_f64.powf(me_duck_db.clamp(-24.0, 0.0) / 20.0);
        args.extend([
            "-i".into(),
            me.to_string_lossy().to_string(),
            "-filter_complex".into(),
            format!(
                "[2:a]{fit},volume={me_vol:.3}[me];[1:a]{fit},asplit=2[dub_sc][dub_mix];[me][dub_sc]sidechaincompress=threshold=0.03:ratio=4:attack=20:release=220[me_duck];[dub_mix][me_duck]amix=inputs=2:duration=first:normalize=0,loudnorm=I=-16:TP=-1.5:LRA=11[aout]"
            ),
            "-map".into(),
            "0:v:0".into(),
            "-map".into(),
            "[aout]".into(),
        ]);
    } else {
        args.extend([
            "-map".into(),
            "0:v:0".into(),
            "-map".into(),
            "1:a:0".into(),
            "-af".into(),
            format!("{fit},loudnorm=I=-16:TP=-1.5:LRA=11"),
        ]);
    }

    let _encoder = recommended_video_encoder();
    args.extend([
        "-c:v".into(),
        "copy".into(),
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "192k".into(),
        "-movflags".into(),
        "+faststart".into(),
        output_path.to_string_lossy().to_string(),
    ]);

    let out = quiet_cmd(&ffmpeg)
        .args(&args)
        .output()
        .map_err(|e| format!("FFmpeg dub mux failed: {e}"))?;
    let _ = fs::remove_dir_all(&work);
    if !out.status.success() || !output_path.exists() {
        return Err(format!("FFmpeg dub mux error: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }

    let bytes = fs::metadata(output_path).map(|m| m.len()).unwrap_or(0);
    let duration_sec = video_stream_duration(&ffprobe, output_path)?;
    Ok(VideoDubRenderResult {
        output_path: output_path.to_string_lossy().to_string(),
        duration_sec,
        bytes,
        cue_count: placed_cues,
        overflow_cues,
    })
}

pub fn render_dub_preview_wav(
    me_background_path: Option<&Path>,
    cues: &[SpeechSegmentRecord],
    include_me: bool,
    dub_gain_db: f64,
    me_duck_db: f64,
    out_wav: &Path,
    custom_ffmpeg: Option<&str>,
) -> Result<String, String> {
    let tools = check_media_tools(custom_ffmpeg, None);
    let ffmpeg = tools
        .ffmpeg_path
        .ok_or_else(|| "FFmpeg is required to render dub preview audio.".to_string())?;

    let work = std::env::temp_dir().join(format!("ls_dub_prev_{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let sr = 48000u32;
    let total_end_sec = cues
        .iter()
        .filter_map(|c| c.source_end_sec)
        .fold(6.0_f64, f64::max)
        + 1.5;
    let total_samples = ((total_end_sec * sr as f64) as usize).max(sr as usize * 3);
    let mut dub_l = vec![0.0_f64; total_samples];
    let mut dub_r = vec![0.0_f64; total_samples];
    let dub_gain = 10.0_f64.powf(dub_gain_db.clamp(-12.0, 12.0) / 20.0);
    let mut placed = 0usize;

    for (idx, cue) in cues.iter().enumerate() {
        let Some(audio_p) = cue.audio_path.as_deref() else {
            continue;
        };
        let start_s = cue.source_start_sec.unwrap_or(0.0).max(0.0);
        let end_s = cue.source_end_sec.unwrap_or(start_s + 3.0).max(start_s + 0.5);
        let slot_dur = end_s - start_s;
        let raw_dur = cue.audio_duration_sec.unwrap_or(slot_dur);
        let (ratio, _) = compute_timing_fit_ratio(slot_dur, raw_dur);
        let tempo = ratio.clamp(0.88, 1.15);
        let fitted = work.join(format!("p_{idx}.wav"));
        let st = quiet_cmd(&ffmpeg)
            .args([
                "-y",
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                audio_p,
                "-ac",
                "2",
                "-ar",
                "48000",
                "-af",
                &format!("atempo={tempo:.3}"),
                "-c:a",
                "pcm_s16le",
                &fitted.to_string_lossy(),
            ])
            .status()
            .map_err(|e| e.to_string())?;
        if !st.success() {
            continue;
        }
        if let Ok(bytes) = fs::read(&fitted) {
            if let Some((_s, l, r)) = parse_wav_pcm_stereo_f64(&bytes) {
                let offset = (start_s * sr as f64) as usize;
                let needed = offset + l.len();
                if needed > dub_l.len() {
                    dub_l.resize(needed, 0.0);
                    dub_r.resize(needed, 0.0);
                }
                for i in 0..l.len() {
                    dub_l[offset + i] = (dub_l[offset + i] + l[i] * dub_gain).clamp(-0.98, 0.98);
                    dub_r[offset + i] = (dub_r[offset + i] + r[i] * dub_gain).clamp(-0.98, 0.98);
                }
                placed += 1;
            }
        }
    }

    if placed == 0 {
        let _ = fs::remove_dir_all(&work);
        return Err("Generate at least one dub cue before previewing Dub / Mix audio.".to_string());
    }

    let dub_only = work.join("dub_only.wav");
    fs::write(&dub_only, crate::audio::encode_stereo_f64_to_wav_plain(sr, &dub_l, &dub_r))
        .map_err(|e| e.to_string())?;

    if include_me {
        if let Some(me) = me_background_path.filter(|p| p.exists()) {
            let me_vol = 10.0_f64.powf(me_duck_db.clamp(-24.0, 0.0) / 20.0);
            let out = quiet_cmd(&ffmpeg)
                .args([
                    "-y",
                    "-nostdin",
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-i",
                    &dub_only.to_string_lossy(),
                    "-i",
                    &me.to_string_lossy(),
                    "-filter_complex",
                    &format!(
                        "[1:a]volume={me_vol:.3}[me];[0:a]asplit=2[dub_sc][dub_mix];[me][dub_sc]sidechaincompress=threshold=0.03:ratio=4:attack=20:release=220[me_duck];[dub_mix][me_duck]amix=inputs=2:duration=longest:normalize=0[aout]"
                    ),
                    "-map",
                    "[aout]",
                    "-c:a",
                    "pcm_s16le",
                    &out_wav.to_string_lossy(),
                ])
                .output()
                .map_err(|e| e.to_string())?;
            let _ = fs::remove_dir_all(&work);
            if !out.status.success() || !out_wav.exists() {
                return Err(format!("Dub mix preview failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
            }
            return Ok(out_wav.to_string_lossy().to_string());
        }
    }

    fs::copy(&dub_only, out_wav).map_err(|e| e.to_string())?;
    let _ = fs::remove_dir_all(&work);
    Ok(out_wav.to_string_lossy().to_string())
}

// =============================================================================
// 8. LLM Helpers for Audiobook Auto-Cast & Video Dubbing Isochrony Shortening
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CastSuggestion {
    pub segment_id: String,
    pub speaker: String,
    pub emotion: String,
}

pub async fn llm_auto_cast_segments(
    http: &reqwest::Client,
    llm: &LlmConfigRecord,
    secret: Option<&str>,
    segments: &[(String, String)],
) -> Result<Vec<CastSuggestion>, String> {
    let sys = "You are an audiobook casting director. For each numbered text segment, identify whether it is spoken by 'Narrator' or a specific character name (short 1-2 word name) and pick one emotion from: calm, warm, tense, serious, cheerful, whisper. Respond ONLY with a JSON array of objects: [{\"segment_id\":\"...\",\"speaker\":\"...\",\"emotion\":\"...\"}].";
    let payload = serde_json::to_string(
        &segments
            .iter()
            .map(|(id, text)| json!({ "segment_id": id, "text": text }))
            .collect::<Vec<_>>(),
    )
    .map_err(|e| e.to_string())?;
    let raw = run_llm_completion(http, llm, secret, sys, &payload).await?;
    let cleaned = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    serde_json::from_str::<Vec<CastSuggestion>>(cleaned)
        .map_err(|e| format!("Could not parse LLM Auto-Cast JSON: {e}"))
}

pub async fn llm_fit_dub_cue_isochrony(
    http: &reqwest::Client,
    llm: &LlmConfigRecord,
    secret: Option<&str>,
    source_text: &str,
    current_target: &str,
    target_language: &str,
    slot_duration_sec: f64,
) -> Result<String, String> {
    let target_words = ((slot_duration_sec * 2.55).round() as i32).clamp(2, 60);
    let sys = format!(
        "You are a professional video dubbing script adapter. Rewrite or translate the line into natural spoken '{target_language}' so it fits comfortably inside {slot_duration_sec:.1} seconds (roughly {target_words} words max). Preserve exact meaning and conversational flow. Return ONLY the rewritten line, no quotes or notes."
    );
    let usr = format!(
        "Original: {source_text}\nCurrent draft: {current_target}\nTime slot: {slot_duration_sec:.1}s"
    );
    run_llm_completion(http, llm, secret, &sys, &usr).await
}

// =============================================================================
// 9. ElevenLabs Instant Voice Clone Upload (POST /v1/voices/add)
// =============================================================================

pub fn build_elevenlabs_clone_multipart(
    boundary: &str,
    voice_name: &str,
    description: &str,
    wav_filename: &str,
    wav_bytes: &[u8],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav_bytes.len() + 512);
    let safe_name = voice_name.replace(['\r', '\n', '"'], " ");
    let safe_desc = description.replace(['\r', '\n', '"'], " ");
    let safe_file = wav_filename.replace(['\r', '\n', '"', '/', '\\'], "_");

    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\n{safe_name}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"description\"\r\n\r\n{safe_desc}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"{safe_file}\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

pub async fn clone_voice_to_elevenlabs(
    http: &reqwest::Client,
    profile: &VoiceProfileRecord,
    api_key: &str,
    base_url: Option<&str>,
) -> Result<String, String> {
    if !profile.consent_confirmed {
        return Err("CONSENT_REQUIRED: Confirm voice owner consent before uploading a voice clone to ElevenLabs.".to_string());
    }
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Missing ElevenLabs API key in OS Keychain.".to_string());
    }
    let wav_path = profile
        .prepared_ref_wav_path
        .as_deref()
        .ok_or_else(|| "This voice profile has no prepared local WAV reference sample.".to_string())?;
    let wav_bytes = fs::read(wav_path).map_err(|e| format!("Cannot read reference WAV: {e}"))?;
    if wav_bytes.len() < 1024 {
        return Err("Reference WAV sample is too small for ElevenLabs cloning.".to_string());
    }

    let base = base_url.unwrap_or("https://api.elevenlabs.io").trim_end_matches('/');
    let url = validate_provider_url(&format!("{base}/v1/voices/add"), false, Some("api.elevenlabs.io"))?;
    let boundary = format!("----LocalioSoundBoundary{}", Uuid::new_v4().simple());
    let body = build_elevenlabs_clone_multipart(
        &boundary,
        &profile.name,
        if profile.notes.trim().is_empty() {
            "Private voice profile cloned from LocalioSound Studio"
        } else {
            &profile.notes
        },
        &format!("{}.wav", profile.id),
        &wav_bytes,
    );

    let resp = http
        .post(url)
        .timeout(Duration::from_secs(90))
        .header("xi-api-key", key)
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .body(body)
        .send()
        .await
        .map_err(|e| format!("ElevenLabs clone upload error: {}", redact_secrets(&e.to_string(), &[key])))?;

    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!(
            "ElevenLabs Voice Clone HTTP {code}: {}",
            redact_secrets(&txt, &[key]).chars().take(240).collect::<String>()
        ));
    }
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    val["voice_id"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "ElevenLabs returned no voice_id.".to_string())
}

// =============================================================================
// 10. LoRA / Fine-Tuning Dataset Builder (10-60 min clean clip chunker)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuiltTrainingDataset {
    pub dataset_dir: String,
    pub clip_count: i32,
    pub total_audio_sec: f64,
    pub manifest_path: String,
}

pub fn build_voice_training_dataset(
    profile_id: &str,
    source_audio_paths: &[PathBuf],
    datasets_root: &Path,
    language: &str,
    custom_ffmpeg: Option<&str>,
) -> Result<BuiltTrainingDataset, String> {
    if source_audio_paths.is_empty() {
        return Err("Provide at least one clean audio recording to build a training dataset.".to_string());
    }
    let tools = check_media_tools(custom_ffmpeg, None);
    let ffmpeg = tools
        .ffmpeg_path
        .ok_or_else(|| "FFmpeg is required to slice audio for LoRA dataset building.".to_string())?;

    let dataset_dir = datasets_root.join(format!("{profile_id}_{}", Uuid::new_v4().simple()));
    let clips_dir = dataset_dir.join("clips");
    fs::create_dir_all(&clips_dir).map_err(|e| e.to_string())?;

    let mut clip_entries: Vec<Value> = Vec::new();
    let mut csv_lines = vec!["clip_filename|duration_sec|language|transcript".to_string()];
    let mut total_sec = 0.0_f64;
    let mut clip_idx = 0i32;

    for (src_idx, src) in source_audio_paths.iter().enumerate() {
        let pattern = clips_dir.join(format!("s{src_idx:02}_%04d.wav"));
        let st = quiet_cmd(&ffmpeg)
            .args([
                "-y",
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                &src.to_string_lossy(),
                "-ac",
                "1",
                "-ar",
                "24000",
                "-af",
                "highpass=f=80,alimiter=limit=0.95",
                "-f",
                "segment",
                "-segment_time",
                "8",
                "-c:a",
                "pcm_s16le",
                &pattern.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("FFmpeg dataset slice failed: {e}"))?;
        if !st.success() {
            return Err(format!("Failed slicing audio file {}", src.display()));
        }
    }

    let mut files: Vec<PathBuf> = fs::read_dir(&clips_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("wav"))
        .collect();
    files.sort();

    for clip in files {
        let Ok(bytes) = fs::read(&clip) else { continue };
        let qa = analyze_wav_qa(&bytes, 8);
        // Drop tiny fragments (< 1.5s) or almost silent clips
        if qa.duration_sec < 1.5 || qa.total_silence_ratio > 0.85 {
            let _ = fs::remove_file(&clip);
            continue;
        }
        let fname = clip.file_name().and_then(|n| n.to_str()).unwrap_or("clip.wav").to_string();
        total_sec += qa.duration_sec;
        clip_idx += 1;
        csv_lines.push(format!("{fname}|{:.2}|{language}|", qa.duration_sec));
        clip_entries.push(json!({
            "file": format!("clips/{fname}"),
            "duration_sec": (qa.duration_sec * 100.0).round() / 100.0,
            "lufs": (qa.estimated_lufs * 10.0).round() / 10.0,
            "sha256": compute_bytes_sha256(&bytes),
        }));
    }

    if clip_idx == 0 {
        let _ = fs::remove_dir_all(&dataset_dir);
        return Err("No usable speech clips (>= 1.5s non-silent) were extracted from the input files.".to_string());
    }

    fs::write(dataset_dir.join("metadata.csv"), csv_lines.join("\n")).map_err(|e| e.to_string())?;
    let manifest_path = dataset_dir.join("dataset_manifest.json");
    let manifest = json!({
        "schema_version": 1,
        "voice_profile_id": profile_id,
        "language": language,
        "sample_rate_hz": 24000,
        "clip_count": clip_idx,
        "total_audio_sec": (total_sec * 10.0).round() / 10.0,
        "recommended_lora_steps": ((total_sec / 60.0) * 120.0).round().clamp(200.0, 2000.0) as i32,
        "clips": clip_entries,
    });
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap_or_else(|_| "{}".into()),
    )
    .map_err(|e| e.to_string())?;

    Ok(BuiltTrainingDataset {
        dataset_dir: dataset_dir.to_string_lossy().to_string(),
        clip_count: clip_idx,
        total_audio_sec: (total_sec * 10.0).round() / 10.0,
        manifest_path: manifest_path.to_string_lossy().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::StudioDb;

    #[test]
    fn normalizes_english_currencies_abbrevs_and_dictionary() {
        let rules = vec![PronunciationRuleRecord {
            id: "r1".into(),
            project_id: None,
            language: "en".into(),
            pattern: "Localio".into(),
            replacement: "Loh-KAH-lee-oh".into(),
            is_regex: false,
            enabled: true,
            created_at: "2026-12-31T00:00:00Z".into(),
        }];
        let out = normalize_speech_text("Dr. Smith paid $42.50 at Localio — 75% off!", "en", &rules);
        assert!(out.contains("Doctor Smith"));
        assert!(out.contains("42 dollars and 50 cents"));
        assert!(out.contains("Loh-KAH-lee-oh"));
        assert!(out.contains("75 percent"));
    }

    #[test]
    fn normalizes_czech_dates_currencies_and_abbreviations() {
        let out = normalize_speech_text(
            "Ing. Novák dne 31. 12. 2026 zaplatil 250 Kč (tj. 75 % slevy, např. 12,50 €).",
            "cs",
            &[],
        );
        assert!(out.contains("inženýr Novák"));
        assert!(out.contains("31. prosince 2026"));
        assert!(out.contains("250 korun"));
        assert!(out.contains("to jest"));
        assert!(out.contains("75 procent"));
        assert!(out.contains("například"));
        assert!(out.contains("12 celých 50 eur"));
    }

    #[test]
    fn builds_valid_elevenlabs_multipart_body() {
        let body = build_elevenlabs_clone_multipart("BOUND", "Elena", "Warm voice", "ref.wav", b"RIFF1234WAVE");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--BOUND"));
        assert!(text.contains("name=\"name\"\r\n\r\nElena"));
        assert!(text.contains("filename=\"ref.wav\""));
        assert!(text.contains("RIFF1234WAVE"));
        assert!(text.contains("--BOUND--"));
    }

    #[test]
    fn computes_wer_and_missing_words_accurately() {
        let (wer_ok, missing_ok) = compute_wer("The harbor was quiet tonight.", "the harbor was quiet tonight");
        assert_eq!(wer_ok, 0.0);
        assert!(missing_ok.is_empty());

        let (wer_miss, missing) = compute_wer("Did you hear that she whispered", "Did you hear she whispered");
        assert!(wer_miss > 0.10);
        assert!(missing.contains(&"that".to_string()));
    }

    #[test]
    fn chunks_markdown_chapters_on_sentence_boundaries() {
        let book = "# Chapter 1: Dawn\n\nFirst sentence is short. Second sentence is also short.\n\n# Chapter 2: Dusk\n\nNight fell over the harbor.";
        let parsed = parse_markdown_or_text_book(book, "Untitled");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].title, "Chapter 1: Dawn");
        assert_eq!(parsed[1].title, "Chapter 2: Dusk");
    }

    #[test]
    fn timing_fit_flags_overflow_above_115_percent() {
        let (r1, ov1) = compute_timing_fit_ratio(4.0, 4.3);
        assert!(!ov1);
        assert!(r1 <= 1.15);

        let (r2, ov2) = compute_timing_fit_ratio(3.7, 4.6);
        assert!(ov2);
        assert!(r2 > 1.15);
    }

    #[test]
    fn voice_db_seeds_defaults_and_persists_projects() {
        let db = StudioDb::open_in_memory().unwrap();
        let engines = db.list_voice_engines().unwrap();
        assert!(engines.len() >= 4);
        let voices = db.list_voice_profiles().unwrap();
        assert!(voices.len() >= 2);
        let proj = db
            .create_speech_project("audiobook", "Test Book", "en", "en", None, Some(&voices[0].id))
            .unwrap();
        assert_eq!(proj.title, "Test Book");
        assert_eq!(proj.mastering_preset, "acx");
    }

    #[tokio::test]
    async fn stt_bounds_payloads_and_preserves_time_through_silent_chunks() {
        let Some(ffmpeg) = check_media_tools(None, None).ffmpeg_path else { return; };
        let path = std::env::temp_dir().join(format!("ls_stt_{}.wav", Uuid::new_v4().simple()));
        let status = quiet_cmd(&ffmpeg)
            .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo",
                   "-t", "241", "-c:a", "pcm_s16le"])
            .arg(&path).status().unwrap();
        assert!(status.success());
        assert!(fs::metadata(&path).unwrap().len() * 4 / 3 > 50 * 1024 * 1024);
        let mut count = 0;
        let result = transcribe_stt_chunks(&ffmpeg, &path, |wav| {
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[22..24], &1u16.to_le_bytes());
            assert_eq!(&wav[24..28], &16_000u32.to_le_bytes());
            assert!(wav.len().div_ceil(3) * 4 + 1024 < 50 * 1024 * 1024);
            count += 1;
            let part = count;
            async move {
                let mut chunk = SttTranscriptionResult {
                    language: "cs".into(), text: String::new(), cues: Vec::new(),
                };
                if part != 2 {
                    chunk.text = part.to_string();
                    chunk.cues.push(SttCue {
                        start_sec: 0.25, end_sec: 1.5, speaker: "Voice".into(), text: chunk.text.clone(),
                    });
                }
                Ok(chunk)
            }
        }).await;
        let _ = fs::remove_file(&path);
        let result = result.unwrap();
        assert_eq!(count, 3);
        assert_eq!(result.text, "1 3");
        assert_eq!(result.cues[1].start_sec, 240.25);
        assert_eq!(result.cues[1].end_sec, 241.0);
    }

    #[test]
    fn demucs_vocal_role_stays_out_of_me_and_fallback_is_flagged() {
        let Some(ffmpeg) = check_media_tools(None, None).ffmpeg_path else { return; };
        let dir = std::env::temp_dir().join(format!("ls_stems_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let mut stems = Vec::new();
        for role in ["bass", "drums", "other", "vocals"] {
            let samples = vec![if role == "vocals" { 0.5 } else { 0.0 }; 4800];
            let path = dir.join(format!("{role}.wav"));
            let wav = crate::audio::encode_stereo_f64_to_wav_plain(48000, &samples, &samples);
            fs::write(&path, &wav).unwrap();
            stems.push(crate::audio::StemFileOutput {
                stem_kind: "underscore".into(), stem_role: role.into(), label: role.into(),
                file_path: path.to_string_lossy().to_string(), file_bytes: wav.len() as i64,
                duration_sec: 0.1, engine: "demucs".into(),
            });
        }
        let source = dir.join("source_audio_48k.wav");
        let result = mix_dub_stems(&ffmpeg, &stems, &source, &dir, 0.1).unwrap();
        assert!(result.vocals_isolated);
        assert!(result.vocals_path.ends_with("vocals.wav"));
        let mix = fs::read(result.me_background_path).unwrap();
        let (_, l, r) = parse_wav_pcm_stereo_f64(&mix).unwrap();
        assert!(!l.is_empty() && l.iter().chain(&r).all(|s| *s == 0.0));
        stems.pop();
        let fallback = mix_dub_stems(&ffmpeg, &stems, &source, &dir, 0.1).unwrap();
        assert!(!fallback.vocals_isolated);
        assert_eq!(Path::new(&fallback.vocals_path), source);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ffmpeg_e2e_voice_sample_prep_audiobook_m4b_and_dub_mp4() {
        let tools = check_media_tools(None, None);
        let Some(ffmpeg) = tools.ffmpeg_path else {
            return; // skip cleanly if ffmpeg not installed on test runner
        };
        let root = std::env::temp_dir().join(format!("ls_voice_e2e_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&root).unwrap();

        // 1) Synthesize a clean 48kHz stereo test WAV and test prepare_voice_sample_wav
        let sr = 48000u32;
        let n = sr as usize * 3;
        let mut l = vec![0.0_f64; n];
        for i in 0..n {
            let t = i as f64 / sr as f64;
            l[i] = 0.25 * (2.0 * std::f64::consts::PI * 220.0 * t).sin();
        }
        let raw_wav = crate::audio::encode_stereo_f64_to_wav_plain(sr, &l, &l);
        let src_wav = root.join("sample_in.wav");
        fs::write(&src_wav, &raw_wav).unwrap();

        let prepared = prepare_voice_sample_wav(&src_wav, &root.join("voices"), "vp_test", Some(&ffmpeg)).unwrap();
        assert!(Path::new(&prepared.wav_path).exists());
        assert_eq!(prepared.qa.sample_rate_hz, 24000);
        assert!(!prepared.peaks_hex.is_empty());

        // 1b) LoRA dataset builder slices clean WAV clips and writes metadata.csv + dataset_manifest.json
        let ds = build_voice_training_dataset(
            "vp_test",
            &[src_wav.clone()],
            &root.join("datasets"),
            "en",
            Some(&ffmpeg),
        )
        .unwrap();
        assert!(ds.clip_count >= 1);
        assert!(Path::new(&ds.manifest_path).exists());
        assert!(Path::new(&ds.dataset_dir).join("metadata.csv").exists());

        // 2) End-to-end Audiobook M4B export with chapters & ACX -20 LUFS mastering
        let seg = SpeechSegmentRecord {
            id: "seg_e2e".into(),
            project_id: "sp_e2e".into(),
            chapter_id: Some("ch_1".into()),
            order_index: 0,
            speaker_label: "Narrator".into(),
            voice_profile_id: Some("vp_test".into()),
            source_text: "Testing chapter one.".into(),
            target_text: "Testing chapter one.".into(),
            normalized_text: "Testing chapter one.".into(),
            emotion_hint: "calm".into(),
            speed_ratio: 1.0,
            pause_after_ms: 300,
            source_start_sec: Some(0.2),
            source_end_sec: Some(2.8),
            target_start_sec: Some(0.2),
            target_end_sec: Some(2.8),
            audio_path: Some(prepared.wav_path.clone()),
            audio_duration_sec: Some(2.6),
            peaks_hex: Some(prepared.peaks_hex.clone()),
            take_count: 1,
            active_take_index: 1,
            take_history_json: "[]".into(),
            status: "ready".into(),
            qa_wer: None,
            qa_notes: None,
            spoken_transcript: None,
            created_at: "2026-12-31T00:00:00Z".into(),
            updated_at: "2026-12-31T00:00:00Z".into(),
        };
        let mut missing = seg.clone();
        missing.audio_path = None;
        missing.order_index = 1;
        missing.take_count = 0;
        let mut stale = missing.clone();
        stale.order_index = 2;
        stale.take_count = 1;
        let error = validate_audiobook(&[
            ("One".into(), vec![&seg]),
            ("Two".into(), vec![&missing, &stale]),
            ("Three".into(), vec![]),
        ]).unwrap_err();
        assert!(error.contains("Two #2 (missing)") && error.contains("Two #3 (outdated)"));
        assert!(error.contains("Three (empty chapter)"));
        let ab = render_audiobook_export(
            "E2E Harbor",
            "LocalioSound",
            &[("Chapter 1".into(), vec![&seg])],
            "acx",
            &root.join("out_ab"),
            Some(&ffmpeg),
        )
        .unwrap();
        assert_eq!(ab.format, "m4b");
        assert!(ab.bytes > 1000);
        assert_eq!(ab.chapter_count, 1);

        // 3) End-to-end Video Dubbing: create tiny synthetic MP4 -> prepare M&E -> preview WAV -> final MP4 mux
        let synth_mp4 = root.join("input_video.mp4");
        let st = quiet_cmd(&ffmpeg)
            .args([
                "-y",
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=320x180:d=30",
                "-i",
                &src_wav.to_string_lossy(),
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-af",
                "apad=whole_dur=30",
                "-t",
                "30",
                &synth_mp4.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(st.success() && synth_mp4.exists());
        {
            let stems = prepare_video_dub_stems(&synth_mp4, &root.join("dub_stems"), Some(&ffmpeg)).unwrap();
            assert!(Path::new(&stems.vocals_path).exists());
            assert!(Path::new(&stems.me_background_path).exists());

            let prev_wav = root.join("preview_mix.wav");
            let prev = render_dub_preview_wav(
                Some(Path::new(&stems.me_background_path)),
                &[seg.clone()],
                true,
                0.0,
                -6.0,
                &prev_wav,
                Some(&ffmpeg),
            )
            .unwrap();
            assert!(Path::new(&prev).exists());

            let dub_mp4 = root.join("dubbed_out.mp4");
            let dub_res = render_dubbed_video_mp4(
                &synth_mp4,
                Some(Path::new(&stems.me_background_path)),
                std::slice::from_ref(&seg),
                0.0,
                -6.0,
                &dub_mp4,
                Some(&ffmpeg),
            )
            .unwrap();
            assert!(dub_res.bytes > 1000);
            assert_eq!(dub_res.cue_count, 1);
            assert_eq!(dub_res.overflow_cues, 0);
            assert!((dub_res.duration_sec - 30.0).abs() < 0.05);
            let probe = Path::new(tools.ffprobe_path.as_deref().unwrap());
            let output = crate::media::probe_video(probe, &dub_mp4).unwrap();
            assert!(output.has_audio && (output.duration_sec - 30.0).abs() < 0.1);
            let no_me = render_dubbed_video_mp4(
                &synth_mp4, None, &[seg], 0.0, -6.0, &dub_mp4, Some(&ffmpeg),
            ).unwrap();
            assert!((no_me.duration_sec - 30.0).abs() < 0.05);
        }

        let _ = fs::remove_dir_all(&root);
    }
}
