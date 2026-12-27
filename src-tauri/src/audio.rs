use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::f64::consts::PI;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioQaReport {
    pub duration_sec: f64,
    pub duration_bucket: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub peak_dbfs: f64,
    pub estimated_lufs: f64,
    pub intro_silence_sec: f64,
    pub total_silence_ratio: f64,
    pub has_ai_act_marker: bool,
    pub clipping_detected: bool,
    pub passed: bool,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrimmedCutOutput {
    pub file_path: String,
    pub file_bytes: i64,
    pub sha256: String,
    pub peaks_hex: String,
    pub duration_sec: i32,
    pub duration_bucket: String,
    pub qa: AudioQaReport,
}

#[derive(Debug, Clone)]
struct WavPcmView<'a> {
    sample_rate: u32,
    channels: u16,
    data: &'a [u8],
}

#[derive(Debug, Clone)]
pub struct AudioProvenance<'a> {
    pub model_revision: &'a str,
    pub job_id: &'a str,
}

#[derive(Debug, Clone)]
pub struct SynthStyleParams<'a> {
    pub prompt: &'a str,
    pub bpm: i32,
    pub seed: u32,
    pub musical_key: Option<&'a str>,
    pub energy_level: i32,
    pub role_hint: Option<&'a str>,
    pub outro_resolve: bool,
}

pub fn sniff_audio_format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return Some("wav");
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"fLaC" {
        return Some("flac");
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"OggS" {
        return Some("ogg");
    }
    if (bytes.len() >= 3 && &bytes[0..3] == b"ID3")
        || (bytes.len() >= 4 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
    {
        return Some("mp3");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return Some("m4a");
    }
    None
}

pub fn is_valid_pcm_wav(bytes: &[u8]) -> bool {
    parse_wav_pcm(bytes).is_some()
}

pub fn classify_duration_bucket(duration_sec: i32) -> &'static str {
    if duration_sec <= 20 {
        "short_15"
    } else if duration_sec <= 40 {
        "short_30"
    } else if duration_sec <= 75 {
        "medium_60"
    } else {
        "full"
    }
}

pub fn compute_bytes_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Cannot open file for hashing: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Error reading file for hashing: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn build_icmt_chunk(model_revision: &str, job_id: &str) -> Vec<u8> {
    let comment = format!(
        "ai_generated_audio=true;model={model_revision};standard=eu-ai-act-art50;job={job_id}\0"
    );
    let mut comment_bytes = comment.into_bytes();
    if comment_bytes.len() % 2 == 1 {
        comment_bytes.push(0);
    }
    let payload_len = 4 + 4 + 4 + comment_bytes.len();
    let mut out = Vec::with_capacity(8 + payload_len);
    out.extend_from_slice(b"LIST");
    out.extend_from_slice(&(payload_len as u32).to_le_bytes());
    out.extend_from_slice(b"INFO");
    out.extend_from_slice(b"ICMT");
    out.extend_from_slice(&(comment_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&comment_bytes);
    out
}

pub fn has_ai_act_marker(bytes: &[u8]) -> bool {
    let lower = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    lower.contains("ai_generated_audio=true") || lower.contains("eu-ai-act-art50")
}

pub fn ensure_wav_ai_act_metadata(wav_bytes: &[u8], model_revision: &str, job_id: &str) -> Vec<u8> {
    if wav_bytes.len() < 12 || &wav_bytes[0..4] != b"RIFF" || &wav_bytes[8..12] != b"WAVE" {
        return wav_bytes.to_vec();
    }
    if has_ai_act_marker(wav_bytes) {
        return wav_bytes.to_vec();
    }
    let icmt = build_icmt_chunk(model_revision, job_id);
    if wav_bytes.len().saturating_add(icmt.len()) > (u32::MAX as usize) {
        return wav_bytes.to_vec();
    }
    let mut updated = Vec::with_capacity(wav_bytes.len() + icmt.len());
    updated.extend_from_slice(wav_bytes);
    updated.extend_from_slice(&icmt);
    let riff_size = (updated.len() - 8) as u32;
    updated[4..8].copy_from_slice(&riff_size.to_le_bytes());
    updated
}

fn parse_wav_pcm(wav_bytes: &[u8]) -> Option<WavPcmView<'_>> {
    if wav_bytes.len() < 44 || &wav_bytes[0..4] != b"RIFF" || &wav_bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12usize;
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut bits_per_sample = 0u16;
    let mut data: Option<&[u8]> = None;

    while offset + 8 <= wav_bytes.len() {
        let id = &wav_bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            wav_bytes[offset + 4],
            wav_bytes[offset + 5],
            wav_bytes[offset + 6],
            wav_bytes[offset + 7],
        ]) as usize;
        let start = offset + 8;
        let end = start.saturating_add(size).min(wav_bytes.len());
        if id == b"fmt " && end - start >= 16 {
            let audio_format = u16::from_le_bytes([wav_bytes[start], wav_bytes[start + 1]]);
            if audio_format != 1 {
                return None;
            }
            channels = u16::from_le_bytes([wav_bytes[start + 2], wav_bytes[start + 3]]);
            sample_rate = u32::from_le_bytes([
                wav_bytes[start + 4],
                wav_bytes[start + 5],
                wav_bytes[start + 6],
                wav_bytes[start + 7],
            ]);
            bits_per_sample = u16::from_le_bytes([wav_bytes[start + 14], wav_bytes[start + 15]]);
        } else if id == b"data" {
            data = Some(&wav_bytes[start..end]);
            break;
        }
        let next = start.saturating_add(size).saturating_add(size % 2);
        if next <= offset {
            break;
        }
        offset = next;
    }

    let data = data?;
    if sample_rate == 0 || channels == 0 || bits_per_sample != 16 {
        return None;
    }
    Some(WavPcmView {
        sample_rate,
        channels,
        data,
    })
}

pub const DEFAULT_WAVEFORM_PEAK_BINS: usize = 128;

pub fn extract_wav_peaks_hex(wav_bytes: &[u8], bins: usize) -> String {
    let target_bins = bins.clamp(16, 128);
    if let Some(pcm) = parse_wav_pcm(wav_bytes) {
        let frame_bytes = (pcm.channels as usize) * 2;
        let total_frames = pcm.data.len() / frame_bytes;
        if total_frames > 0 {
            let frames_per_bin = (total_frames / target_bins).max(1);
            let mut out = String::with_capacity(target_bins * 2);
            for bin in 0..target_bins {
                let start_frame = (bin * total_frames) / target_bins;
                let end_frame = (start_frame + frames_per_bin).min(total_frames);
                let mut peak = 0i32;
                let stride = ((end_frame - start_frame) / 64).max(1);
                let mut f = start_frame;
                while f < end_frame {
                    let byte_idx = f * frame_bytes;
                    if byte_idx + 2 <= pcm.data.len() {
                        let sample = i16::from_le_bytes([pcm.data[byte_idx], pcm.data[byte_idx + 1]]) as i32;
                        let abs = sample.abs();
                        if abs > peak {
                            peak = abs;
                        }
                    }
                    f += stride;
                }
                let scaled = ((peak as f64 / 32767.0) * 255.0).round().clamp(8.0, 255.0) as u8;
                out.push_str(&format!("{scaled:02x}"));
            }
            return out;
        }
    }

    // Return empty string when input is not decodable PCM WAV (no fabricated sine waveform).
    String::new()
}

pub fn analyze_wav_qa(wav_bytes: &[u8], requested_duration_sec: i32) -> AudioQaReport {
    let ai_marker = has_ai_act_marker(wav_bytes);
    let requested_bucket = classify_duration_bucket(requested_duration_sec).to_string();

    if let Some(pcm) = parse_wav_pcm(wav_bytes) {
        let frame_bytes = (pcm.channels as usize) * 2;
        let total_frames = pcm.data.len() / frame_bytes;
        let actual_dur = total_frames as f64 / pcm.sample_rate as f64;
        let bucket = classify_duration_bucket(actual_dur.round().max(1.0) as i32).to_string();
        let max_intro = match bucket.as_str() {
            "short_15" => 1.0,
            "short_30" => 1.5,
            "medium_60" => 3.0,
            _ => 6.0,
        };
        let max_silence_ratio = match bucket.as_str() {
            "short_15" | "short_30" => 0.15,
            "medium_60" => 0.12,
            _ => 0.10,
        };
        let silence_threshold = 0.008_f64;

        let mut peak_abs = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut silent_frames = 0usize;
        let mut intro_silent_frames = 0usize;
        let mut passed_intro = false;
        let mut clipped_frames = 0usize;

        let stride = (total_frames / 24_000).max(1);
        let mut sampled = 0usize;
        let mut f = 0usize;
        while f < total_frames {
            let idx = f * frame_bytes;
            let l = i16::from_le_bytes([pcm.data[idx], pcm.data[idx + 1]]) as f64 / 32768.0;
            let (abs, power) = if pcm.channels >= 2 && idx + 4 <= pcm.data.len() {
                let r = i16::from_le_bytes([pcm.data[idx + 2], pcm.data[idx + 3]]) as f64 / 32768.0;
                (l.abs().max(r.abs()), l * l + r * r)
            } else {
                (l.abs(), l * l)
            };
            if abs > peak_abs {
                peak_abs = abs;
            }
            if abs >= 0.995 {
                clipped_frames += 1;
            }
            sum_sq += power;
            if abs < silence_threshold {
                silent_frames += 1;
                if !passed_intro {
                    intro_silent_frames += 1;
                }
            } else {
                passed_intro = true;
            }
            sampled += 1;
            f += stride;
        }

        let mean_sq = if sampled > 0 { sum_sq / sampled as f64 } else { 0.0 };
        let peak_dbfs = if peak_abs > 1e-6 {
            20.0 * peak_abs.log10()
        } else {
            -96.0
        };
        // BS.1770 stereo power sum: 10*log10(mean(L^2 + R^2)) - 0.691
        let estimated_lufs = if mean_sq > 1e-12 {
            (10.0 * mean_sq.log10() - 0.691).max(-70.0)
        } else {
            -70.0
        };
        let intro_silence_sec = (intro_silent_frames * stride) as f64 / pcm.sample_rate as f64;
        let total_silence_ratio = if sampled > 0 {
            silent_frames as f64 / sampled as f64
        } else {
            1.0
        };
        let clipping_detected = clipped_frames > (sampled / 200).max(3);

        let mut issues = Vec::new();
        if !ai_marker {
            issues.push("Missing EU AI Act Art. 50 metadata chunk.".to_string());
        }
        if requested_duration_sec > 0 && (actual_dur - requested_duration_sec as f64).abs() > 1.5 {
            issues.push(format!(
                "Actual duration ({actual_dur:.1}s) differs from requested ({requested_duration_sec}s)."
            ));
        }
        if intro_silence_sec > max_intro {
            issues.push(format!("Intro silence too long ({intro_silence_sec:.1}s > {max_intro:.1}s)."));
        }
        if total_silence_ratio > max_silence_ratio {
            issues.push(format!(
                "Too much silence ({:.0}% > {:.0}%).",
                total_silence_ratio * 100.0,
                max_silence_ratio * 100.0
            ));
        }
        if clipping_detected {
            issues.push("Clipping detected.".to_string());
        }

        return AudioQaReport {
            duration_sec: (actual_dur * 10.0).round() / 10.0,
            duration_bucket: bucket,
            sample_rate_hz: pcm.sample_rate,
            channels: pcm.channels,
            peak_dbfs: (peak_dbfs * 10.0).round() / 10.0,
            estimated_lufs: (estimated_lufs * 10.0).round() / 10.0,
            intro_silence_sec: (intro_silence_sec * 100.0).round() / 100.0,
            total_silence_ratio: (total_silence_ratio * 1000.0).round() / 1000.0,
            has_ai_act_marker: ai_marker,
            clipping_detected,
            passed: issues.is_empty(),
            issues,
        };
    }

    let mut issues = vec![
        "Audio could not be decoded natively as 16-bit PCM WAV (install FFmpeg to verify metrics).".to_string(),
    ];
    if !ai_marker {
        issues.push("Missing EU AI Act Art. 50 metadata.".to_string());
    }
    AudioQaReport {
        duration_sec: 0.0,
        duration_bucket: requested_bucket,
        sample_rate_hz: 0,
        channels: 0,
        peak_dbfs: 0.0,
        estimated_lufs: 0.0,
        intro_silence_sec: 0.0,
        total_silence_ratio: 0.0,
        has_ai_act_marker: ai_marker,
        clipping_detected: false,
        passed: false,
        issues,
    }
}

fn encode_wav_pcm(sample_rate: u32, channels: u16, pcm_bytes: &[u8], model_revision: &str, job_id: &str) -> Vec<u8> {
    let icmt = build_icmt_chunk(model_revision, job_id);
    let data_len = pcm_bytes.len() as u32;
    let total_size = 44 + pcm_bytes.len() + icmt.len();
    let byte_rate = sample_rate * (channels as u32) * 2;
    let block_align = channels * 2;

    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((total_size - 8) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm_bytes);
    out.extend_from_slice(&icmt);
    out
}

fn encode_wav_pcm_plain(sample_rate: u32, channels: u16, pcm_bytes: &[u8]) -> Vec<u8> {
    let data_len = pcm_bytes.len() as u32;
    let total_size = 44 + pcm_bytes.len();
    let byte_rate = sample_rate * (channels as u32) * 2;
    let block_align = channels * 2;

    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((total_size - 8) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm_bytes);
    out
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn trim_wav_cut(
    source_path: &Path,
    target_path: &Path,
    start_sec: f64,
    duration_sec: i32,
    fade_in_sec: f64,
    fade_out_sec: f64,
    model_revision: &str,
    job_id: &str,
) -> Result<TrimmedCutOutput, String> {
    trim_wav_cut_with_provenance(
        source_path,
        target_path,
        start_sec,
        duration_sec,
        fade_in_sec,
        fade_out_sec,
        model_revision,
        job_id,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn trim_wav_cut_with_provenance(
    source_path: &Path,
    target_path: &Path,
    start_sec: f64,
    duration_sec: i32,
    fade_in_sec: f64,
    fade_out_sec: f64,
    model_revision: &str,
    job_id: &str,
    embed_ai_act: bool,
) -> Result<TrimmedCutOutput, String> {
    let raw = fs::read(source_path).map_err(|e| format!("Cannot read source audio: {e}"))?;
    let pcm = parse_wav_pcm(&raw).ok_or_else(|| "Source must be 16-bit PCM WAV for native cut.".to_string())?;
    let frame_bytes = (pcm.channels as usize) * 2;
    let total_frames = pcm.data.len() / frame_bytes;
    let start_frame = ((start_sec.max(0.0) * pcm.sample_rate as f64).round() as usize).min(total_frames);
    let desired_frames = (duration_sec.max(5) as usize) * (pcm.sample_rate as usize);
    let end_frame = (start_frame + desired_frames).min(total_frames);
    if end_frame <= start_frame {
        return Err("Selected cut range is empty.".to_string());
    }

    let cut_frames = end_frame - start_frame;
    let actual_sec = cut_frames as f64 / pcm.sample_rate as f64;
    if actual_sec < 0.25 {
        return Err("Selected cut range is empty or too short (< 0.25s).".to_string());
    }
    let fade_in_frames = (fade_in_sec.max(0.0) * pcm.sample_rate as f64).round() as usize;
    let fade_out_frames = (fade_out_sec.max(0.0) * pcm.sample_rate as f64).round() as usize;

    let mut out_pcm = Vec::with_capacity(cut_frames * frame_bytes);
    for f in 0..cut_frames {
        let mut gain = 1.0_f64;
        if fade_in_frames > 0 && f < fade_in_frames {
            gain *= f as f64 / fade_in_frames as f64;
        }
        if fade_out_frames > 0 && f + fade_out_frames > cut_frames {
            let rem = cut_frames - f;
            gain *= rem as f64 / fade_out_frames as f64;
        }
        let src_offset = (start_frame + f) * frame_bytes;
        for ch in 0..(pcm.channels as usize) {
            let s_idx = src_offset + ch * 2;
            let sample = i16::from_le_bytes([pcm.data[s_idx], pcm.data[s_idx + 1]]) as f64;
            let scaled = (sample * gain).round().clamp(-32768.0, 32767.0) as i16;
            out_pcm.extend_from_slice(&scaled.to_le_bytes());
        }
    }

    let out_wav = if embed_ai_act {
        encode_wav_pcm(pcm.sample_rate, pcm.channels, &out_pcm, model_revision, job_id)
    } else {
        encode_wav_pcm_plain(pcm.sample_rate, pcm.channels, &out_pcm)
    };
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create cut directory: {e}"))?;
    }
    fs::write(target_path, &out_wav).map_err(|e| format!("Cannot write cut file: {e}"))?;

    let sha256 = compute_bytes_sha256(&out_wav);
    let peaks_hex = extract_wav_peaks_hex(&out_wav, DEFAULT_WAVEFORM_PEAK_BINS);
    let actual_dur_sec = (cut_frames as f64 / pcm.sample_rate as f64).round().max(1.0) as i32;
    let qa = analyze_wav_qa(&out_wav, actual_dur_sec);

    Ok(TrimmedCutOutput {
        file_path: target_path.to_string_lossy().to_string(),
        file_bytes: out_wav.len() as i64,
        sha256,
        peaks_hex,
        duration_sec: actual_dur_sec,
        duration_bucket: classify_duration_bucket(actual_dur_sec).to_string(),
        qa,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StemFileOutput {
    pub stem_kind: String, // "bass" | "harmony" | "percussion" | "underscore"
    #[serde(default)]
    pub stem_role: String, // "vocals" | "drums" | "bass" | "other" (Demucs) or "band_low" | "band_mid" | "band_high" | "band_bed" (DSP)
    pub label: String,
    pub file_path: String,
    pub file_bytes: i64,
    pub duration_sec: f64,
    pub engine: String, // "demucs" | "dsp_fallback"
}

pub fn parse_wav_pcm_stereo_f64(wav_bytes: &[u8]) -> Option<(u32, Vec<f64>, Vec<f64>)> {
    let pcm = parse_wav_pcm(wav_bytes)?;
    let frame_bytes = (pcm.channels as usize) * 2;
    let total_frames = pcm.data.len() / frame_bytes;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for f in 0..total_frames {
        let base = f * frame_bytes;
        let l = i16::from_le_bytes([pcm.data[base], pcm.data[base + 1]]) as f64 / 32768.0;
        let r = if pcm.channels >= 2 {
            i16::from_le_bytes([pcm.data[base + 2], pcm.data[base + 3]]) as f64 / 32768.0
        } else {
            l
        };
        left.push(l);
        right.push(r);
    }
    Some((pcm.sample_rate, left, right))
}

pub(crate) fn encode_stereo_f64_to_wav(sample_rate: u32, left: &[f64], right: &[f64], model_revision: &str, job_id: &str) -> Vec<u8> {
    let n = left.len().min(right.len());
    let mut pcm = Vec::with_capacity(n * 4);
    for i in 0..n {
        let l = (left[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let r = (right[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        pcm.extend_from_slice(&l.to_le_bytes());
        pcm.extend_from_slice(&r.to_le_bytes());
    }
    encode_wav_pcm(sample_rate, 2, &pcm, model_revision, job_id)
}

pub fn encode_stereo_f64_to_wav_plain(sample_rate: u32, left: &[f64], right: &[f64]) -> Vec<u8> {
    let n = left.len().min(right.len());
    let mut pcm = Vec::with_capacity(n * 4);
    for i in 0..n {
        let l = (left[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let r = (right[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        pcm.extend_from_slice(&l.to_le_bytes());
        pcm.extend_from_slice(&r.to_le_bytes());
    }
    let data_len = pcm.len() as u32;
    let total_size = 44 + pcm.len();
    let channels: u16 = 2;
    let byte_rate = sample_rate * (channels as u32) * 2;
    let block_align = channels * 2;

    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((total_size - 8) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&pcm);
    out
}

#[derive(Clone, Copy)]
pub(crate) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub(crate) fn peaking(sr: f64, freq: f64, q: f64, gain_db: f64) -> Self {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let alpha = w0.sin() / (2.0 * q);
        let cos_w0 = w0.cos();
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }

    pub(crate) fn low_shelf(sr: f64, freq: f64, gain_db: f64) -> Self {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * 2.0_f64.sqrt();
        let sq = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + sq);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - sq);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + sq;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - sq;
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }

    pub(crate) fn high_shelf(sr: f64, freq: f64, gain_db: f64) -> Self {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * 2.0_f64.sqrt();
        let sq = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + sq);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - sq);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + sq;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - sq;
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

fn synth_stereo_pcm(
    params: &SynthStyleParams<'_>,
    total_frames: usize,
    sample_rate: u32,
) -> (Vec<f64>, Vec<f64>) {
    let prompt = params.prompt;
    let bpm = params.bpm;
    let seed = params.seed;
    let musical_key = params.musical_key;
    let energy_level = params.energy_level;
    let role_hint = params.role_hint;
    let outro_resolve = params.outro_resolve;
    let safe_bpm = bpm.clamp(50, 200) as f64;
    let energy = energy_level.clamp(1, 5) as f64;
    let role = role_hint.unwrap_or("main");
    let digest = Sha256::digest(format!("{seed}:{prompt}").as_bytes());

    let (root, is_minor) = if let Some(k) = musical_key.filter(|s| !s.trim().is_empty()) {
        crate::style::key_root_freq_hz(k)
    } else {
        let roots = [196.0_f64, 220.0, 246.94, 261.63, 293.66, 329.63];
        (roots[(digest[0] as usize) % roots.len()], (digest[1] % 2) == 0)
    };

    let chords: [[f64; 3]; 4] = if is_minor {
        [
            [1.0, 1.1892, 1.4983],     // i
            [0.7937, 1.0, 1.1892],     // VI
            [0.8909, 1.0595, 1.3348],  // VII
            [0.6674, 0.8909, 1.0],     // iv
        ]
    } else {
        [
            [1.0, 1.2599, 1.4983],     // I
            [0.7492, 1.0, 1.2599],     // IV
            [0.8909, 1.1225, 1.3348],  // ii
            [0.7492, 0.9439, 1.1225],  // V
        ]
    };

    let bps = safe_bpm / 60.0;
    let bar_frames = ((sample_rate as f64 / bps) * 4.0).round().max(1.0) as usize;
    let fade_in = (sample_rate as f64 * if role == "sting" { 0.02 } else { 0.14 }).max(1.0);
    let fade_out = (sample_rate as f64 * if outro_resolve { 1.4 } else { 0.65 }).max(1.0);

    let pad_gain = match role {
        "underscore" => 0.16,
        "sting" | "bumper" => 0.24,
        _ => 0.19,
    };
    let pulse_gain = match role {
        "underscore" => 0.06,
        "tension" => 0.30,
        _ => 0.10 + energy * 0.04,
    };
    let arp_gain = match role {
        "underscore" => 0.02,
        "tension" => 0.12,
        _ => 0.02 + energy * 0.02,
    };

    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);

    for i in 0..total_frames {
        let t = i as f64 / sample_rate as f64;
        let prog = i as f64 / total_frames.max(1) as f64;
        let chord = if outro_resolve && prog > 0.6 {
            chords[0]
        } else {
            chords[(i / bar_frames) % 4]
        };
        let beat = (t * bps) % 1.0;
        let env_in = (i as f64 / fade_in).min(1.0);
        let env_out = ((total_frames - i) as f64 / fade_out).min(1.0);
        let env = env_in.min(env_out);

        let arc = if role == "tension" {
            0.55 + 0.45 * prog
        } else if outro_resolve {
            1.0 - 0.35 * prog
        } else {
            1.0
        };

        let pad_l = pad_gain * (2.0 * PI * root * chord[0] * t).sin()
            + (pad_gain * 0.72) * (2.0 * PI * root * chord[1] * t).sin()
            + (pad_gain * 0.56) * (2.0 * PI * root * chord[2] * t).sin();
        let pad_r = pad_gain * (2.0 * PI * root * chord[0] * t + 0.15).sin()
            + (pad_gain * 0.72) * (2.0 * PI * root * chord[1] * t + 0.22).sin()
            + (pad_gain * 0.56) * (2.0 * PI * root * chord[2] * t + 0.30).sin();

        let pulse = pulse_gain * (-beat * 6.5).exp() * (2.0 * PI * (root * 0.5) * t).sin();
        let arp_div = if energy >= 4.0 || role == "tension" { 4.0 } else { 2.0 };
        let arp_step = ((t * bps * arp_div) as usize) % 3;
        let arp_env = (-((t * bps * arp_div) % 1.0) * 5.2).exp();
        let arp = arp_gain * arp_env * (2.0 * PI * root * 2.0 * chord[arp_step] * t).sin();

        let l = ((pad_l + pulse + arp) * env * arc).tanh() * 0.68;
        let r = ((pad_r + pulse + arp * 0.92) * env * arc).tanh() * 0.68;
        left.push(l);
        right.push(r);
    }
    (left, right)
}

pub fn synthesize_demo_wav_styled(
    params: &SynthStyleParams<'_>,
    duration_sec: i32,
    prov: &AudioProvenance<'_>,
) -> Vec<u8> {
    let sample_rate = 48_000u32;
    let dur = duration_sec.clamp(3, 300) as usize;
    let (l, r) = synth_stereo_pcm(params, sample_rate as usize * dur, sample_rate);
    encode_stereo_f64_to_wav(sample_rate, &l, &r, prov.model_revision, prov.job_id)
}

#[cfg(test)]
pub fn synthesize_demo_wav(
    prompt: &str,
    bpm: i32,
    duration_sec: i32,
    seed: u32,
    model_revision: &str,
    job_id: &str,
) -> Vec<u8> {
    let params = SynthStyleParams {
        prompt,
        bpm,
        seed,
        musical_key: None,
        energy_level: 3,
        role_hint: Some("main"),
        outro_resolve: false,
    };
    let prov = AudioProvenance { model_revision, job_id };
    synthesize_demo_wav_styled(&params, duration_sec, &prov)
}

pub fn make_seamless_loop_wav(
    source_path: &Path,
    target_path: &Path,
    crossfade_sec: f64,
    model_revision: &str,
    job_id: &str,
) -> Result<TrimmedCutOutput, String> {
    make_seamless_loop_wav_with_provenance(source_path, target_path, crossfade_sec, model_revision, job_id, true)
}

pub fn make_seamless_loop_wav_with_provenance(
    source_path: &Path,
    target_path: &Path,
    crossfade_sec: f64,
    model_revision: &str,
    job_id: &str,
    embed_ai_act: bool,
) -> Result<TrimmedCutOutput, String> {
    let raw = fs::read(source_path).map_err(|e| format!("Cannot read source audio: {e}"))?;
    let (sr, left, right) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| "Source must be 16-bit PCM WAV for seamless loop.".to_string())?;
    let total = left.len();
    let xfade = ((crossfade_sec.clamp(0.25, 6.0) * sr as f64).round() as usize).min(total / 3);
    if total <= xfade * 2 || xfade < 16 {
        return Err("Audio is too short for seamless loop crossfade.".to_string());
    }

    let out_len = total - xfade;
    let mut out_l = left[..out_len].to_vec();
    let mut out_r = right[..out_len].to_vec();
    for i in 0..xfade {
        let p = i as f64 / xfade as f64;
        // Equal-power crossfade tail into head
        let g_head = (p * PI * 0.5).sin();
        let g_tail = (p * PI * 0.5).cos();
        out_l[i] = out_l[i] * g_head + left[out_len + i] * g_tail;
        out_r[i] = out_r[i] * g_head + right[out_len + i] * g_tail;
    }

    let out_wav = if embed_ai_act {
        encode_stereo_f64_to_wav(sr, &out_l, &out_r, model_revision, job_id)
    } else {
        encode_stereo_f64_to_wav_plain(sr, &out_l, &out_r)
    };
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(target_path, &out_wav).map_err(|e| e.to_string())?;
    let dur_sec = (out_len as f64 / sr as f64).round().max(1.0) as i32;
    Ok(TrimmedCutOutput {
        file_path: target_path.to_string_lossy().to_string(),
        file_bytes: out_wav.len() as i64,
        sha256: compute_bytes_sha256(&out_wav),
        peaks_hex: extract_wav_peaks_hex(&out_wav, DEFAULT_WAVEFORM_PEAK_BINS),
        duration_sec: dur_sec,
        duration_bucket: classify_duration_bucket(dur_sec).to_string(),
        qa: analyze_wav_qa(&out_wav, dur_sec),
    })
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn apply_mastering_chain_wav(
    source_path: &Path,
    target_path: &Path,
    target_lufs: f64,
    voiceover_pocket: bool,
    warmth_eq: bool,
    fade_in_sec: f64,
    fade_out_sec: f64,
    model_revision: &str,
    job_id: &str,
) -> Result<TrimmedCutOutput, String> {
    apply_mastering_chain_wav_with_provenance(
        source_path,
        target_path,
        target_lufs,
        voiceover_pocket,
        warmth_eq,
        fade_in_sec,
        fade_out_sec,
        model_revision,
        job_id,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_mastering_chain_wav_with_provenance(
    source_path: &Path,
    target_path: &Path,
    target_lufs: f64,
    voiceover_pocket: bool,
    warmth_eq: bool,
    fade_in_sec: f64,
    fade_out_sec: f64,
    model_revision: &str,
    job_id: &str,
    embed_ai_act: bool,
) -> Result<TrimmedCutOutput, String> {
    let raw = fs::read(source_path).map_err(|e| format!("Cannot read source audio: {e}"))?;
    let (sr, mut left, mut right) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| "Source must be 16-bit PCM WAV for mastering chain.".to_string())?;
    let srf = sr as f64;

    if voiceover_pocket {
        let mut eq_l = Biquad::peaking(srf, 2200.0, 1.1, -3.5);
        let mut eq_r = Biquad::peaking(srf, 2200.0, 1.1, -3.5);
        for i in 0..left.len() {
            left[i] = eq_l.process(left[i]);
            right[i] = eq_r.process(right[i]);
        }
    }
    if warmth_eq {
        let mut sh_l = Biquad::low_shelf(srf, 180.0, 2.2);
        let mut sh_r = Biquad::low_shelf(srf, 180.0, 2.2);
        for i in 0..left.len() {
            left[i] = sh_l.process(left[i]);
            right[i] = sh_r.process(right[i]);
        }
    }

    // Loudness normalization gain (BS.1770 stereo power sum)
    let n = left.len().max(1);
    let mut sum_sq = 0.0;
    for i in 0..left.len() {
        sum_sq += left[i] * left[i] + right[i] * right[i];
    }
    let mean_sq = sum_sq / n as f64;
    let cur_lufs = if mean_sq > 1e-12 { 10.0 * mean_sq.log10() - 0.691 } else { -70.0 };
    let gain_db = (target_lufs.clamp(-24.0, -9.0) - cur_lufs).clamp(-12.0, 12.0);
    let gain = 10.0_f64.powf(gain_db / 20.0);

    let fade_in_f = (fade_in_sec.max(0.0) * srf).round() as usize;
    let fade_out_f = (fade_out_sec.max(0.0) * srf).round() as usize;
    let ceil = 0.891_f64; // -1.0 dBFS true peak target

    for i in 0..left.len() {
        let mut env = 1.0;
        if fade_in_f > 0 && i < fade_in_f {
            env *= i as f64 / fade_in_f as f64;
        }
        if fade_out_f > 0 && i + fade_out_f > left.len() {
            env *= (left.len() - i) as f64 / fade_out_f as f64;
        }
        // Soft-knee limiter near ceiling
        left[i] = ((left[i] * gain * env) / ceil).tanh() * ceil;
        right[i] = ((right[i] * gain * env) / ceil).tanh() * ceil;
    }

    let out_wav = if embed_ai_act {
        encode_stereo_f64_to_wav(sr, &left, &right, model_revision, job_id)
    } else {
        encode_stereo_f64_to_wav_plain(sr, &left, &right)
    };
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(target_path, &out_wav).map_err(|e| e.to_string())?;
    let dur_sec = (left.len() as f64 / srf).round().max(1.0) as i32;
    Ok(TrimmedCutOutput {
        file_path: target_path.to_string_lossy().to_string(),
        file_bytes: out_wav.len() as i64,
        sha256: compute_bytes_sha256(&out_wav),
        peaks_hex: extract_wav_peaks_hex(&out_wav, DEFAULT_WAVEFORM_PEAK_BINS),
        duration_sec: dur_sec,
        duration_bucket: classify_duration_bucket(dur_sec).to_string(),
        qa: analyze_wav_qa(&out_wav, dur_sec),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn extend_wav_native(
    source_path: &Path,
    target_path: &Path,
    add_sec: i32,
    outro_mode: bool,
    prompt: &str,
    musical_key: Option<&str>,
    bpm: i32,
    seed: u32,
    model_revision: &str,
    job_id: &str,
) -> Result<TrimmedCutOutput, String> {
    extend_wav_native_with_provenance(
        source_path,
        target_path,
        add_sec,
        outro_mode,
        prompt,
        musical_key,
        bpm,
        seed,
        model_revision,
        job_id,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn extend_wav_native_with_provenance(
    source_path: &Path,
    target_path: &Path,
    add_sec: i32,
    outro_mode: bool,
    prompt: &str,
    musical_key: Option<&str>,
    bpm: i32,
    seed: u32,
    model_revision: &str,
    job_id: &str,
    embed_ai_act: bool,
) -> Result<TrimmedCutOutput, String> {
    let raw = fs::read(source_path).map_err(|e| format!("Cannot read source audio: {e}"))?;
    let (sr, src_l, src_r) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| "Source must be 16-bit PCM WAV for native extend.".to_string())?;
    let extra_frames = (add_sec.clamp(5, 180) as usize) * (sr as usize);
    let xfade = ((sr as usize) * 3 / 2).min(src_l.len() / 4).min(extra_frames / 3);
    let synth_params = SynthStyleParams {
        prompt,
        bpm,
        seed,
        musical_key,
        energy_level: if outro_mode { 2 } else { 3 },
        role_hint: Some(if outro_mode { "outro" } else { "main" }),
        outro_resolve: outro_mode,
    };
    let (ext_l, ext_r) = synth_stereo_pcm(&synth_params, extra_frames + xfade, sr);

    let keep = src_l.len().saturating_sub(xfade);
    let mut out_l = Vec::with_capacity(keep + ext_l.len());
    let mut out_r = Vec::with_capacity(keep + ext_r.len());
    out_l.extend_from_slice(&src_l[..keep]);
    out_r.extend_from_slice(&src_r[..keep]);
    for i in 0..xfade {
        let p = i as f64 / xfade.max(1) as f64;
        let g1 = (p * PI * 0.5).cos();
        let g2 = (p * PI * 0.5).sin();
        out_l.push(src_l[keep + i] * g1 + ext_l[i] * g2);
        out_r.push(src_r[keep + i] * g1 + ext_r[i] * g2);
    }
    out_l.extend_from_slice(&ext_l[xfade..]);
    out_r.extend_from_slice(&ext_r[xfade..]);

    let out_wav = if embed_ai_act {
        encode_stereo_f64_to_wav(sr, &out_l, &out_r, model_revision, job_id)
    } else {
        encode_stereo_f64_to_wav_plain(sr, &out_l, &out_r)
    };
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(target_path, &out_wav).map_err(|e| e.to_string())?;
    let dur_sec = (out_l.len() as f64 / sr as f64).round().max(1.0) as i32;
    Ok(TrimmedCutOutput {
        file_path: target_path.to_string_lossy().to_string(),
        file_bytes: out_wav.len() as i64,
        sha256: compute_bytes_sha256(&out_wav),
        peaks_hex: extract_wav_peaks_hex(&out_wav, DEFAULT_WAVEFORM_PEAK_BINS),
        duration_sec: dur_sec,
        duration_bucket: classify_duration_bucket(dur_sec).to_string(),
        qa: analyze_wav_qa(&out_wav, dur_sec),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn inpaint_wav_native(
    source_path: &Path,
    target_path: &Path,
    start_sec: f64,
    end_sec: f64,
    prompt: &str,
    musical_key: Option<&str>,
    bpm: i32,
    seed: u32,
    model_revision: &str,
    job_id: &str,
) -> Result<TrimmedCutOutput, String> {
    inpaint_wav_native_with_provenance(
        source_path,
        target_path,
        start_sec,
        end_sec,
        prompt,
        musical_key,
        bpm,
        seed,
        model_revision,
        job_id,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn inpaint_wav_native_with_provenance(
    source_path: &Path,
    target_path: &Path,
    start_sec: f64,
    end_sec: f64,
    prompt: &str,
    musical_key: Option<&str>,
    bpm: i32,
    seed: u32,
    model_revision: &str,
    job_id: &str,
    embed_ai_act: bool,
) -> Result<TrimmedCutOutput, String> {
    let raw = fs::read(source_path).map_err(|e| format!("Cannot read source audio: {e}"))?;
    let (sr, mut out_l, mut out_r) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| "Source must be 16-bit PCM WAV for native inpainting.".to_string())?;
    let total = out_l.len();
    let s_idx = ((start_sec.max(0.0) * sr as f64).round() as usize).min(total.saturating_sub(1));
    let e_idx = ((end_sec.max(start_sec + 1.0) * sr as f64).round() as usize).min(total);
    let span = e_idx.saturating_sub(s_idx);
    if span < (sr as usize / 2) {
        return Err("Inpaint region must be at least 0.5 seconds long.".to_string());
    }

    let synth_params = SynthStyleParams {
        prompt,
        bpm,
        seed,
        musical_key,
        energy_level: 4,
        role_hint: Some("tension"),
        outro_resolve: false,
    };
    let (rep_l, rep_r) = synth_stereo_pcm(&synth_params, span, sr);
    let xfade = ((sr as f64 * 0.35).round() as usize).min(span / 4).max(16);
    for i in 0..span {
        let mut mix = 1.0_f64;
        if i < xfade {
            mix = i as f64 / xfade as f64;
        } else if i + xfade > span {
            mix = (span - i) as f64 / xfade as f64;
        }
        out_l[s_idx + i] = out_l[s_idx + i] * (1.0 - mix) + rep_l[i] * mix;
        out_r[s_idx + i] = out_r[s_idx + i] * (1.0 - mix) + rep_r[i] * mix;
    }

    let out_wav = if embed_ai_act {
        encode_stereo_f64_to_wav(sr, &out_l, &out_r, model_revision, job_id)
    } else {
        encode_stereo_f64_to_wav_plain(sr, &out_l, &out_r)
    };
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(target_path, &out_wav).map_err(|e| e.to_string())?;
    let dur_sec = (total as f64 / sr as f64).round().max(1.0) as i32;
    Ok(TrimmedCutOutput {
        file_path: target_path.to_string_lossy().to_string(),
        file_bytes: out_wav.len() as i64,
        sha256: compute_bytes_sha256(&out_wav),
        peaks_hex: extract_wav_peaks_hex(&out_wav, DEFAULT_WAVEFORM_PEAK_BINS),
        duration_sec: dur_sec,
        duration_bucket: classify_duration_bucket(dur_sec).to_string(),
        qa: analyze_wav_qa(&out_wav, dur_sec),
    })
}

#[cfg(test)]
pub fn separate_stems_wav(
    source_path: &Path,
    out_dir: &Path,
    model_revision: &str,
    job_id: &str,
) -> Result<Vec<StemFileOutput>, String> {
    separate_stems_wav_with_provenance(source_path, out_dir, model_revision, job_id, true)
}

pub fn separate_stems_wav_with_provenance(
    source_path: &Path,
    out_dir: &Path,
    model_revision: &str,
    job_id: &str,
    embed_ai_act: bool,
) -> Result<Vec<StemFileOutput>, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("Cannot create stems dir: {e}"))?;
    let raw = fs::read(source_path).map_err(|e| format!("Cannot read source audio: {e}"))?;
    let (sr, left, right) = parse_wav_pcm_stereo_f64(&raw)
        .ok_or_else(|| "Source must be 16-bit PCM WAV for stem separation.".to_string())?;
    let srf = sr as f64;
    let dur_sec = ((left.len() as f64 / srf) * 10.0).round() / 10.0;

    // Try local Demucs CLI if installed on PATH for neural 4-stem separation
    if Command::new("demucs").arg("--help").output().map(|o| o.status.success()).unwrap_or(false) {
        let status = Command::new("demucs")
            .args(["-o", &out_dir.to_string_lossy(), "-n", "htdemucs", &source_path.to_string_lossy()])
            .status();
        if status.map(|s| s.success()).unwrap_or(false) {
            let stem_root = source_path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let candidate_dir = out_dir.join("htdemucs").join(&stem_root);
            let mapping = [
                ("bass", "bass", "Bass (Demucs)", "bass.wav"),
                ("harmony", "other", "Other / Harmony (Demucs)", "other.wav"),
                ("percussion", "drums", "Drums (Demucs)", "drums.wav"),
                ("underscore", "vocals", "Vocals (Demucs)", "vocals.wav"),
            ];
            let mut demucs_out = Vec::new();
            for (kind, role, label, fname) in mapping {
                let p = candidate_dir.join(fname);
                if let Ok(meta) = fs::metadata(&p) {
                    demucs_out.push(StemFileOutput {
                        stem_kind: kind.to_string(),
                        stem_role: role.to_string(),
                        label: label.to_string(),
                        file_path: p.to_string_lossy().to_string(),
                        file_bytes: meta.len() as i64,
                        duration_sec: dur_sec,
                        engine: "demucs".to_string(),
                    });
                }
            }
            if !demucs_out.is_empty() {
                return Ok(demucs_out);
            }
        }
    }

    // Pure-Rust multi-band + Mid/Side separation (works offline without Python/Demucs).
    let a_low = (-2.0 * PI * 210.0 / srf).exp();
    let a_high = (-2.0 * PI * 2600.0 / srf).exp();
    let n = left.len();

    let mut bass_l = Vec::with_capacity(n);
    let mut bass_r = Vec::with_capacity(n);
    let mut harm_l = Vec::with_capacity(n);
    let mut harm_r = Vec::with_capacity(n);
    let mut perc_l = Vec::with_capacity(n);
    let mut perc_r = Vec::with_capacity(n);
    let mut bed_l = Vec::with_capacity(n);
    let mut bed_r = Vec::with_capacity(n);

    let mut lp_l = 0.0;
    let mut lp_r = 0.0;
    let mut hp_prev_l = 0.0;
    let mut hp_prev_r = 0.0;
    let mut env_fast = 0.0;
    let mut env_slow = 0.0;

    let mut pocket_l = Biquad::peaking(srf, 2200.0, 1.0, -4.5);
    let mut pocket_r = Biquad::peaking(srf, 2200.0, 1.0, -4.5);

    for i in 0..n {
        let l = left[i];
        let r = right[i];
        lp_l = a_low * lp_l + (1.0 - a_low) * l;
        lp_r = a_low * lp_r + (1.0 - a_low) * r;

        let bl = lp_l;
        let br = lp_r;
        let mid = 0.5 * ((l - bl) + (r - br));
        let side = 0.5 * ((l - bl) - (r - br));

        // High-frequency transient detector for percussion/texture
        hp_prev_l = a_high * hp_prev_l + (1.0 - a_high) * l;
        hp_prev_r = a_high * hp_prev_r + (1.0 - a_high) * r;
        let trans_l = l - hp_prev_l;
        let trans_r = r - hp_prev_r;
        let inst_e = 0.5 * (trans_l.abs() + trans_r.abs());
        env_fast = 0.85 * env_fast + 0.15 * inst_e;
        env_slow = 0.996 * env_slow + 0.004 * inst_e;
        let transient_mask = if env_fast > env_slow * 1.45 { 1.0 } else { 0.25 };

        bass_l.push(bl);
        bass_r.push(br);
        harm_l.push((mid * 0.72 + side * 1.15).clamp(-1.0, 1.0));
        harm_r.push((mid * 0.72 - side * 1.15).clamp(-1.0, 1.0));
        perc_l.push((trans_l * transient_mask * 1.35).clamp(-1.0, 1.0));
        perc_r.push((trans_r * transient_mask * 1.35).clamp(-1.0, 1.0));
        bed_l.push((pocket_l.process(bl * 0.7 + mid * 0.55 + side * 0.85)).clamp(-1.0, 1.0));
        bed_r.push((pocket_r.process(br * 0.7 + mid * 0.55 - side * 0.85)).clamp(-1.0, 1.0));
    }

    let specs = [
        ("bass", "band_low", "Low Band (DSP)", &bass_l, &bass_r),
        ("harmony", "band_mid", "Mid / Side Band (DSP)", &harm_l, &harm_r),
        ("percussion", "band_high", "High Transients (DSP)", &perc_l, &perc_r),
        ("underscore", "band_bed", "Voice-over Pocket Bed (DSP)", &bed_l, &bed_r),
    ];

    let mut out = Vec::with_capacity(4);
    for (kind, role, label, sl, sr_vec) in specs {
        let wav = if embed_ai_act {
            encode_stereo_f64_to_wav(sr, sl, sr_vec, model_revision, &format!("{job_id}_{kind}"))
        } else {
            encode_stereo_f64_to_wav_plain(sr, sl, sr_vec)
        };
        let p = out_dir.join(format!("{kind}.wav"));
        fs::write(&p, &wav).map_err(|e| e.to_string())?;
        out.push(StemFileOutput {
            stem_kind: kind.to_string(),
            stem_role: role.to_string(),
            label: label.to_string(),
            file_path: p.to_string_lossy().to_string(),
            file_bytes: wav.len() as i64,
            duration_sec: dur_sec,
            engine: "dsp_fallback".to_string(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synth_ai_act_qa_peaks_and_cut_roundtrip() {
        let wav = synthesize_demo_wav("silent film piano", 120, 10, 42, "ace-step-1.5-xl-turbo", "job_test");
        assert!(has_ai_act_marker(&wav));

        let qa = analyze_wav_qa(&wav, 10);
        assert_eq!(qa.duration_bucket, "short_15");
        assert_eq!(qa.sample_rate_hz, 48000);
        assert_eq!(qa.channels, 2);
        assert!(qa.has_ai_act_marker);
        assert!(qa.passed, "QA issues: {:?}", qa.issues);

        let peaks = extract_wav_peaks_hex(&wav, 64);
        assert_eq!(peaks.len(), 128);
        let peaks_hi = extract_wav_peaks_hex(&wav, DEFAULT_WAVEFORM_PEAK_BINS);
        assert_eq!(peaks_hi.len(), 256);

        let dir = std::env::temp_dir().join(format!("ls_cut_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("master.wav");
        let dst = dir.join("cut.wav");
        fs::write(&src, &wav).unwrap();

        let cut = trim_wav_cut(&src, &dst, 2.0, 5, 0.2, 0.8, "ace-step-1.5-xl-turbo", "job_cut").unwrap();
        assert_eq!(cut.duration_sec, 5);
        assert_eq!(cut.duration_bucket, "short_15");
        assert_eq!(cut.sha256.len(), 64);
        assert_eq!(cut.sha256, compute_file_sha256(&dst).unwrap());
        assert!(cut.qa.has_ai_act_marker);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn appends_ai_act_chunk_when_missing() {
        let raw = encode_wav_pcm(48000, 1, &[0u8; 9600], "test-model", "job_x");
        // Strip the trailing LIST chunk by cutting back to header + data
        let stripped = raw[..44 + 9600].to_vec();
        assert!(!has_ai_act_marker(&stripped));
        let fixed = ensure_wav_ai_act_metadata(&stripped, "ace-step", "job_fix");
        assert!(has_ai_act_marker(&fixed));
        let riff_size = u32::from_le_bytes([fixed[4], fixed[5], fixed[6], fixed[7]]) as usize;
        assert_eq!(riff_size + 8, fixed.len());
    }

    #[test]
    fn mastering_and_loop_without_ai_act_preserve_plain_provenance() {
        let dir = std::env::temp_dir().join(format!("ls_plain_prov_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let n = 48_000usize * 2;
        let l: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.05).sin() * 0.3).collect();
        let plain = encode_stereo_f64_to_wav_plain(48_000, &l, &l);
        let src = dir.join("imp.wav");
        fs::write(&src, &plain).unwrap();

        let mst = dir.join("mst.wav");
        let mst_out = apply_mastering_chain_wav_with_provenance(
            &src, &mst, -16.0, false, false, 0.1, 0.2, "import-wav", "j1", false,
        )
        .unwrap();
        assert!(!has_ai_act_marker(&fs::read(&mst).unwrap()));
        assert!(!mst_out.qa.has_ai_act_marker);

        let lp = dir.join("lp.wav");
        let lp_out = make_seamless_loop_wav_with_provenance(&src, &lp, 0.3, "import-wav", "j2", false).unwrap();
        assert!(!has_ai_act_marker(&fs::read(&lp).unwrap()));
        assert!(!lp_out.qa.has_ai_act_marker);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsp_loop_master_extend_inpaint_and_stems_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ls_dsp_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let wav = synthesize_demo_wav_styled(
            &SynthStyleParams {
                prompt: "noir cello",
                bpm: 100,
                seed: 55,
                musical_key: Some("A minor"),
                energy_level: 3,
                role_hint: Some("main"),
                outro_resolve: false,
            },
            8,
            &AudioProvenance { model_revision: "ace-step", job_id: "job_src" },
        );
        let src = dir.join("src.wav");
        fs::write(&src, &wav).unwrap();

        let loop_out = make_seamless_loop_wav(&src, &dir.join("loop.wav"), 1.0, "ace-step", "job_loop").unwrap();
        assert_eq!(loop_out.duration_sec, 7);
        assert!(loop_out.qa.has_ai_act_marker);

        let master_out = apply_mastering_chain_wav(&src, &dir.join("master.wav"), -14.0, true, true, 0.1, 0.5, "ace-step", "job_m").unwrap();
        assert!(master_out.qa.has_ai_act_marker);
        assert!(master_out.qa.peak_dbfs <= -0.5);

        let ext_out = extend_wav_native(&src, &dir.join("ext.wav"), 6, true, "resolve", Some("A minor"), 100, 77, "ace-step", "job_ext").unwrap();
        assert_eq!(ext_out.duration_sec, 14);
        assert!(ext_out.qa.has_ai_act_marker);

        let inp_out = inpaint_wav_native(&src, &dir.join("inp.wav"), 2.0, 4.5, "violin lift", Some("A minor"), 100, 88, "ace-step", "job_inp").unwrap();
        assert_eq!(inp_out.duration_sec, 8);
        assert!(inp_out.qa.has_ai_act_marker);

        let stems = separate_stems_wav(&src, &dir.join("stems"), "ace-step", "job_stems").unwrap();
        assert_eq!(stems.len(), 4);
        for st in stems {
            assert!(Path::new(&st.file_path).exists());
            assert!(st.file_bytes > 44);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_wav_pcm_handles_malformed_huge_chunk_size_without_panic() {
        let mut bad = vec![0u8; 64];
        bad[0..4].copy_from_slice(b"RIFF");
        bad[8..12].copy_from_slice(b"WAVE");
        bad[12..16].copy_from_slice(b"JUNK");
        bad[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse_wav_pcm(&bad).is_none());
    }

    #[test]
    fn sniffs_formats_rejects_html_fixes_edge_cut_and_stereo_lufs() {
        assert_eq!(sniff_audio_format(b"<html>bad</html>"), None);
        assert_eq!(sniff_audio_format(b"fLaC\x00\x00\x00\""), Some("flac"));
        assert_eq!(sniff_audio_format(b"ID3\x04\x00"), Some("mp3"));
        assert_eq!(sniff_audio_format(b"OggS\x00\x02"), Some("ogg"));

        // Non-PCM input returns empty peaks and passed=false QA
        assert!(extract_wav_peaks_hex(b"fLaC\x00\x00\x00\"", 64).is_empty());
        let non_pcm_qa = analyze_wav_qa(b"fLaC\x00\x00\x00\"", 8);
        assert!(!non_pcm_qa.passed);
        assert_eq!(non_pcm_qa.sample_rate_hz, 0);

        // Edge cut on 8s WAV starting at 6s requesting 5s reports actual duration 2s
        let wav = synthesize_demo_wav("edge cut", 120, 8, 7, "ace-step", "job_edge");
        let dir = std::env::temp_dir().join(format!("ls_edge_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.wav");
        let dst = dir.join("edge.wav");
        fs::write(&src, &wav).unwrap();
        let edge = trim_wav_cut(&src, &dst, 6.0, 5, 0.1, 0.1, "ace-step", "job_edge_cut").unwrap();
        assert_eq!(edge.duration_sec, 2);
        // Cut at exact end of 8s WAV must fail cleanly instead of creating an empty file
        let err_end = trim_wav_cut(&src, &dir.join("end.wav"), 8.0, 5, 0.1, 0.1, "ace-step", "job_end_cut");
        assert!(err_end.is_err());
        let _ = fs::remove_dir_all(&dir);

        // Stereo 457 Hz sine wave with amplitude 0.088 (~ -21.8 LUFS EBU R128)
        let sr = 48_000u32;
        let frames = sr as usize * 2;
        let amp = 0.088_f64;
        let mut pcm = Vec::with_capacity(frames * 4);
        for i in 0..frames {
            let s = (amp * (2.0 * PI * 457.0 * i as f64 / sr as f64).sin() * 32767.0).round() as i16;
            pcm.extend_from_slice(&s.to_le_bytes());
            pcm.extend_from_slice(&s.to_le_bytes());
        }
        let sine_wav = encode_wav_pcm(sr, 2, &pcm, "test", "lufs");
        let sine_qa = analyze_wav_qa(&sine_wav, 2);
        // Expected: 10*log10(2 * amp^2 / 2) - 0.691 = 20*log10(amp) - 0.691 ≈ -21.80 LUFS
        assert!(
            (sine_qa.estimated_lufs - (-21.8)).abs() < 0.3,
            "expected ~ -21.8 LUFS, got {}",
            sine_qa.estimated_lufs
        );
    }

    #[test]
    fn imported_audio_cut_omits_ai_act_marker_while_ai_cut_keeps_it() {
        let dir = std::env::temp_dir().join(format!("ls_cut_prov_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.wav");
        let sr = 48_000u32;
        let n = sr as usize * 2;
        let l: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.05).sin() * 0.25).collect();
        fs::write(&src, encode_stereo_f64_to_wav_plain(sr, &l, &l)).unwrap();

        let imp_dst = dir.join("imp_cut.wav");
        trim_wav_cut_with_provenance(&src, &imp_dst, 0.0, 5, 0.05, 0.05, "import", "c1", false).unwrap();
        assert!(!has_ai_act_marker(&fs::read(&imp_dst).unwrap()));

        let ai_dst = dir.join("ai_cut.wav");
        trim_wav_cut_with_provenance(&src, &ai_dst, 0.0, 5, 0.05, 0.05, "ace-step", "c2", true).unwrap();
        assert!(has_ai_act_marker(&fs::read(&ai_dst).unwrap()));

        // Imported extend, inpaint, and stems must omit AI Act marker
        let ext_dst = dir.join("imp_ext.wav");
        extend_wav_native_with_provenance(&src, &ext_dst, 5, false, "pad", None, 110, 7, "import", "e1", false).unwrap();
        assert!(!has_ai_act_marker(&fs::read(&ext_dst).unwrap()));

        let inp_dst = dir.join("imp_inp.wav");
        inpaint_wav_native_with_provenance(&src, &inp_dst, 0.2, 1.4, "pad", None, 110, 7, "import", "i1", false).unwrap();
        assert!(!has_ai_act_marker(&fs::read(&inp_dst).unwrap()));

        let stems_dir = dir.join("imp_stems");
        let stems = separate_stems_wav_with_provenance(&src, &stems_dir, "import", "s1", false).unwrap();
        assert_eq!(stems.len(), 4);
        for st in stems {
            assert!(
                !has_ai_act_marker(&fs::read(&st.file_path).unwrap()),
                "Imported stem {} must not have AI Act marker",
                st.file_path
            );
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
