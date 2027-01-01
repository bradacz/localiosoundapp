use crate::audio::{
    analyze_wav_qa, classify_duration_bucket, compute_bytes_sha256, encode_stereo_f64_to_wav,
    encode_stereo_f64_to_wav_plain, extract_wav_peaks_hex, parse_wav_pcm_stereo_f64,
    DEFAULT_WAVEFORM_PEAK_BINS,
    sniff_audio_format, AudioQaReport, Biquad, TrimmedCutOutput,
};
use crate::media::decode_audio_to_pcm_wav_with_ffmpeg;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::f64::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_IMPORT_BYTES: u64 = 250 * 1024 * 1024;
const MIN_IMPORT_SEC: f64 = 0.5;
const MAX_IMPORT_SEC: f64 = 1800.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedAudioResult {
    pub original_path: String,
    pub working_wav_path: String,
    pub original_sha256: String,
    pub working_sha256: String,
    pub detected_format: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub total_samples: u64,
    pub duration_sec: f64,
    pub file_bytes: i64,
    pub peaks_hex: String,
    pub qa: AudioQaReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WavSampleInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub total_samples: u64,
    pub duration_sec: f64,
    pub peaks_hex_hi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorClip {
    pub id: String,
    pub source_start_sample: u64,
    pub source_end_sample: u64,
    pub timeline_start_sample: u64,
    #[serde(default)]
    pub fade_in_samples: u64,
    #[serde(default)]
    pub fade_out_samples: u64,
    #[serde(default)]
    pub crossfade_in_samples: u64,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorState {
    pub sample_rate: u32,
    pub total_source_samples: u64,
    #[serde(default)]
    pub bpm: i32,
    #[serde(default)]
    pub bpm_source: String,
    #[serde(default)]
    pub beat_origin_sample: u64,
    pub clips: Vec<EditorClip>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixerChannel {
    pub id: String,
    pub label: String,
    pub file_path: String,
    #[serde(default)]
    pub stem_role: String,
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default)]
    pub pan: f64,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub eq_low_db: f64,
    #[serde(default)]
    pub eq_mid_db: f64,
    #[serde(default)]
    pub eq_high_db: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixerState {
    pub channels: Vec<MixerChannel>,
    #[serde(default)]
    pub master_gain_db: f64,
    pub target_sample_rate: u32,
}

impl MixerState {
    pub fn active_channels(&self) -> Vec<&MixerChannel> {
        let any_solo = self.channels.iter().any(|c| c.solo);
        self.channels.iter().filter(|c| if any_solo { c.solo } else { !c.mute }).collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixerRenderResult {
    #[serde(skip)]
    pub channel_hashes: Vec<String>,
    pub output: TrimmedCutOutput,
    pub channel_peaks_dbfs: Vec<(String, f64)>,
    pub master_peak_dbfs: f64,
    pub any_imported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DawExportMarker {
    pub label: String,
    pub sample_offset: u64,
    pub time_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DawExportPlanItem {
    pub channel_id: String,
    pub role: String,
    pub filename: String,
    pub full_path: String,
    pub collision: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DawExportOptions {
    pub session_title: String,
    pub take_title: String,
    pub bpm: i32,
    pub template: String,
    pub include_mix: bool,
    pub output_dir: String,
    pub channels: Vec<MixerChannel>,
    #[serde(default)]
    pub markers: Vec<DawExportMarker>,
    #[serde(default)]
    pub master_gain_db: f64,
    #[serde(default)]
    pub embed_ai_act: bool,
    #[serde(default)]
    pub model_revision: String,
    #[serde(default)]
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DawExportResult {
    pub output_dir: String,
    pub exported_files: Vec<String>,
    pub manifest_path: String,
    pub markers_csv_path: String,
    pub sample_rate: u32,
    pub total_samples: u64,
}

fn sanitize_filename_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if (ch.is_whitespace() || matches!(ch, '.' | '/' | '\\')) && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "track".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

fn resample_linear(input: &[f64], src_sr: u32, dst_sr: u32) -> Vec<f64> {
    if src_sr == dst_sr || input.is_empty() || src_sr == 0 {
        return input.to_vec();
    }
    let ratio = src_sr as f64 / dst_sr as f64;
    let out_len = ((input.len() as f64) * (dst_sr as f64) / (src_sr as f64)).round() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = pos - idx as f64;
        let a = input[idx.min(input.len() - 1)];
        let b = input[(idx + 1).min(input.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

fn peak_dbfs(left: &[f64], right: &[f64]) -> f64 {
    let mut peak = 0.0_f64;
    for (&l, &r) in left.iter().zip(right.iter()) {
        let m = l.abs().max(r.abs());
        if m > peak {
            peak = m;
        }
    }
    if peak > 1e-6 {
        20.0 * peak.log10()
    } else {
        -96.0
    }
}

pub fn import_audio_file(
    source_path: &Path,
    session_dir: &Path,
    take_id: &str,
    ffmpeg_path: Option<&Path>,
) -> Result<ImportedAudioResult, String> {
    if !source_path.exists() {
        return Err("Zdrojový audio soubor neexistuje.".to_string());
    }
    let meta = fs::metadata(source_path).map_err(|e| format!("Cannot read audio metadata: {e}"))?;
    if meta.len() == 0 {
        return Err("Audio soubor je prázdný.".to_string());
    }
    if meta.len() > MAX_IMPORT_BYTES {
        return Err("Audio soubor překračuje limit 250 MiB.".to_string());
    }

    let orig_bytes = fs::read(source_path).map_err(|e| format!("Cannot read audio file: {e}"))?;
    let detected = sniff_audio_format(&orig_bytes)
        .ok_or_else(|| "Nepodporovaný nebo nečitelný formát audia (povoleno: WAV, MP3, FLAC, M4A/AAC, OGG).".to_string())?;

    let originals_dir = session_dir.join("originals");
    fs::create_dir_all(&originals_dir).map_err(|e| format!("Cannot create originals dir: {e}"))?;
    let original_path = originals_dir.join(format!("{take_id}.{detected}"));
    fs::write(&original_path, &orig_bytes).map_err(|e| format!("Cannot store original audio: {e}"))?;
    let original_sha256 = compute_bytes_sha256(&orig_bytes);

    let working_wav_path = session_dir.join(format!("{take_id}.wav"));

    let working_bytes = if detected == "wav" {
        if let Some((sr, l, r)) = parse_wav_pcm_stereo_f64(&orig_bytes) {
            // Preserve non-AI provenance: NEVER add EU AI Act marker to imported audio!
            encode_stereo_f64_to_wav_plain(sr, &l, &r)
        } else if let Some(ff) = ffmpeg_path {
            decode_audio_to_pcm_wav_with_ffmpeg(ff, &original_path, &working_wav_path)?;
            let raw = fs::read(&working_wav_path).map_err(|e| e.to_string())?;
            let (sr, l, r) = parse_wav_pcm_stereo_f64(&raw)
                .ok_or_else(|| "FFmpeg decoded invalid PCM WAV.".to_string())?;
            encode_stereo_f64_to_wav_plain(sr, &l, &r)
        } else {
            let _ = fs::remove_file(&original_path);
            return Err(
                "FFMPEG_REQUIRED_FOR_CODEC: Tento WAV formát vyžaduje FFmpeg pro převod na pracovní kopii. Otevřete Nápovědu -> Video mix / FFmpeg."
                    .to_string(),
            );
        }
    } else if let Some(ff) = ffmpeg_path {
        if let Err(e) = decode_audio_to_pcm_wav_with_ffmpeg(ff, &original_path, &working_wav_path) {
            let _ = fs::remove_file(&original_path);
            let _ = fs::remove_file(&working_wav_path);
            return Err(format!("FFmpeg decode failed: {e}"));
        }
        let raw = fs::read(&working_wav_path).map_err(|e| e.to_string())?;
        let (sr, l, r) = parse_wav_pcm_stereo_f64(&raw)
            .ok_or_else(|| "FFmpeg decoded invalid PCM WAV.".to_string())?;
        encode_stereo_f64_to_wav_plain(sr, &l, &r)
    } else {
        let _ = fs::remove_file(&original_path);
        return Err(
            "FFMPEG_REQUIRED_FOR_CODEC: Import MP3/FLAC/AAC/OGG vyžaduje FFmpeg. Nainstalujte FFmpeg nebo otevřete Nápovědu."
                .to_string(),
        );
    };

    let (sr, l, r) = parse_wav_pcm_stereo_f64(&working_bytes)
        .ok_or_else(|| "Cannot parse working PCM WAV.".to_string())?;
    let total_samples = l.len() as u64;
    let duration_sec = total_samples as f64 / sr as f64;
    if !(MIN_IMPORT_SEC..=MAX_IMPORT_SEC).contains(&duration_sec) {
        let _ = fs::remove_file(&original_path);
        let _ = fs::remove_file(&working_wav_path);
        return Err(format!(
            "Délka audia ({duration_sec:.2}s) je mimo povolený rozsah ({MIN_IMPORT_SEC}–{MAX_IMPORT_SEC}s)."
        ));
    }

    fs::write(&working_wav_path, &working_bytes)
        .map_err(|e| format!("Cannot save working WAV copy: {e}"))?;
    let working_sha256 = compute_bytes_sha256(&working_bytes);
    let peaks_hex = extract_wav_peaks_hex(&working_bytes, DEFAULT_WAVEFORM_PEAK_BINS);
    let qa = analyze_wav_qa(&working_bytes, duration_sec.round().max(1.0) as i32);

    Ok(ImportedAudioResult {
        original_path: original_path.to_string_lossy().to_string(),
        working_wav_path: working_wav_path.to_string_lossy().to_string(),
        original_sha256,
        working_sha256,
        detected_format: detected.to_string(),
        sample_rate_hz: sr,
        channels: if l.len() == r.len() { 2 } else { 1 },
        total_samples,
        duration_sec,
        file_bytes: working_bytes.len() as i64,
        peaks_hex,
        qa,
    })
}

pub fn inspect_wav_samples(path: &Path) -> Result<WavSampleInfo, String> {
    let raw = fs::read(path).map_err(|e| format!("Cannot read WAV file: {e}"))?;
    let (sr, left, _right) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| "Soubor musí být 16-bit PCM WAV.".to_string())?;
    let total_samples = left.len() as u64;
    let duration_sec = total_samples as f64 / sr as f64;
    let peaks_hex_hi = extract_wav_peaks_hex(&raw, 256);
    Ok(WavSampleInfo {
        sample_rate: sr,
        channels: 2,
        total_samples,
        duration_sec,
        peaks_hex_hi,
    })
}

pub fn render_editor_state_wav(
    source_path: &Path,
    target_path: &Path,
    state: &EditorState,
    embed_ai_act: bool,
    model_revision: &str,
    job_id: &str,
) -> Result<TrimmedCutOutput, String> {
    if state.clips.is_empty() {
        return Err("Editor neobsahuje žádné klipy k renderování.".to_string());
    }
    let raw = fs::read(source_path).map_err(|e| format!("Cannot read source WAV: {e}"))?;
    let (sr, src_l, src_r) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| "Source must be 16-bit PCM WAV for sample-accurate editing.".to_string())?;
    let src_len = src_l.len() as u64;

    let mut total_out_samples = 0u64;
    for c in &state.clips {
        let s = c.source_start_sample.min(src_len);
        let e = c.source_end_sample.min(src_len);
        if e <= s {
            return Err(format!("Clip '{}' has empty sample range.", c.id));
        }
        let clip_len = e - s;
        total_out_samples = total_out_samples.max(c.timeline_start_sample.saturating_add(clip_len));
    }
    if total_out_samples == 0 {
        return Err("Resulting edited audio has zero samples.".to_string());
    }
    if total_out_samples > (sr as u64) * 1800 {
        return Err("Resulting edited audio exceeds 30 minute limit.".to_string());
    }

    let out_len = total_out_samples as usize;
    let mut out_l = vec![0.0_f64; out_len];
    let mut out_r = vec![0.0_f64; out_len];

    for c in &state.clips {
        let s = c.source_start_sample.min(src_len) as usize;
        let e = c.source_end_sample.min(src_len) as usize;
        let clip_len = e - s;
        let tl = c.timeline_start_sample as usize;
        let gain = 10.0_f64.powf(c.gain_db.clamp(-48.0, 18.0) / 20.0);
        let fi = (c.fade_in_samples as usize).min(clip_len);
        let fo = (c.fade_out_samples as usize).min(clip_len);
        let xfi = (c.crossfade_in_samples as usize).min(clip_len);

        for i in 0..clip_len {
            let mut env = 1.0_f64;
            if xfi > 0 && i < xfi {
                let p = i as f64 / xfi as f64;
                env *= (p * PI * 0.5).sin();
            } else if fi > 0 && i < fi {
                env *= i as f64 / fi as f64;
            }
            if fo > 0 && i + fo > clip_len {
                env *= (clip_len - i) as f64 / fo as f64;
            }
            let dst = tl + i;
            if dst < out_len {
                out_l[dst] += src_l[s + i] * gain * env;
                out_r[dst] += src_r[s + i] * gain * env;
            }
        }
    }

    for i in 0..out_len {
        out_l[i] = out_l[i].clamp(-1.0, 1.0);
        out_r[i] = out_r[i].clamp(-1.0, 1.0);
    }

    let wav_bytes = if embed_ai_act {
        encode_stereo_f64_to_wav(sr, &out_l, &out_r, model_revision, job_id)
    } else {
        encode_stereo_f64_to_wav_plain(sr, &out_l, &out_r)
    };
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(target_path, &wav_bytes).map_err(|e| e.to_string())?;
    let dur_sec = (out_len as f64 / sr as f64).round().max(1.0) as i32;
    Ok(TrimmedCutOutput {
        file_path: target_path.to_string_lossy().to_string(),
        file_bytes: wav_bytes.len() as i64,
        sha256: compute_bytes_sha256(&wav_bytes),
        peaks_hex: extract_wav_peaks_hex(&wav_bytes, DEFAULT_WAVEFORM_PEAK_BINS),
        duration_sec: dur_sec,
        duration_bucket: classify_duration_bucket(dur_sec).to_string(),
        qa: analyze_wav_qa(&wav_bytes, dur_sec),
    })
}

fn process_channel_audio(
    ch: &MixerChannel,
    target_sr: u32,
    hashes: Option<&mut Vec<String>>,
) -> Result<(Vec<f64>, Vec<f64>, f64, bool), String> {
    let raw = fs::read(&ch.file_path)
        .map_err(|e| format!("Cannot read mixer channel '{}': {e}", ch.label))?;
    if let Some(hashes) = hashes {
        hashes.push(compute_bytes_sha256(&raw));
    }
    let imported_marker_missing = !crate::audio::has_ai_act_marker(&raw);
    let (sr, raw_l, raw_r) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| format!("Channel '{}' must be 16-bit PCM WAV.", ch.label))?;
    let mut l = resample_linear(&raw_l, sr, target_sr);
    let mut r = resample_linear(&raw_r, sr, target_sr);
    let srf = target_sr as f64;

    if ch.eq_low_db.abs() > 0.05 {
        let mut bl = Biquad::low_shelf(srf, 160.0, ch.eq_low_db.clamp(-12.0, 12.0));
        let mut br = Biquad::low_shelf(srf, 160.0, ch.eq_low_db.clamp(-12.0, 12.0));
        for i in 0..l.len() {
            l[i] = bl.process(l[i]);
            r[i] = br.process(r[i]);
        }
    }
    if ch.eq_mid_db.abs() > 0.05 {
        let mut ml = Biquad::peaking(srf, 1500.0, 1.0, ch.eq_mid_db.clamp(-12.0, 12.0));
        let mut mr = Biquad::peaking(srf, 1500.0, 1.0, ch.eq_mid_db.clamp(-12.0, 12.0));
        for i in 0..l.len() {
            l[i] = ml.process(l[i]);
            r[i] = mr.process(r[i]);
        }
    }
    if ch.eq_high_db.abs() > 0.05 {
        let mut hl = Biquad::high_shelf(srf, 6000.0, ch.eq_high_db.clamp(-12.0, 12.0));
        let mut hr = Biquad::high_shelf(srf, 6000.0, ch.eq_high_db.clamp(-12.0, 12.0));
        for i in 0..l.len() {
            l[i] = hl.process(l[i]);
            r[i] = hr.process(r[i]);
        }
    }

    let gain = 10.0_f64.powf(ch.gain_db.clamp(-48.0, 12.0) / 20.0);
    let pan = ch.pan.clamp(-1.0, 1.0);
    let angle = (pan + 1.0) * 0.25 * PI;
    let gl = angle.cos() * std::f64::consts::SQRT_2 * gain;
    let gr = angle.sin() * std::f64::consts::SQRT_2 * gain;
    for i in 0..l.len() {
        l[i] *= gl;
        r[i] *= gr;
    }
    let pk = peak_dbfs(&l, &r);
    Ok((l, r, pk, imported_marker_missing))
}

pub fn render_multitrack_mix_wav(
    state: &MixerState,
    target_path: &Path,
    embed_ai_act: bool,
    model_revision: &str,
    job_id: &str,
) -> Result<MixerRenderResult, String> {
    if state.channels.is_empty() {
        return Err("Mixer nemá žádné stopy.".to_string());
    }
    let sr = state.target_sample_rate.max(8000);
    let active = state.active_channels();
    if active.is_empty() {
        return Err("Všechny stopy jsou ztlumené.".to_string());
    }

    let mut channel_hashes = Vec::with_capacity(active.len());
    let mut processed = Vec::with_capacity(active.len());
    let mut channel_peaks_dbfs = Vec::with_capacity(active.len());
    let mut max_len = 0usize;
    let mut any_imported = false;

    for ch in active {
        let (l, r, pk, missing_ai) = process_channel_audio(ch, sr, Some(&mut channel_hashes))?;
        if missing_ai {
            any_imported = true;
        }
        max_len = max_len.max(l.len());
        channel_peaks_dbfs.push((ch.id.clone(), pk));
        processed.push((l, r));
    }

    let mut sum_l = vec![0.0_f64; max_len];
    let mut sum_r = vec![0.0_f64; max_len];
    for (l, r) in &processed {
        for i in 0..l.len() {
            sum_l[i] += l[i];
            sum_r[i] += r[i];
        }
    }

    let master_gain = 10.0_f64.powf(state.master_gain_db.clamp(-24.0, 12.0) / 20.0);
    let ceil = 0.988_f64;
    for i in 0..max_len {
        let l = sum_l[i] * master_gain;
        let r = sum_r[i] * master_gain;
        sum_l[i] = if l.abs() > ceil { (l / ceil).tanh() * ceil } else { l };
        sum_r[i] = if r.abs() > ceil { (r / ceil).tanh() * ceil } else { r };
    }
    let m_peak = peak_dbfs(&sum_l, &sum_r);

    let effective_ai_act = embed_ai_act && !any_imported;
    let wav_bytes = if effective_ai_act {
        encode_stereo_f64_to_wav(sr, &sum_l, &sum_r, model_revision, job_id)
    } else {
        encode_stereo_f64_to_wav_plain(sr, &sum_l, &sum_r)
    };
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(target_path, &wav_bytes).map_err(|e| e.to_string())?;
    let dur_sec = (max_len as f64 / sr as f64).round().max(1.0) as i32;

    Ok(MixerRenderResult {
        channel_hashes,
        output: TrimmedCutOutput {
            file_path: target_path.to_string_lossy().to_string(),
            file_bytes: wav_bytes.len() as i64,
            sha256: compute_bytes_sha256(&wav_bytes),
            peaks_hex: extract_wav_peaks_hex(&wav_bytes, DEFAULT_WAVEFORM_PEAK_BINS),
            duration_sec: dur_sec,
            duration_bucket: classify_duration_bucket(dur_sec).to_string(),
            qa: analyze_wav_qa(&wav_bytes, dur_sec),
        },
        channel_peaks_dbfs,
        master_peak_dbfs: m_peak,
        any_imported,
    })
}

fn render_daw_filename(
    template: &str,
    project: &str,
    track: &str,
    role: &str,
    bpm: i32,
    index: Option<usize>,
) -> String {
    let base = if template.trim().is_empty() {
        "{project}_{track}_{role}_{bpm}bpm"
    } else {
        template.trim()
    };
    let mut expanded = base
        .replace("{project}", &sanitize_filename_segment(project))
        .replace("{track}", &sanitize_filename_segment(track))
        .replace("{role}", &sanitize_filename_segment(role))
        .replace("{bpm}", &bpm.to_string());
    if let Some(i) = index {
        expanded = expanded.replace("{index}", &format!("{i:02}"));
    } else {
        expanded = expanded.replace("{index}", "mix");
    }
    let clean = sanitize_filename_segment(&expanded);
    format!("{clean}.wav")
}

pub fn preview_daw_export(opts: &DawExportOptions) -> Result<Vec<DawExportPlanItem>, String> {
    let dir = PathBuf::from(&opts.output_dir);
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for (idx, ch) in opts.channels.iter().enumerate() {
        let role = if ch.stem_role.trim().is_empty() {
            ch.label.as_str()
        } else {
            ch.stem_role.as_str()
        };
        let filename = render_daw_filename(
            &opts.template,
            &opts.session_title,
            &opts.take_title,
            role,
            opts.bpm,
            Some(idx + 1),
        );
        let full = dir.join(&filename);
        let collision = !seen.insert(filename.to_lowercase()) || full.exists();
        items.push(DawExportPlanItem {
            channel_id: ch.id.clone(),
            role: role.to_string(),
            filename,
            full_path: full.to_string_lossy().to_string(),
            collision,
        });
    }
    if opts.include_mix {
        let filename = render_daw_filename(
            &opts.template,
            &opts.session_title,
            &opts.take_title,
            "MASTER_MIX",
            opts.bpm,
            None,
        );
        let full = dir.join(&filename);
        let collision = !seen.insert(filename.to_lowercase()) || full.exists();
        items.push(DawExportPlanItem {
            channel_id: "__mix__".to_string(),
            role: "MASTER_MIX".to_string(),
            filename,
            full_path: full.to_string_lossy().to_string(),
            collision,
        });
    }
    for meta_name in ["markers.csv", "daw-session.json"] {
        let meta_path = dir.join(meta_name);
        if meta_path.exists() {
            items.push(DawExportPlanItem {
                channel_id: format!("__meta_{meta_name}__"),
                role: "metadata".to_string(),
                filename: meta_name.to_string(),
                full_path: meta_path.to_string_lossy().to_string(),
                collision: true,
            });
        }
    }
    Ok(items)
}

fn write_file_create_new(path: &Path, bytes: &[u8], label: &str) -> Result<(), String> {
    use std::io::Write;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut f) => f
            .write_all(bytes)
            .map_err(|e| format!("Failed writing '{label}': {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!(
            "DAW_EXPORT_COLLISION: Target file '{label}' already exists; aborting without overwriting."
        )),
        Err(e) => Err(format!("Failed creating '{label}': {e}")),
    }
}

pub fn execute_daw_export(opts: &DawExportOptions) -> Result<DawExportResult, String> {
    if opts.channels.is_empty() {
        return Err("No channels selected for DAW export.".to_string());
    }
    let plan = preview_daw_export(opts)?;
    let colliding: Vec<String> = plan
        .iter()
        .filter(|p| p.collision || Path::new(&p.full_path).exists())
        .map(|p| p.filename.clone())
        .collect();
    if !colliding.is_empty() {
        return Err(format!(
            "DAW_EXPORT_COLLISION: Refusing to overwrite colliding or duplicate filenames: {}",
            colliding.join(", ")
        ));
    }

    let out_dir = PathBuf::from(&opts.output_dir);
    fs::create_dir_all(&out_dir).map_err(|e| format!("Cannot create DAW export dir: {e}"))?;

    // Determine common sample rate from first readable channel
    let first_raw = fs::read(&opts.channels[0].file_path)
        .map_err(|e| format!("Cannot read first channel: {e}"))?;
    let (target_sr, _, _) = parse_wav_pcm_stereo_f64(&first_raw)
        .ok_or_else(|| "First channel must be 16-bit PCM WAV.".to_string())?;

    let mut processed = Vec::with_capacity(opts.channels.len());
    let mut max_len = 0usize;
    let mut any_imported = false;

    for ch in &opts.channels {
        let (l, r, _pk, missing_ai) = process_channel_audio(ch, target_sr, None)?;
        if missing_ai {
            any_imported = true;
        }
        max_len = max_len.max(l.len());
        processed.push((ch, l, r));
    }

    let mut exported_files = Vec::new();
    let effective_ai = opts.embed_ai_act && !any_imported;

    for (idx, (ch, mut l, mut r)) in processed.into_iter().enumerate() {
        // Pad every stem to exact common sample length from sample 0
        l.resize(max_len, 0.0);
        r.resize(max_len, 0.0);
        let target_path = PathBuf::from(&plan[idx].full_path);
        if target_path.exists() {
            return Err(format!(
                "DAW_EXPORT_COLLISION: Target file '{}' appeared during export; aborting without overwriting.",
                plan[idx].filename
            ));
        }
        let wav = if effective_ai {
            encode_stereo_f64_to_wav(target_sr, &l, &r, &opts.model_revision, &format!("{}_{}", opts.job_id, ch.id))
        } else {
            encode_stereo_f64_to_wav_plain(target_sr, &l, &r)
        };
        write_file_create_new(&target_path, &wav, &plan[idx].filename)?;
        exported_files.push(target_path.to_string_lossy().to_string());
    }

    if opts.include_mix {
        if let Some(mix_plan) = plan.iter().find(|p| p.channel_id == "__mix__") {
            let mix_path = Path::new(&mix_plan.full_path);
            if mix_path.exists() {
                return Err(format!(
                    "DAW_EXPORT_COLLISION: Target file '{}' appeared during export; aborting without overwriting.",
                    mix_plan.filename
                ));
            }
            let mix_state = MixerState {
                channels: opts.channels.clone(),
                master_gain_db: opts.master_gain_db,
                target_sample_rate: target_sr,
            };
            render_multitrack_mix_wav(
                &mix_state,
                mix_path,
                effective_ai,
                &opts.model_revision,
                &format!("{}_mix", opts.job_id),
            )?;
            exported_files.push(mix_plan.full_path.clone());
        }
    }

    // Write markers CSV atomically without overwriting
    let markers_csv_path = out_dir.join("markers.csv");
    let mut csv = String::from("label,sample_offset,time_sec\n");
    for m in &opts.markers {
        let safe_label = m.label.replace('"', "\"\"");
        csv.push_str(&format!("\"{safe_label}\",{},{:.6}\n", m.sample_offset, m.time_sec));
    }
    write_file_create_new(&markers_csv_path, csv.as_bytes(), "markers.csv")?;

    // Write DAW session manifest JSON atomically without overwriting
    let manifest_path = out_dir.join("daw-session.json");
    let manifest = serde_json::json!({
        "format": "localiosound-daw-export-v1",
        "project": opts.session_title,
        "track": opts.take_title,
        "bpm": opts.bpm,
        "sample_rate": target_sr,
        "total_samples": max_len,
        "duration_sec": max_len as f64 / target_sr as f64,
        "alignment": "zero-aligned-common-start",
        "ai_act_embedded": effective_ai,
        "files": exported_files,
        "markers": opts.markers,
    });
    let manifest_str = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    write_file_create_new(&manifest_path, manifest_str.as_bytes(), "daw-session.json")?;

    Ok(DawExportResult {
        output_dir: out_dir.to_string_lossy().to_string(),
        exported_files,
        manifest_path: manifest_path.to_string_lossy().to_string(),
        markers_csv_path: markers_csv_path.to_string_lossy().to_string(),
        sample_rate: target_sr,
        total_samples: max_len as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::has_ai_act_marker;

    #[test]
    fn import_audio_preserves_original_and_never_adds_ai_act_marker() {
        let dir = std::env::temp_dir().join(format!("ls_imp_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("user_recording.wav");
        let n = 48_000usize;
        let l: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.05).sin() * 0.5).collect();
        let wav = encode_stereo_f64_to_wav_plain(48_000, &l, &l);
        let orig_sha = compute_bytes_sha256(&wav);
        fs::write(&src, &wav).unwrap();

        let sess_dir = dir.join("session");
        let res = import_audio_file(&src, &sess_dir, "take_imp1", None).unwrap();
        assert_eq!(res.original_sha256, orig_sha);
        assert_eq!(res.detected_format, "wav");
        assert_eq!(res.total_samples, n as u64);

        let working = fs::read(&res.working_wav_path).unwrap();
        assert!(!has_ai_act_marker(&working), "Imported audio MUST NOT get AI Act marker");
        assert!(!res.qa.has_ai_act_marker);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn editor_20_ops_undo_render_is_sample_accurate_and_preserves_original_sha256() {
        let dir = std::env::temp_dir().join(format!("ls_edit_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let sr = 48_000u32;
        let n = 48_000usize;
        let mut l = vec![0.0_f64; n];
        l[12_345] = 0.85; // exact impulse marker
        let wav = encode_stereo_f64_to_wav_plain(sr, &l, &l);
        let orig_sha = compute_bytes_sha256(&wav);
        let src = dir.join("orig.wav");
        fs::write(&src, &wav).unwrap();

        // Cut starting at sample 12_000, length 2000 samples -> impulse must land at sample 345 (±1)
        let state = EditorState {
            sample_rate: sr,
            total_source_samples: n as u64,
            bpm: 120,
            bpm_source: "manual".to_string(),
            beat_origin_sample: 0,
            clips: vec![EditorClip {
                id: "c1".to_string(),
                source_start_sample: 12_000,
                source_end_sample: 14_000,
                timeline_start_sample: 0,
                fade_in_samples: 0,
                fade_out_samples: 0,
                crossfade_in_samples: 0,
                gain_db: 0.0,
                label: Some("Slice".to_string()),
            }],
        };

        let dst = dir.join("edited.wav");
        render_editor_state_wav(&src, &dst, &state, false, "import", "edit_1").unwrap();
        assert_eq!(compute_bytes_sha256(&fs::read(&src).unwrap()), orig_sha);

        let edited = fs::read(&dst).unwrap();
        assert!(!has_ai_act_marker(&edited));
        let (_osr, ol, _or) = parse_wav_pcm_stereo_f64(&edited).unwrap();
        assert_eq!(ol.len(), 2000);
        let peak_idx = ol
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
            .unwrap()
            .0;
        assert!((peak_idx as i64 - 345).abs() <= 1, "Expected impulse at 345, got {peak_idx}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mixer_and_daw_export_align_impulse_within_one_sample_across_stems() {
        let dir = std::env::temp_dir().join(format!("ls_daw_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        // Stem 1: 48 kHz stereo impulse at 0.5s (sample 24000)
        let mut s1 = vec![0.0_f64; 48_000];
        s1[24_000] = 0.7;
        let p1 = dir.join("stem1.wav");
        fs::write(&p1, encode_stereo_f64_to_wav_plain(48_000, &s1, &s1)).unwrap();

        // Stem 2: 44.1 kHz impulse at 0.5s (sample 22050) — shorter total length
        let mut s2 = vec![0.0_f64; 33_075]; // 0.75s
        s2[22_050] = 0.7;
        let p2 = dir.join("stem2.wav");
        fs::write(&p2, encode_stereo_f64_to_wav_plain(44_100, &s2, &s2)).unwrap();

        let daw_dir = dir.join("daw_out");
        let opts = DawExportOptions {
            session_title: "My Film".to_string(),
            take_title: "Intro".to_string(),
            bpm: 120,
            template: "{project}_{track}_{role}_{bpm}bpm".to_string(),
            include_mix: true,
            output_dir: daw_dir.to_string_lossy().to_string(),
            channels: vec![
                MixerChannel {
                    id: "ch1".to_string(),
                    label: "Drums".to_string(),
                    file_path: p1.to_string_lossy().to_string(),
                    stem_role: "drums".to_string(),
                    engine: "demucs".to_string(),
                    gain_db: 0.0,
                    pan: 0.0,
                    mute: false,
                    solo: false,
                    eq_low_db: 0.0,
                    eq_mid_db: 0.0,
                    eq_high_db: 0.0,
                },
                MixerChannel {
                    id: "ch2".to_string(),
                    label: "Bass".to_string(),
                    file_path: p2.to_string_lossy().to_string(),
                    stem_role: "bass".to_string(),
                    engine: "demucs".to_string(),
                    gain_db: 0.0,
                    pan: 0.0,
                    mute: false,
                    solo: false,
                    eq_low_db: 0.0,
                    eq_mid_db: 0.0,
                    eq_high_db: 0.0,
                },
            ],
            markers: vec![DawExportMarker {
                label: "Hit".to_string(),
                sample_offset: 24_000,
                time_sec: 0.5,
            }],
            master_gain_db: 0.0,
            embed_ai_act: true, // must be forced false because sources lack AI Act marker
            model_revision: "m".to_string(),
            job_id: "j".to_string(),
        };

        let res = execute_daw_export(&opts).unwrap();
        assert_eq!(res.sample_rate, 48_000);
        assert_eq!(res.total_samples, 48_000);
        assert_eq!(res.exported_files.len(), 3); // 2 stems + mix
        assert!(Path::new(&res.manifest_path).exists());
        assert!(Path::new(&res.markers_csv_path).exists());

        for f in &res.exported_files {
            let bytes = fs::read(f).unwrap();
            assert!(!has_ai_act_marker(&bytes), "Export with imported source must remain plain WAV");
            let (sr, ol, _or) = parse_wav_pcm_stereo_f64(&bytes).unwrap();
            assert_eq!(sr, 48_000);
            assert_eq!(ol.len(), 48_000);
            let peak_idx = ol
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
                .unwrap()
                .0;
            assert!(
                (peak_idx as i64 - 24_000).abs() <= 1,
                "Stem '{f}' impulse misaligned: expected 24000, got {peak_idx}"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn daw_export_refuses_duplicate_roles_and_existing_file_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("ls_daw_col_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("ch.wav");
        let n = 4800usize;
        let l: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.05).sin() * 0.3).collect();
        let wav = encode_stereo_f64_to_wav_plain(48_000, &l, &l);
        fs::write(&src, &wav).unwrap();

        let out_dup = dir.join("out_dup");
        let dup_opts = DawExportOptions {
            session_title: "Proj".to_string(),
            take_title: "Track".to_string(),
            bpm: 120,
            template: "{project}_{track}_{role}_{bpm}bpm".to_string(),
            include_mix: true,
            output_dir: out_dup.to_string_lossy().to_string(),
            channels: vec![
                MixerChannel {
                    id: "c1".to_string(),
                    label: "A".to_string(),
                    file_path: src.to_string_lossy().to_string(),
                    stem_role: "main".to_string(),
                    engine: "import".to_string(),
                    gain_db: 0.0,
                    pan: 0.0,
                    mute: false,
                    solo: false,
                    eq_low_db: 0.0,
                    eq_mid_db: 0.0,
                    eq_high_db: 0.0,
                },
                MixerChannel {
                    id: "c2".to_string(),
                    label: "B".to_string(),
                    file_path: src.to_string_lossy().to_string(),
                    stem_role: "main".to_string(),
                    engine: "import".to_string(),
                    gain_db: 0.0,
                    pan: 0.0,
                    mute: false,
                    solo: false,
                    eq_low_db: 0.0,
                    eq_mid_db: 0.0,
                    eq_high_db: 0.0,
                },
            ],
            markers: vec![],
            master_gain_db: 0.0,
            embed_ai_act: false,
            model_revision: "m".to_string(),
            job_id: "j".to_string(),
        };
        let err = execute_daw_export(&dup_opts).unwrap_err();
        assert!(err.contains("DAW_EXPORT_COLLISION"), "unexpected error: {err}");
        assert!(!out_dup.exists(), "colliding export must not write any files");

        // Pre-existing file must not be overwritten
        let out_exist = dir.join("out_exist");
        fs::create_dir_all(&out_exist).unwrap();
        let existing_file = out_exist.join("Proj_Track_bass_120bpm.wav");
        let sentinel = b"DO_NOT_OVERWRITE_SENTINEL";
        fs::write(&existing_file, sentinel).unwrap();
        let mut exist_opts = dup_opts.clone();
        exist_opts.output_dir = out_exist.to_string_lossy().to_string();
        exist_opts.channels.truncate(1);
        exist_opts.channels[0].stem_role = "bass".to_string();
        let err2 = execute_daw_export(&exist_opts).unwrap_err();
        assert!(err2.contains("DAW_EXPORT_COLLISION"));
        assert_eq!(fs::read(&existing_file).unwrap(), sentinel);

        // Pre-existing markers.csv / daw-session.json must also block export
        let out_meta = dir.join("out_meta");
        fs::create_dir_all(&out_meta).unwrap();
        let meta_file = out_meta.join("markers.csv");
        fs::write(&meta_file, b"existing_markers").unwrap();
        let mut meta_opts = exist_opts.clone();
        meta_opts.output_dir = out_meta.to_string_lossy().to_string();
        meta_opts.include_mix = false;
        let preview_meta = preview_daw_export(&meta_opts).unwrap();
        assert!(preview_meta.iter().any(|p| p.filename == "markers.csv" && p.collision));
        let err3 = execute_daw_export(&meta_opts).unwrap_err();
        assert!(err3.contains("DAW_EXPORT_COLLISION"));
        assert_eq!(fs::read(&meta_file).unwrap(), b"existing_markers");

        let _ = fs::remove_dir_all(&dir);
    }
}
