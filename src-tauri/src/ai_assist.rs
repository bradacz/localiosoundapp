use crate::audio::parse_wav_pcm_stereo_f64;
use crate::style::extract_audio_fingerprint;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeRange {
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedSection {
    pub id: String,
    pub label: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub confidence: f64,
    pub avg_energy_db: f64,
    pub source: String, // "detected_dsp" | "manual"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioAnalysisReport {
    pub method: String, // always "local_dsp_v1"
    pub duration_sec: f64,
    pub sample_rate: u32,
    pub estimated_bpm: f64,
    pub bpm_confidence: f64,
    pub beats_sec: Vec<f64>,
    pub estimated_key: String,
    pub key_confidence: f64,
    pub energy_curve: Vec<f64>,
    pub energy_hop_sec: f64,
    pub silence_regions: Vec<TimeRange>,
    pub detected_sections: Vec<DetectedSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartCutCandidate {
    pub rank: usize,
    pub start_sec: f64,
    pub duration_sec: i32,
    pub score: f64,
    pub reason: String,
    pub beat_aligned: bool,
    pub fade_in_sec: f64,
    pub fade_out_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasteringIssue {
    pub code: String,
    pub severity: String, // "info" | "warn" | "critical"
    pub explanation_cs: String,
    pub explanation_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasteringAdvice {
    pub current_lufs: f64,
    pub peak_dbfs: f64,
    pub dynamic_range_db: f64,
    pub low_ratio: f64,
    pub mid_ratio: f64,
    pub high_ratio: f64,
    pub issues: Vec<MasteringIssue>,
    pub recommended_lufs: f64,
    pub recommended_vo_pocket: bool,
    pub recommended_warmth_eq: bool,
    pub recommended_fade_in_sec: f64,
    pub recommended_fade_out_sec: f64,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn rms_db(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return -96.0;
    }
    let sum_sq: f64 = samples.iter().map(|x| x * x).sum();
    let mean = sum_sq / samples.len() as f64;
    if mean > 1e-10 {
        10.0 * mean.log10()
    } else {
        -96.0
    }
}

pub fn analyze_wav_bytes(wav_bytes: &[u8]) -> Result<AudioAnalysisReport, String> {
    let (sr, left, right) = parse_wav_pcm_stereo_f64(wav_bytes)
        .ok_or_else(|| "Analýza vyžaduje 16-bit PCM WAV soubor.".to_string())?;
    let total_samples = left.len();
    if total_samples == 0 || sr == 0 {
        return Err("Audio soubor je prázdný.".to_string());
    }
    let srf = sr as f64;
    let duration_sec = total_samples as f64 / srf;

    // Mono mixdown for tempo / energy / silence analysis
    let mono: Vec<f64> = left
        .iter()
        .zip(right.iter())
        .map(|(&l, &r)| 0.5 * (l + r))
        .collect();

    // 1. 50 ms RMS envelope & onset strength (for BPM & beat tracking)
    let hop_sec = 0.05;
    let hop = ((sr as f64) * hop_sec).round().max(1.0) as usize;
    let num_frames = total_samples.div_ceil(hop);
    let mut env = Vec::with_capacity(num_frames);
    let mut env_db = Vec::with_capacity(num_frames);
    for f in 0..num_frames {
        let start = f * hop;
        let end = (start + hop).min(total_samples);
        let slice = &mono[start..end];
        let sq = slice.iter().map(|x| x * x).sum::<f64>() / (end - start).max(1) as f64;
        let rms = sq.sqrt();
        env.push(rms);
        env_db.push(if sq > 1e-10 { 10.0 * sq.log10() } else { -96.0 });
    }

    let mut onset = vec![0.0_f64; num_frames];
    for i in 1..num_frames {
        onset[i] = (env[i] - env[i - 1]).max(0.0);
    }

    // Autocorrelation over BPM range [60..180] (lag in 50 ms frames: 6..20)
    let mut best_bpm = 120.0_f64;
    let mut best_corr = 0.0_f64;
    let mut total_energy = 0.0_f64;
    for &o in &onset {
        total_energy += o * o;
    }

    let min_lag = (60.0 / (180.0 * hop_sec)).round().max(2.0) as usize;
    let max_lag = (60.0 / (60.0 * hop_sec)).round().min((onset.len() / 2) as f64) as usize;
    let mut corr_sum = 0.0_f64;
    let mut corr_cnt = 0usize;

    if max_lag > min_lag && total_energy > 1e-9 {
        for lag in min_lag..=max_lag {
            let mut c = 0.0_f64;
            for i in lag..onset.len() {
                c += onset[i] * onset[i - lag];
            }
            c /= total_energy;
            corr_sum += c;
            corr_cnt += 1;
            if c > best_corr {
                best_corr = c;
                best_bpm = 60.0 / (lag as f64 * hop_sec);
            }
        }
    }

    let mean_corr = if corr_cnt > 0 { corr_sum / corr_cnt as f64 } else { 0.0 };
    let bpm_confidence = if best_corr <= 0.01 || total_energy <= 1e-9 {
        0.0
    } else {
        ((best_corr - mean_corr) / best_corr.max(0.05)).clamp(0.0, 1.0)
    };
    let estimated_bpm = round2(best_bpm.clamp(60.0, 180.0));

    // Beat grid phase detection
    let beat_period_sec = 60.0 / estimated_bpm.max(60.0);
    let mut beats_sec = Vec::new();
    if bpm_confidence >= 0.25 && duration_sec >= beat_period_sec {
        let period_frames = (beat_period_sec / hop_sec).round().max(1.0) as usize;
        let mut best_phase = 0usize;
        let mut best_phase_score = -1.0_f64;
        for ph in 0..period_frames.min(onset.len()) {
            let mut s = 0.0_f64;
            let mut idx = ph;
            while idx < onset.len() {
                s += onset[idx];
                idx += period_frames;
            }
            if s > best_phase_score {
                best_phase_score = s;
                best_phase = ph;
            }
        }
        let mut t = best_phase as f64 * hop_sec;
        while t < duration_sec && beats_sec.len() < 1000 {
            beats_sec.push(round2(t));
            t += beat_period_sec;
        }
    }

    // 2. Key estimation via existing Krumhansl-Schmuckler fingerprint
    let (estimated_key, key_confidence) = match extract_audio_fingerprint(wav_bytes) {
        Some(fp) => (fp.estimated_key, fp.key_confidence),
        None => ("Unknown".to_string(), 0.0),
    };

    // 3. Silence regions (< -45 dBFS for >= 0.4 s)
    let mut silence_regions = Vec::new();
    let sil_thresh = -45.0_f64;
    let mut sil_start: Option<usize> = None;
    for (i, &db) in env_db.iter().enumerate() {
        if db < sil_thresh {
            if sil_start.is_none() {
                sil_start = Some(i);
            }
        } else if let Some(s_idx) = sil_start.take() {
            let dur = (i - s_idx) as f64 * hop_sec;
            if dur >= 0.4 {
                silence_regions.push(TimeRange {
                    start_sec: round2(s_idx as f64 * hop_sec),
                    end_sec: round2(i as f64 * hop_sec),
                });
            }
        }
    }
    if let Some(s_idx) = sil_start {
        let dur = (env_db.len() - s_idx) as f64 * hop_sec;
        if dur >= 0.4 {
            silence_regions.push(TimeRange {
                start_sec: round2(s_idx as f64 * hop_sec),
                end_sec: round2(duration_sec),
            });
        }
    }

    // 4. 0.5s normalized energy curve
    let energy_hop_sec = 0.5;
    let e_hop = ((sr as f64) * energy_hop_sec).round().max(1.0) as usize;
    let e_frames = total_samples.div_ceil(e_hop);
    let mut raw_e = Vec::with_capacity(e_frames);
    let mut max_e = 1e-6_f64;
    for f in 0..e_frames {
        let s = f * e_hop;
        let e = (s + e_hop).min(total_samples);
        let sq = mono[s..e].iter().map(|x| x * x).sum::<f64>() / (e - s).max(1) as f64;
        let val = sq.sqrt();
        if val > max_e {
            max_e = val;
        }
        raw_e.push(val);
    }
    let energy_curve: Vec<f64> = raw_e.iter().map(|v| round2((v / max_e).clamp(0.0, 1.0))).collect();

    // 5. Coarse section segmentation (up to 6 segments) based on energy transitions
    let target_seg_len = (duration_sec / 4.0).clamp(4.0, 30.0);
    let mut boundaries = vec![0.0_f64];
    let mut cur = target_seg_len;
    while cur + 2.5 < duration_sec && boundaries.len() < 6 {
        // Snap boundary slightly toward strongest energy jump within ±2s
        let center_idx = (cur / energy_hop_sec).round() as usize;
        let win = (2.0 / energy_hop_sec).round() as usize;
        let lo = center_idx.saturating_sub(win).max(1);
        let hi = (center_idx + win).min(energy_curve.len().saturating_sub(1));
        let mut snap_idx = center_idx.min(energy_curve.len().saturating_sub(1));
        let mut max_delta = -1.0_f64;
        for idx in lo..=hi {
            let d = (energy_curve[idx] - energy_curve[idx - 1]).abs();
            if d > max_delta {
                max_delta = d;
                snap_idx = idx;
            }
        }
        let b_sec = round2(snap_idx as f64 * energy_hop_sec);
        if b_sec > boundaries.last().copied().unwrap_or(0.0) + 1.5 {
            boundaries.push(b_sec);
        }
        cur = b_sec + target_seg_len;
    }
    boundaries.push(round2(duration_sec));

    let mut detected_sections = Vec::with_capacity(boundaries.len() - 1);
    for i in 0..(boundaries.len() - 1) {
        let s = boundaries[i];
        let e = boundaries[i + 1];
        let s_smp = ((s * srf).round() as usize).min(total_samples);
        let e_smp = ((e * srf).round() as usize).min(total_samples);
        let avg_db = rms_db(&mono[s_smp..e_smp]);
        let s_e = ((s / energy_hop_sec).floor() as usize).min(energy_curve.len().saturating_sub(1));
        let e_e = ((e / energy_hop_sec).ceil() as usize).min(energy_curve.len()).max(s_e + 1);
        let avg_norm = energy_curve[s_e..e_e].iter().sum::<f64>() / (e_e - s_e).max(1) as f64;
        let label = if i == 0 {
            "intro"
        } else if i + 1 == boundaries.len() - 1 {
            "outro"
        } else if avg_norm >= 0.72 {
            "main_peak"
        } else if avg_norm <= 0.42 {
            "low_energy"
        } else {
            "transition"
        };
        detected_sections.push(DetectedSection {
            id: format!("sec_{}", i + 1),
            label: label.to_string(),
            start_sec: s,
            end_sec: e,
            confidence: round2((0.45 + avg_norm * 0.35).clamp(0.3, 0.85)),
            avg_energy_db: round2(avg_db),
            source: "detected_dsp".to_string(),
        });
    }

    Ok(AudioAnalysisReport {
        method: "local_dsp_v1".to_string(),
        duration_sec: round2(duration_sec),
        sample_rate: sr,
        estimated_bpm,
        bpm_confidence: round2(bpm_confidence),
        beats_sec,
        estimated_key,
        key_confidence: round2(key_confidence),
        energy_curve,
        energy_hop_sec,
        silence_regions,
        detected_sections,
    })
}

pub fn analyze_audio_structure(path: &Path) -> Result<AudioAnalysisReport, String> {
    let bytes = fs::read(path).map_err(|e| format!("Nelze přečíst audio soubor: {e}"))?;
    analyze_wav_bytes(&bytes)
}

pub fn propose_smart_cuts(analysis: &AudioAnalysisReport, target_sec: i32) -> Vec<SmartCutCandidate> {
    if target_sec <= 0 || analysis.duration_sec + 0.05 < target_sec as f64 {
        return Vec::new();
    }
    let dur = target_sec as f64;
    let max_start = (analysis.duration_sec - dur).max(0.0);
    let mut candidate_starts: Vec<(f64, bool)> = Vec::new();

    if analysis.bpm_confidence >= 0.35 && !analysis.beats_sec.is_empty() {
        for &b in &analysis.beats_sec {
            if b <= max_start + 0.01 {
                candidate_starts.push((b.clamp(0.0, max_start), true));
            }
        }
    }
    if candidate_starts.is_empty() {
        let mut t = 0.0_f64;
        while t <= max_start + 0.01 {
            candidate_starts.push((t.clamp(0.0, max_start), false));
            t += 1.0;
        }
    }
    if candidate_starts.is_empty() {
        candidate_starts.push((0.0, false));
    }

    let hop = analysis.energy_hop_sec.max(0.1);
    let mut scored: Vec<(f64, f64, bool, String)> = Vec::with_capacity(candidate_starts.len());
    for (st, aligned) in candidate_starts {
        let en = st + dur;
        let i0 = ((st / hop).floor() as usize).min(analysis.energy_curve.len().saturating_sub(1));
        let i1 = ((en / hop).ceil() as usize).min(analysis.energy_curve.len()).max(i0 + 1);
        let seg = &analysis.energy_curve[i0..i1];
        let avg_e = seg.iter().sum::<f64>() / seg.len().max(1) as f64;
        let start_e = analysis.energy_curve[i0];
        let end_e = analysis.energy_curve[i1 - 1];

        let mut silence_overlap = 0.0_f64;
        for s in &analysis.silence_regions {
            let ov = (en.min(s.end_sec) - st.max(s.start_sec)).max(0.0);
            silence_overlap += ov;
        }
        let silence_penalty = (silence_overlap / dur).clamp(0.0, 1.0) * 0.4;
        let natural_end_bonus = if end_e < avg_e * 0.85 { 0.12 } else { 0.0 };
        let beat_bonus = if aligned { 0.12 } else { 0.0 };
        let score = (avg_e * 0.65 + start_e * 0.15 + natural_end_bonus + beat_bonus - silence_penalty)
            .clamp(0.0, 1.0);

        let mut reasons = Vec::new();
        if avg_e >= 0.65 {
            reasons.push("high energy");
        } else {
            reasons.push("balanced dynamics");
        }
        if aligned {
            reasons.push("beat-aligned");
        }
        if natural_end_bonus > 0.0 {
            reasons.push("natural ending");
        }
        scored.push((st, score, aligned, reasons.join(", ")));
    }

    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let min_sep = (dur * 0.25).max(3.0);
    let mut picked: Vec<SmartCutCandidate> = Vec::new();
    for (st, sc, aligned, reason) in scored {
        if picked.len() >= 3 {
            break;
        }
        if picked.iter().any(|p| (p.start_sec - st).abs() < min_sep) {
            continue;
        }
        picked.push(SmartCutCandidate {
            rank: picked.len() + 1,
            start_sec: round2(st),
            duration_sec: target_sec,
            score: round2(sc),
            reason,
            beat_aligned: aligned,
            fade_in_sec: 0.15,
            fade_out_sec: 1.0,
        });
    }
    picked
}

pub fn analyze_mastering_advice(path: &Path, target_lufs: f64) -> Result<MasteringAdvice, String> {
    let bytes = fs::read(path).map_err(|e| format!("Nelze přečíst audio soubor: {e}"))?;
    let fp = extract_audio_fingerprint(&bytes)
        .ok_or_else(|| "Mastering analýza vyžaduje 16-bit PCM WAV.".to_string())?;
    let target = target_lufs.clamp(-24.0, -9.0);
    let mut issues = Vec::new();
    let mut rec_vo = false;
    let mut rec_warm = false;

    if fp.estimated_lufs < target - 3.5 {
        issues.push(MasteringIssue {
            code: "too_quiet".to_string(),
            severity: "warn".to_string(),
            explanation_cs: format!(
                "Skladba je tišší ({:.1} LUFS oproti cíli {:.1} LUFS). Doporučujeme normalizaci hlasitosti.",
                fp.estimated_lufs, target
            ),
            explanation_en: format!(
                "Track is quieter ({:.1} LUFS vs {:.1} LUFS target). Loudness normalization recommended.",
                fp.estimated_lufs, target
            ),
        });
    } else if fp.estimated_lufs > target + 2.5 {
        issues.push(MasteringIssue {
            code: "too_loud".to_string(),
            severity: "warn".to_string(),
            explanation_cs: format!(
                "Skladba je hlasitější ({:.1} LUFS oproti cíli {:.1} LUFS). Může být ztlumena na platformách.",
                fp.estimated_lufs, target
            ),
            explanation_en: format!(
                "Track is louder ({:.1} LUFS vs {:.1} LUFS target). Platforms may turn it down.",
                fp.estimated_lufs, target
            ),
        });
    }

    if fp.peak_dbfs >= -0.3 {
        issues.push(MasteringIssue {
            code: "peak_clipping".to_string(),
            severity: "critical".to_string(),
            explanation_cs: format!(
                "Špička dosahuje {:.1} dBFS (blízko ořezu). Doporučený limiter na -1.0 dBFS.",
                fp.peak_dbfs
            ),
            explanation_en: format!(
                "Peak reaches {:.1} dBFS (near clipping). Limiter to -1.0 dBFS recommended.",
                fp.peak_dbfs
            ),
        });
    }

    if fp.mid_ratio > 0.48 {
        rec_vo = true;
        issues.push(MasteringIssue {
            code: "crowded_mids".to_string(),
            severity: "info".to_string(),
            explanation_cs: "Vyšší energie ve středech může soupeřit s mluveným komentářem. Doporučujeme VO pocket EQ.".to_string(),
            explanation_en: "Elevated mid-range energy may compete with voice-over. VO pocket EQ recommended.".to_string(),
        });
    }

    if fp.low_ratio < 0.18 {
        rec_warm = true;
        issues.push(MasteringIssue {
            code: "thin_low_end".to_string(),
            severity: "info".to_string(),
            explanation_cs: "Nízké pásmo je slabší. Jemný low-shelf EQ dodá plnější zvuk.".to_string(),
            explanation_en: "Low end is light. A subtle low-shelf warmth EQ can add fullness.".to_string(),
        });
    }

    Ok(MasteringAdvice {
        current_lufs: round2(fp.estimated_lufs),
        peak_dbfs: round2(fp.peak_dbfs),
        dynamic_range_db: round2(fp.dynamic_range_db),
        low_ratio: round2(fp.low_ratio),
        mid_ratio: round2(fp.mid_ratio),
        high_ratio: round2(fp.high_ratio),
        issues,
        recommended_lufs: round2(target),
        recommended_vo_pocket: rec_vo,
        recommended_warmth_eq: rec_warm,
        recommended_fade_in_sec: 0.1,
        recommended_fade_out_sec: 0.5,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::encode_stereo_f64_to_wav_plain;

    #[test]
    fn local_analysis_detects_bpm_energy_silence_and_sections() {
        let sr = 16_000u32;
        let dur_sec = 10usize;
        let n = sr as usize * dur_sec;
        let mut l = vec![0.0_f64; n];
        // Generate clear 120 BPM clicks (every 0.5 s = 8000 samples) with silence between 8s..9s
        for beat in 0..16 {
            let start = beat * 8_000;
            for i in 0..800 {
                if start + i < n {
                    l[start + i] = ((i as f64) * 0.2).sin() * 0.8 * (1.0 - i as f64 / 800.0);
                }
            }
        }
        let wav = encode_stereo_f64_to_wav_plain(sr, &l, &l);
        let report = analyze_wav_bytes(&wav).unwrap();
        assert_eq!(report.method, "local_dsp_v1");
        assert!((report.duration_sec - 10.0).abs() < 0.05);
        assert!(
            (report.estimated_bpm - 120.0).abs() <= 10.0,
            "Expected ~120 BPM, got {}",
            report.estimated_bpm
        );
        assert!(!report.silence_regions.is_empty());
        assert!(!report.detected_sections.is_empty());
        assert!(report.detected_sections.iter().all(|s| s.source == "detected_dsp"));
    }

    #[test]
    fn smart_cut_returns_up_to_three_distinct_candidates_and_empty_for_short_audio() {
        let analysis = AudioAnalysisReport {
            method: "local_dsp_v1".to_string(),
            duration_sec: 45.0,
            sample_rate: 48_000,
            estimated_bpm: 120.0,
            bpm_confidence: 0.7,
            beats_sec: (0..90).map(|i| i as f64 * 0.5).collect(),
            estimated_key: "A minor".to_string(),
            key_confidence: 0.7,
            energy_curve: (0..90).map(|i| 0.3 + 0.6 * ((i as f64 * 0.15).sin().abs())).collect(),
            energy_hop_sec: 0.5,
            silence_regions: vec![],
            detected_sections: vec![],
        };
        let short_res = propose_smart_cuts(&analysis, 60);
        assert!(short_res.is_empty(), "Must not propose infeasible 60s cut for 45s audio");

        let cuts_15 = propose_smart_cuts(&analysis, 15);
        assert!(!cuts_15.is_empty() && cuts_15.len() <= 3);
        for c in &cuts_15 {
            assert!(c.start_sec + 15.0 <= 45.01);
            assert!(c.beat_aligned);
        }
        if cuts_15.len() >= 2 {
            assert!((cuts_15[0].start_sec - cuts_15[1].start_sec).abs() >= 3.0);
        }
    }

    #[test]
    fn mastering_assistant_detects_quiet_and_clipping_tracks() {
        let dir = std::env::temp_dir().join(format!("ls_mast_adv_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        let n = 48_000usize * 2;
        let quiet: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.04).sin() * 0.02).collect();
        let p_quiet = dir.join("quiet.wav");
        fs::write(&p_quiet, encode_stereo_f64_to_wav_plain(48_000, &quiet, &quiet)).unwrap();
        let adv_q = analyze_mastering_advice(&p_quiet, -14.0).unwrap();
        assert!(adv_q.issues.iter().any(|i| i.code == "too_quiet"));

        let hot: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.04).sin() * 0.99).collect();
        let p_hot = dir.join("hot.wav");
        fs::write(&p_hot, encode_stereo_f64_to_wav_plain(48_000, &hot, &hot)).unwrap();
        let adv_h = analyze_mastering_advice(&p_hot, -16.0).unwrap();
        assert!(adv_h.issues.iter().any(|i| i.code == "peak_clipping"));

        let _ = fs::remove_dir_all(&dir);
    }
}
