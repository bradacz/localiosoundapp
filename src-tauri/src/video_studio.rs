use crate::audio::{compute_bytes_sha256, parse_wav_pcm_stereo_f64};
use crate::db::TakeRecord;
use crate::media::{decode_audio_to_pcm_wav_with_ffmpeg, probe_video, VideoMixResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccuratePreviewOptions {
    pub video_path: String,
    pub music_path: String,
    pub preview_start_sec: f64,
    pub preview_duration_sec: f64,
    pub video_duration_sec: f64,
    pub music_duration_sec: f64,
    pub source_has_audio: bool,
    pub music_offset_sec: f64,
    pub fade_in_sec: f64,
    pub fade_out_sec: f64,
    pub short_music_mode: String,
    pub ducking_mode: String,
    pub ducking_db: f64,
    pub loudness_preset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccuratePreviewResult {
    pub wav_path: String,
    pub cache_key: String,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoCutMarker {
    pub id: String,
    pub time_sec: f64,
    pub label: String,
    pub kind: String, // "scene_cut" | "logo" | "manual"
    pub confidence: f64,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechSegment {
    pub start_sec: f64,
    pub end_sec: f64,
    pub confidence: f64,
    pub needs_confirmation: bool,
    pub kind: String, // "speech" | "ambient"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoAnalysisReport {
    pub video_path: String,
    pub duration_sec: f64,
    pub fps: Option<f64>,
    pub has_audio: bool,
    pub scene_cuts: Vec<VideoCutMarker>,
    pub speech_segments: Vec<SpeechSegment>,
    pub method: String, // "local_ffmpeg_dsp_v1"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoTimelineClip {
    pub id: String,
    pub take_id: String,
    pub label: String,
    pub file_path: String,
    pub video_start_sec: f64,
    pub duration_sec: f64,
    pub music_offset_sec: f64,
    #[serde(default)]
    pub fade_in_sec: f64,
    #[serde(default)]
    pub fade_out_sec: f64,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default)]
    pub ducking_db: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoTimelineState {
    pub video_path: String,
    pub video_duration_sec: f64,
    pub fps: Option<f64>,
    pub has_audio: bool,
    pub clips: Vec<VideoTimelineClip>,
    pub markers: Vec<VideoCutMarker>,
    pub ducking_mode: String,
    pub loudness_preset: String,
    pub video_mode: String, // "copy" | "hw_h264" | "audio_only_wav"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicCueSuggestion {
    pub id: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub role: String,
    pub mood: String,
    pub energy_hint: String,
    pub voiceover_safe_needed: bool,
    pub reason: String,
    pub matched_local_take_id: Option<String>,
    pub matched_local_title: Option<String>,
    pub match_score: Option<f64>,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn file_content_fingerprint(path: &str) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else {
        return "missing".to_string();
    };
    let Ok(meta) = f.metadata() else {
        return "missing".to_string();
    };
    let len = meta.len();
    if len <= 32 * 1024 * 1024 {
        let mut buf = Vec::with_capacity(len as usize);
        if f.read_to_end(&mut buf).is_ok() {
            return compute_bytes_sha256(&buf)[..24].to_string();
        }
    }
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut sample = Vec::with_capacity(24 + 3 * 65536);
    sample.extend_from_slice(&len.to_le_bytes());
    sample.extend_from_slice(&mtime_ns.to_le_bytes());
    let chunk = 65536usize;
    let mut buf = vec![0u8; chunk];
    for pos in [0u64, len / 2, len.saturating_sub(chunk as u64)] {
        if f.seek(SeekFrom::Start(pos)).is_ok() {
            if let Ok(n) = f.read(&mut buf) {
                sample.extend_from_slice(&buf[..n]);
            }
        }
    }
    compute_bytes_sha256(&sample)[..24].to_string()
}

pub fn accurate_preview_cache_key(opts: &AccuratePreviewOptions) -> String {
    let payload = serde_json::json!({
        "opts": opts,
        "mix_version": 2,
        "video_fp": file_content_fingerprint(&opts.video_path),
        "music_fp": file_content_fingerprint(&opts.music_path),
    })
    .to_string();
    compute_bytes_sha256(payload.as_bytes())[..24].to_string()
}

pub fn build_accurate_preview_args(opts: &AccuratePreviewOptions, out_wav: &Path) -> Vec<String> {
    let win_start = opts.preview_start_sec.max(0.0);
    let win_dur = opts.preview_duration_sec.clamp(10.0, 20.0);
    let preroll = 2.0_f64.min(win_start);
    let ctx_start = (win_start - preroll).max(0.0);
    let ctx_dur = win_dur + preroll;
    let target_lufs = if opts.loudness_preset == "youtube" { -14.0 } else { -16.0 };
    let need_loop = opts.short_music_mode == "seamless_loop"
        && opts.music_duration_sec - opts.music_offset_sec.max(0.0)
            < opts.video_duration_sec.max(win_start + win_dur);
    let duck_db = opts.ducking_db.clamp(-24.0, -4.0);
    let _ratio = (1.0 + duck_db.abs() / 3.0).clamp(2.0, 10.0);

    let mut args = vec![
        "-y".to_string(),
        "-nostdin".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-ss".to_string(),
        format!("{ctx_start:.3}"),
        "-t".to_string(),
        format!("{ctx_dur:.3}"),
        "-i".to_string(),
        opts.video_path.clone(),
    ];

    if need_loop {
        args.push("-stream_loop".to_string());
        args.push("-1".to_string());
    }
    args.push("-i".to_string());
    args.push(opts.music_path.clone());

    let music_start = (opts.music_offset_sec + ctx_start).max(0.0);
    let pad_to = music_start + ctx_dur;
    let mut mus = format!(
        "apad=whole_dur={pad_to:.3},atrim=start={music_start:.3}:duration={ctx_dur:.3},asetpts=PTS-STARTPTS"
    );
    if opts.fade_in_sec > 0.05 && ctx_start < 0.05 {
        mus.push_str(&format!(",afade=t=in:st=0:d={:.2}", opts.fade_in_sec));
    }
    if opts.fade_out_sec > 0.05 && ctx_start + ctx_dur >= opts.video_duration_sec - 0.1 {
        let fo_st = (ctx_dur - opts.fade_out_sec).max(0.0);
        mus.push_str(&format!(",afade=t=out:st={fo_st:.2}:d={:.2}", opts.fade_out_sec));
    }

    let filter = if opts.source_has_audio && opts.ducking_mode == "adaptive_sidechain" {
        format!(
            "[1:a]{mus}[m0];[0:a]apad=whole_dur={ctx_dur:.3},atrim=0:{ctx_dur:.3},asetpts=PTS-STARTPTS,asplit=2[vref][vmix];[m0][vref]sidechaincompress=threshold=0.025:ratio=6:attack=40:release=350:makeup=1[mduck];[vmix][mduck]amix=inputs=2:normalize=0,loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={ctx_dur:.3},atrim=start={preroll:.3}:duration={win_dur:.3},asetpts=PTS-STARTPTS[out]"
        )
    } else if opts.source_has_audio && opts.ducking_mode == "constant" {
        format!(
            "[1:a]{mus},volume={duck_db:.1}dB[mduck];[0:a]apad=whole_dur={ctx_dur:.3},atrim=0:{ctx_dur:.3},asetpts=PTS-STARTPTS[vmix];[vmix][mduck]amix=inputs=2:normalize=0,loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={ctx_dur:.3},atrim=start={preroll:.3}:duration={win_dur:.3},asetpts=PTS-STARTPTS[out]"
        )
    } else if opts.source_has_audio {
        format!(
            "[1:a]{mus}[m0];[0:a]apad=whole_dur={ctx_dur:.3},atrim=0:{ctx_dur:.3},asetpts=PTS-STARTPTS[vmix];[vmix][m0]amix=inputs=2:normalize=0,loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={ctx_dur:.3},atrim=start={preroll:.3}:duration={win_dur:.3},asetpts=PTS-STARTPTS[out]"
        )
    } else {
        format!(
            "[1:a]{mus},loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={ctx_dur:.3},atrim=start={preroll:.3}:duration={win_dur:.3},asetpts=PTS-STARTPTS[out]"
        )
    };

    args.extend([
        "-filter_complex".to_string(),
        filter,
        "-map".to_string(),
        "[out]".to_string(),
        "-ar".to_string(),
        "48000".to_string(),
        "-ac".to_string(),
        "2".to_string(),
        out_wav.to_string_lossy().to_string(),
    ]);
    args
}

pub fn render_accurate_video_preview(
    ffmpeg_path: &Path,
    opts: &AccuratePreviewOptions,
    cache_dir: &Path,
) -> Result<AccuratePreviewResult, String> {
    fs::create_dir_all(cache_dir).map_err(|e| format!("Cannot create preview cache dir: {e}"))?;
    let key = accurate_preview_cache_key(opts);
    let out_wav = cache_dir.join(format!("preview_{key}.wav"));
    let win_start = opts.preview_start_sec.max(0.0);
    let win_dur = opts.preview_duration_sec.clamp(10.0, 20.0);

    if out_wav.exists() && fs::metadata(&out_wav).map(|m| m.len() > 1000).unwrap_or(false) {
        return Ok(AccuratePreviewResult {
            wav_path: out_wav.to_string_lossy().to_string(),
            cache_key: key,
            start_sec: win_start,
            duration_sec: win_dur,
            cached: true,
        });
    }

    let tmp_wav = cache_dir.join(format!("preview_{key}.part.wav"));
    let args = build_accurate_preview_args(opts, &tmp_wav);
    let output = Command::new(ffmpeg_path)
        .args(&args)
        .output()
        .map_err(|e| format!("Failed launching FFmpeg for accurate preview: {e}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(&tmp_wav);
        return Err(format!(
            "Accurate preview FFmpeg failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let raw_out = fs::read(&tmp_wav).map_err(|e| {
        let _ = fs::remove_file(&tmp_wav);
        format!("Failed reading generated accurate preview: {e}")
    })?;
    let actual_dur = match parse_wav_pcm_stereo_f64(&raw_out) {
        Some((sr, l, _)) if sr > 0 => l.len() as f64 / sr as f64,
        _ => {
            let _ = fs::remove_file(&tmp_wav);
            return Err("Accurate preview produced invalid PCM WAV output.".to_string());
        }
    };
    if (actual_dur - win_dur).abs() > 0.35 {
        let _ = fs::remove_file(&tmp_wav);
        return Err(format!(
            "Accurate preview duration mismatch: expected {win_dur:.2}s, got {actual_dur:.2}s."
        ));
    }
    fs::rename(&tmp_wav, &out_wav).map_err(|e| {
        let _ = fs::remove_file(&tmp_wav);
        format!("Failed finalizing accurate preview: {e}")
    })?;

    Ok(AccuratePreviewResult {
        wav_path: out_wav.to_string_lossy().to_string(),
        cache_key: key,
        start_sec: win_start,
        duration_sec: round2(actual_dur),
        cached: false,
    })
}

pub fn build_multiclip_video_mix_args(
    state: &VideoTimelineState,
    output_path: &Path,
    hw_encoder: &str,
) -> Result<Vec<String>, String> {
    if state.clips.is_empty() {
        return Err("Časová osa videa neobsahuje žádné hudební klipy.".to_string());
    }
    let target_lufs = if state.loudness_preset == "youtube" { -14.0 } else { -16.0 };
    let video_dur = state.video_duration_sec.max(0.5);
    let is_audio_only = state.video_mode == "audio_only_wav";

    let mut args = vec![
        "-y".to_string(),
        "-nostdin".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-i".to_string(),
        state.video_path.clone(),
    ];
    for c in &state.clips {
        args.push("-i".to_string());
        args.push(c.file_path.clone());
    }

    let mut filter_parts = Vec::new();
    let mut mix_labels = Vec::new();
    for (idx, c) in state.clips.iter().enumerate() {
        let input_idx = idx + 1;
        let delay_ms = (c.video_start_sec.max(0.0) * 1000.0).round() as u64;
        let dur = c.duration_sec.max(0.25);
        let offset = c.music_offset_sec.max(0.0);
        let mut chain = format!(
            "[{input_idx}:a]atrim=start={offset:.3}:duration={dur:.3},asetpts=PTS-STARTPTS"
        );
        if c.gain_db.abs() > 0.05 {
            chain.push_str(&format!(",volume={:.1}dB", c.gain_db.clamp(-24.0, 12.0)));
        }
        if c.fade_in_sec > 0.05 {
            chain.push_str(&format!(",afade=t=in:st=0:d={:.2}", c.fade_in_sec));
        }
        if c.fade_out_sec > 0.05 {
            let fo_st = (dur - c.fade_out_sec).max(0.0);
            chain.push_str(&format!(",afade=t=out:st={fo_st:.2}:d={:.2}", c.fade_out_sec));
        }
        if delay_ms > 0 {
            chain.push_str(&format!(",adelay={delay_ms}|{delay_ms}"));
        }
        let lbl = format!("c{idx}");
        chain.push_str(&format!("[{lbl}]"));
        filter_parts.push(chain);
        mix_labels.push(format!("[{lbl}]"));
    }

    let music_bus = if mix_labels.len() == 1 {
        mix_labels[0].clone()
    } else {
        filter_parts.push(format!(
            "{}amix=inputs={}:normalize=0[mbus]",
            mix_labels.join(""),
            mix_labels.len()
        ));
        "[mbus]".to_string()
    };

    if state.has_audio && state.ducking_mode == "adaptive_sidechain" {
        filter_parts.push(format!(
            "[0:a]apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS,asplit=2[vref][vmix];{music_bus}apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[mfull];[mfull][vref]sidechaincompress=threshold=0.025:ratio=6:attack=40:release=350:makeup=1[mduck];[vmix][mduck]amix=inputs=2:normalize=0,loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[aout]"
        ));
    } else if state.has_audio && state.ducking_mode == "constant" {
        filter_parts.push(format!(
            "{music_bus}volume=-12dB,apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[mduck];[0:a]apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[vmix];[vmix][mduck]amix=inputs=2:normalize=0,loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[aout]"
        ));
    } else if state.has_audio {
        filter_parts.push(format!(
            "[0:a]apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[vmix];{music_bus}apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[mfull];[vmix][mfull]amix=inputs=2:normalize=0,loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[aout]"
        ));
    } else {
        filter_parts.push(format!(
            "{music_bus}loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11,apad=whole_dur={video_dur:.3},atrim=0:{video_dur:.3},asetpts=PTS-STARTPTS[aout]"
        ));
    }

    args.push("-filter_complex".to_string());
    args.push(filter_parts.join(";"));

    if is_audio_only {
        args.extend([
            "-map".to_string(),
            "[aout]".to_string(),
            "-ar".to_string(),
            "48000".to_string(),
            "-ac".to_string(),
            "2".to_string(),
        ]);
    } else if state.video_mode == "hw_h264" {
        args.extend([
            "-map".to_string(),
            "0:v:0".to_string(),
            "-map".to_string(),
            "[aout]".to_string(),
            "-c:v".to_string(),
            hw_encoder.to_string(),
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "192k".to_string(),
            "-shortest".to_string(),
        ]);
    } else {
        args.extend([
            "-map".to_string(),
            "0:v:0".to_string(),
            "-map".to_string(),
            "[aout]".to_string(),
            "-c:v".to_string(),
            "copy".to_string(),
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "192k".to_string(),
            "-shortest".to_string(),
        ]);
    }
    args.push(output_path.to_string_lossy().to_string());
    Ok(args)
}

pub fn render_multiclip_video_timeline(
    ffmpeg_path: &Path,
    state: &VideoTimelineState,
    output_path: &Path,
    hw_encoder: &str,
) -> Result<VideoMixResult, String> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create output dir: {e}"))?;
    }
    let ext = output_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");
    let part_path = output_path.with_extension(format!("part.{ext}"));
    let started = Instant::now();
    let args = build_multiclip_video_mix_args(state, &part_path, hw_encoder)?;
    let out = Command::new(ffmpeg_path)
        .args(&args)
        .output()
        .map_err(|e| format!("Failed launching FFmpeg: {e}"))?;
    if !out.status.success() {
        let _ = fs::remove_file(&part_path);
        return Err(format!(
            "Multiclip video export failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    fs::rename(&part_path, output_path).map_err(|e| {
        let _ = fs::remove_file(&part_path);
        format!("Failed finalizing exported file: {e}")
    })?;
    let meta = fs::metadata(output_path).map_err(|e| e.to_string())?;
    Ok(VideoMixResult {
        output_path: output_path.to_string_lossy().to_string(),
        output_bytes: meta.len(),
        duration_sec: state.video_duration_sec,
        encoder_used: if state.video_mode == "audio_only_wav" {
            "pcm_s16le".to_string()
        } else if state.video_mode == "hw_h264" {
            hw_encoder.to_string()
        } else {
            "copy".to_string()
        },
        elapsed_ms: started.elapsed().as_millis(),
    })
}

pub fn parse_ffmpeg_showinfo_pts(stderr: &str) -> Vec<f64> {
    let mut times = Vec::new();
    for line in stderr.lines() {
        if let Some(idx) = line.find("pts_time:") {
            let tail = &line[idx + 9..];
            let token = tail.split_whitespace().next().unwrap_or("");
            if let Ok(t) = token.parse::<f64>() {
                if t.is_finite() && t > 0.1 {
                    times.push(round2(t));
                }
            }
        }
    }
    times
}

pub fn detect_speech_segments_pcm(sr: u32, mono: &[f64]) -> Vec<SpeechSegment> {
    if mono.is_empty() || sr == 0 {
        return Vec::new();
    }
    let hop_sec = 0.25;
    let hop = ((sr as f64) * hop_sec).round().max(1.0) as usize;
    let num_frames = mono.len().div_ceil(hop);
    let mut segs: Vec<SpeechSegment> = Vec::new();
    let mut active_kind: Option<(&str, usize, f64)> = None;

    for f in 0..num_frames {
        let s = f * hop;
        let e = (s + hop).min(mono.len());
        let slice = &mono[s..e];
        let sq = slice.iter().map(|x| x * x).sum::<f64>() / (e - s).max(1) as f64;
        let rms = sq.sqrt();
        let mut zcr = 0usize;
        for i in 1..slice.len() {
            if (slice[i] >= 0.0) != (slice[i - 1] >= 0.0) {
                zcr += 1;
            }
        }
        let zcr_rate = zcr as f64 / slice.len().max(1) as f64;
        // Measure sub-frame (50 ms) envelope modulation & ZCR variance to reject steady pure tones
        let sub_n = (slice.len() / 5).max(1);
        let mut sub_rms = Vec::with_capacity(5);
        let mut sub_zcr = Vec::with_capacity(5);
        for k in 0..5 {
            let a = k * sub_n;
            let b = if k == 4 { slice.len() } else { ((k + 1) * sub_n).min(slice.len()) };
            if b <= a {
                continue;
            }
            let sub = &slice[a..b];
            let s_sq = sub.iter().map(|x| x * x).sum::<f64>() / sub.len() as f64;
            sub_rms.push(s_sq.sqrt());
            let mut sz = 0usize;
            for i in 1..sub.len() {
                if (sub[i] >= 0.0) != (sub[i - 1] >= 0.0) {
                    sz += 1;
                }
            }
            sub_zcr.push(sz as f64 / sub.len().max(1) as f64);
        }
        let rms_mean = sub_rms.iter().sum::<f64>() / sub_rms.len().max(1) as f64;
        let rms_var = sub_rms.iter().map(|v| (v - rms_mean).powi(2)).sum::<f64>() / sub_rms.len().max(1) as f64;
        let env_mod = if rms_mean > 1e-6 { rms_var.sqrt() / rms_mean } else { 0.0 };
        let zcr_mean = sub_zcr.iter().sum::<f64>() / sub_zcr.len().max(1) as f64;
        let zcr_var = sub_zcr.iter().map(|v| (v - zcr_mean).powi(2)).sum::<f64>() / sub_zcr.len().max(1) as f64;

        // Speech heuristic: moderate RMS, mid ZCR, AND envelope/ZCR modulation (syllabic dynamics)
        let (kind, conf) = if rms >= 0.025
            && (0.02..=0.35).contains(&zcr_rate)
            && (env_mod >= 0.08 || zcr_var >= 0.005)
        {
            ("speech", (0.55 + (env_mod * 0.6).min(0.30)).clamp(0.4, 0.85))
        } else if rms >= 0.015 {
            ("ambient", 0.5)
        } else {
            ("silence", 0.8)
        };

        if kind == "silence" {
            if let Some((ak, start_f, conf_sum)) = active_kind.take() {
                let dur = (f - start_f) as f64 * hop_sec;
                if dur >= 0.5 {
                    let avg_c = round2(conf_sum / (f - start_f).max(1) as f64);
                    segs.push(SpeechSegment {
                        start_sec: round2(start_f as f64 * hop_sec),
                        end_sec: round2(f as f64 * hop_sec),
                        confidence: avg_c,
                        needs_confirmation: avg_c < 0.6,
                        kind: ak.to_string(),
                    });
                }
            }
        } else if let Some((ak, start_f, conf_sum)) = active_kind {
            if ak == kind {
                active_kind = Some((ak, start_f, conf_sum + conf));
            } else {
                let dur = (f - start_f) as f64 * hop_sec;
                if dur >= 0.5 {
                    let avg_c = round2(conf_sum / (f - start_f).max(1) as f64);
                    segs.push(SpeechSegment {
                        start_sec: round2(start_f as f64 * hop_sec),
                        end_sec: round2(f as f64 * hop_sec),
                        confidence: avg_c,
                        needs_confirmation: avg_c < 0.6,
                        kind: ak.to_string(),
                    });
                }
                active_kind = Some((kind, f, conf));
            }
        } else {
            active_kind = Some((kind, f, conf));
        }
    }

    if let Some((ak, start_f, conf_sum)) = active_kind {
        let dur = (num_frames - start_f) as f64 * hop_sec;
        if dur >= 0.5 {
            let avg_c = round2(conf_sum / (num_frames - start_f).max(1) as f64);
            segs.push(SpeechSegment {
                start_sec: round2(start_f as f64 * hop_sec),
                end_sec: round2(mono.len() as f64 / sr as f64),
                confidence: avg_c,
                needs_confirmation: avg_c < 0.6,
                kind: ak.to_string(),
            });
        }
    }
    segs
}

pub fn analyze_video_local(
    ffmpeg_path: &Path,
    ffprobe_path: &Path,
    video_path: &Path,
    detect_scenes: bool,
    detect_speech: bool,
) -> Result<VideoAnalysisReport, String> {
    let probe = probe_video(ffprobe_path, video_path)?;
    let mut scene_cuts = Vec::new();
    if detect_scenes {
        let out = Command::new(ffmpeg_path)
            .args([
                "-nostdin",
                "-hide_banner",
                "-i",
                &video_path.to_string_lossy(),
                "-vf",
                "select='gt(scene,0.32)',showinfo",
                "-an",
                "-f",
                "null",
                "-",
            ])
            .output()
            .map_err(|e| format!("Scene detection failed: {e}"))?;
        let stderr = String::from_utf8_lossy(&out.stderr);
        for (idx, t) in parse_ffmpeg_showinfo_pts(&stderr).into_iter().enumerate() {
            scene_cuts.push(VideoCutMarker {
                id: format!("sc_{}", idx + 1),
                time_sec: t,
                label: format!("Scéna {}", idx + 2),
                kind: "scene_cut".to_string(),
                confidence: 0.72,
                confirmed: true,
            });
        }
    }

    let mut speech_segments = Vec::new();
    if detect_speech && probe.has_audio {
        let tmp_wav = std::env::temp_dir().join(format!("ls_vad_{}.wav", Uuid::new_v4()));
        if decode_audio_to_pcm_wav_with_ffmpeg(ffmpeg_path, video_path, &tmp_wav).is_ok() {
            if let Ok(bytes) = fs::read(&tmp_wav) {
                if let Some((sr, l, r)) = parse_wav_pcm_stereo_f64(&bytes) {
                    let mono: Vec<f64> = l.iter().zip(r.iter()).map(|(&a, &b)| 0.5 * (a + b)).collect();
                    speech_segments = detect_speech_segments_pcm(sr, &mono);
                }
            }
            let _ = fs::remove_file(&tmp_wav);
        }
    }

    Ok(VideoAnalysisReport {
        video_path: probe.file_path,
        duration_sec: round2(probe.duration_sec),
        fps: probe.fps,
        has_audio: probe.has_audio,
        scene_cuts,
        speech_segments,
        method: "local_ffmpeg_dsp_v1".to_string(),
    })
}

pub fn build_video_music_plan(
    analysis: &VideoAnalysisReport,
    local_takes: &[TakeRecord],
) -> Vec<MusicCueSuggestion> {
    let dur = analysis.duration_sec.max(1.0);
    let mut points = vec![0.0_f64];
    for sc in &analysis.scene_cuts {
        if sc.confirmed && sc.time_sec > 1.5 && sc.time_sec < dur - 2.0 {
            points.push(round2(sc.time_sec));
        }
    }
    let logo_start = if dur >= 12.0 { Some(round2(dur - 3.5)) } else { None };
    if let Some(ls) = logo_start {
        if ls > *points.last().unwrap_or(&0.0) + 1.5 {
            points.push(ls);
        }
    }
    points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    points.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    points.push(round2(dur));

    let mut cues = Vec::new();
    for i in 0..(points.len() - 1) {
        let st = points[i];
        let en = points[i + 1];
        let seg_dur = (en - st).max(0.5);
        let has_speech = analysis
            .speech_segments
            .iter()
            .any(|s| s.kind == "speech" && en.min(s.end_sec) - st.max(s.start_sec) > 0.3);
        let is_outro = logo_start.map(|ls| (st - ls).abs() < 0.5).unwrap_or(false);

        let (role, mood, energy_hint, reason) = if is_outro {
            ("outro", "resolving", "low-to-hit", "Závěr / logo scéna")
        } else if has_speech {
            ("underscore", "calm", "low", "Detekována řeč — doporučen klidný VO-safe podklad")
        } else if i == 0 {
            ("main", "engaging", "medium", "Úvodní scéna")
        } else {
            ("transition", "energetic", "medium-high", "Změna scény")
        };

        // Match existing local take FIRST
        let mut best: Option<(&TakeRecord, f64)> = None;
        for t in local_takes {
            if t.file_path.is_none() {
                continue;
            }
            let mut score = 0.35;
            if has_speech && t.voiceover_safe {
                score += 0.35;
            }
            if t.duration_sec as f64 >= seg_dur {
                score += 0.2;
            }
            if t.approved {
                score += 0.1;
            }
            if best.map(|(_, bs)| score > bs).unwrap_or(true) {
                best = Some((t, score));
            }
        }

        cues.push(MusicCueSuggestion {
            id: format!("cue_{}", i + 1),
            start_sec: st,
            end_sec: en,
            role: role.to_string(),
            mood: mood.to_string(),
            energy_hint: energy_hint.to_string(),
            voiceover_safe_needed: has_speech,
            reason: reason.to_string(),
            matched_local_take_id: best.map(|(t, _)| t.id.clone()),
            matched_local_title: best.map(|(t, _)| t.title_cs.clone()),
            match_score: best.map(|(_, s)| round2(s)),
        });
    }
    cues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accurate_preview_cache_key_invalidates_on_any_param_change_and_builds_valid_args() {
        let base = AccuratePreviewOptions {
            video_path: "/tmp/v.mp4".to_string(),
            music_path: "/tmp/m.wav".to_string(),
            preview_start_sec: 10.0,
            preview_duration_sec: 12.0,
            video_duration_sec: 30.0,
            music_duration_sec: 20.0,
            source_has_audio: true,
            music_offset_sec: 0.0,
            fade_in_sec: 0.5,
            fade_out_sec: 1.0,
            short_music_mode: "seamless_loop".to_string(),
            ducking_mode: "adaptive_sidechain".to_string(),
            ducking_db: -14.0,
            loudness_preset: "social".to_string(),
        };
        let mut changed = base.clone();
        changed.ducking_db = -18.0;
        assert_ne!(accurate_preview_cache_key(&base), accurate_preview_cache_key(&changed));

        let args = build_accurate_preview_args(&base, Path::new("/tmp/prev.wav"));
        let joined = args.join(" ");
        assert!(joined.contains("sidechaincompress"));
        assert!(joined.contains("loudnorm=I=-16.0"));
        assert!(joined.contains("atrim=start=2.000:duration=12.000"));
        changed.music_duration_sec = 40.0;
        changed.music_offset_sec = 20.0;
        let offset = build_accurate_preview_args(&changed, Path::new("/tmp/prev.wav"));
        assert!(offset.contains(&"-stream_loop".to_string()));
    }

    #[test]
    fn multiclip_video_timeline_args_separate_video_start_and_music_offset_and_support_audio_only() {
        let state = VideoTimelineState {
            video_path: "/tmp/v.mp4".to_string(),
            video_duration_sec: 30.0,
            fps: Some(30.0),
            has_audio: true,
            clips: vec![
                VideoTimelineClip {
                    id: "c1".to_string(),
                    take_id: "t1".to_string(),
                    label: "Intro".to_string(),
                    file_path: "/tmp/m1.wav".to_string(),
                    video_start_sec: 2.0,
                    duration_sec: 10.0,
                    music_offset_sec: 7.5,
                    fade_in_sec: 0.5,
                    fade_out_sec: 1.0,
                    gain_db: 0.0,
                    ducking_db: -12.0,
                },
                VideoTimelineClip {
                    id: "c2".to_string(),
                    take_id: "t2".to_string(),
                    label: "Outro".to_string(),
                    file_path: "/tmp/m2.wav".to_string(),
                    video_start_sec: 25.0,
                    duration_sec: 5.0,
                    music_offset_sec: 1.25,
                    fade_in_sec: 0.2,
                    fade_out_sec: 1.5,
                    gain_db: 1.5,
                    ducking_db: 0.0,
                },
            ],
            markers: vec![],
            ducking_mode: "adaptive_sidechain".to_string(),
            loudness_preset: "youtube".to_string(),
            video_mode: "audio_only_wav".to_string(),
        };
        let args = build_multiclip_video_mix_args(&state, Path::new("/tmp/out.wav"), "copy").unwrap();
        let joined = args.join(" ");
        assert!(joined.contains("atrim=start=7.500:duration=10.000"));
        assert!(joined.contains("adelay=2000|2000"));
        assert!(joined.contains("atrim=start=1.250:duration=5.000"));
        assert!(joined.contains("adelay=25000|25000"));
        assert!(joined.contains("loudnorm=I=-14.0"));
        assert!(!joined.contains("0:v:0"));
    }

    #[test]
    fn local_speech_detector_and_scene_parser_and_local_first_music_plan() {
        let stderr = "[Parsed_showinfo_1] n:1 pts_time:18.02 pos:123\n[Parsed_showinfo_1] n:2 pts_time:27.00 pos:456\n";
        assert_eq!(parse_ffmpeg_showinfo_pts(stderr), vec![18.02, 27.0]);

        let sr = 16_000u32;
        let mut mono = vec![0.0_f64; sr as usize * 4];
        // Synthetic speech-like signal from 1s..3s
        for (i, s) in mono[sr as usize..sr as usize * 3].iter_mut().enumerate() {
            *s = ((i as f64) * 0.22).sin() * 0.12;
        }
        let segs = detect_speech_segments_pcm(sr, &mono);
        assert!(!segs.is_empty());

        let report = VideoAnalysisReport {
            video_path: "/tmp/v.mp4".to_string(),
            duration_sec: 30.0,
            fps: Some(30.0),
            has_audio: true,
            scene_cuts: vec![VideoCutMarker {
                id: "sc_1".to_string(),
                time_sec: 18.0,
                label: "Scéna 2".to_string(),
                kind: "scene_cut".to_string(),
                confidence: 0.8,
                confirmed: true,
            }],
            speech_segments: vec![SpeechSegment {
                start_sec: 2.0,
                end_sec: 12.0,
                confidence: 0.8,
                needs_confirmation: false,
                kind: "speech".to_string(),
            }],
            method: "local_ffmpeg_dsp_v1".to_string(),
        };
        let cues = build_video_music_plan(&report, &[]);
        assert!(cues.len() >= 3);
        assert!(cues[0].voiceover_safe_needed);
        assert_eq!(cues.last().unwrap().role, "outro");
    }

    #[test]
    fn multiclip_silent_video_pads_audio_and_steady_sine_not_speech() {
        // 1. Steady 440 Hz sine wave must NOT be classified as speech
        let sr = 16_000u32;
        let sine: Vec<f64> = (0..(sr as usize * 3))
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sr as f64).sin() * 0.15)
            .collect();
        let segs = detect_speech_segments_pcm(sr, &sine);
        assert!(
            segs.iter().all(|s| s.kind != "speech"),
            "steady sine tone must not be classified as speech: {segs:?}"
        );

        // 2. Silent video timeline args must pad audio to exact video_duration_sec
        let state = VideoTimelineState {
            video_path: "/tmp/silent_30s.mp4".to_string(),
            video_duration_sec: 30.0,
            fps: Some(30.0),
            has_audio: false,
            clips: vec![VideoTimelineClip {
                id: "c1".to_string(),
                take_id: "t1".to_string(),
                label: "6s music".to_string(),
                file_path: "/tmp/m6.wav".to_string(),
                video_start_sec: 0.0,
                duration_sec: 6.0,
                music_offset_sec: 0.0,
                fade_in_sec: 0.2,
                fade_out_sec: 0.5,
                gain_db: 0.0,
                ducking_db: -12.0,
            }],
            markers: vec![],
            ducking_mode: "adaptive_sidechain".to_string(),
            loudness_preset: "social".to_string(),
            video_mode: "copy".to_string(),
        };
        let args = build_multiclip_video_mix_args(&state, Path::new("/tmp/out.mp4"), "libx264").unwrap();
        let filter_idx = args.iter().position(|a| a == "-filter_complex").unwrap();
        let filter = &args[filter_idx + 1];
        assert!(
            filter.contains("apad=whole_dur=30.000,atrim=0:30.000"),
            "silent video mix must pad audio to video duration: {filter}"
        );
    }

    #[test]
    fn accurate_preview_cache_key_tracks_content_and_pads_short_music_window() {
        let dir = std::env::temp_dir().join(format!("ls_prev_fp_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let vid = dir.join("v.mp4");
        let mus = dir.join("m.wav");
        fs::write(&vid, b"VIDEO_BYTES_12345678").unwrap();
        fs::write(&mus, b"MUSIC_BYTES_12345678").unwrap();

        let opts = AccuratePreviewOptions {
            video_path: vid.to_string_lossy().to_string(),
            music_path: mus.to_string_lossy().to_string(),
            video_duration_sec: 30.0,
            music_duration_sec: 20.0,
            source_has_audio: false,
            preview_start_sec: 15.0,
            preview_duration_sec: 15.0,
            short_music_mode: "once_fade".to_string(),
            music_offset_sec: 0.0,
            fade_in_sec: 0.0,
            fade_out_sec: 0.5,
            ducking_mode: "adaptive_sidechain".to_string(),
            ducking_db: -12.0,
            loudness_preset: "social".to_string(),
        };
        let key1 = accurate_preview_cache_key(&opts);
        // Replace music file with equal-length silence -> cache key MUST change!
        fs::write(&mus, b"00000000000000000000").unwrap();
        let key2 = accurate_preview_cache_key(&opts);
        assert_ne!(key1, key2, "cache key must change when file content changes at same path & length");

        let args = build_accurate_preview_args(&opts, &dir.join("out.wav"));
        let fi = args.iter().position(|a| a == "-filter_complex").unwrap();
        let flt = &args[fi + 1];
        assert!(
            flt.contains("apad=whole_dur=30.000,atrim=start=13.000:duration=17.000"),
            "preview must pad short music before trimming tail window: {flt}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
