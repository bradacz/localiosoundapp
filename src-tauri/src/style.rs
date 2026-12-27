use crate::audio::parse_wav_pcm_stereo_f64;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const KEY_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

// Krumhansl-Schmuckler tonal hierarchy templates
const MAJOR_PROFILE: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR_PROFILE: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStyleDna {
    pub enabled: bool,
    pub genre: String,
    pub subgenre: String,
    pub mood: String,
    pub musical_key: String,
    pub bpm_min: i32,
    pub bpm_max: i32,
    pub instruments: Vec<String>,
    pub negative_elements: Vec<String>,
    pub production_notes: String,
    pub vocal_persona: String,
    pub vocal_language: String,
    pub target_lufs: f64,
    pub anchor_take_ids: Vec<String>,
    pub style_strength: i32,
}

impl Default for SessionStyleDna {
    fn default() -> Self {
        Self {
            enabled: false,
            genre: "cinematic".to_string(),
            subgenre: String::new(),
            mood: "warm".to_string(),
            musical_key: "A minor".to_string(),
            bpm_min: 92,
            bpm_max: 118,
            instruments: Vec::new(),
            negative_elements: Vec::new(),
            production_notes: String::new(),
            vocal_persona: "instrumental".to_string(),
            vocal_language: "en".to_string(),
            target_lufs: -16.0,
            anchor_take_ids: Vec::new(),
            style_strength: 75,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioStyleFingerprint {
    pub estimated_key: String,
    pub estimated_lufs: f64,
    pub peak_dbfs: f64,
    pub dynamic_range_db: f64,
    pub low_ratio: f64,
    pub mid_ratio: f64,
    pub high_ratio: f64,
    pub spectral_brightness_hz: f64,
    #[serde(default)]
    pub key_confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleMatchReport {
    pub score_pct: i32,
    pub status: String, // "locked" | "drift" | "mismatch"
    pub estimated_key: String,
    pub target_key: String,
    pub bpm_delta: i32,
    pub loudness_delta: f64,
    pub brightness_delta: f64,
    pub warnings: Vec<String>,
}

/// Parse a key string like "A minor", "F# major", "Bb minor" into (pitch_class 0..11, is_minor).
pub fn parse_musical_key(key: &str) -> (usize, bool) {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return (9, true); // A minor default
    }
    let lower = trimmed.to_ascii_lowercase();
    let is_minor = lower.contains("min") || lower.ends_with(" m") || (lower.len() <= 3 && lower.ends_with('m') && !lower.contains("maj"));
    let first_tok = lower.split_whitespace().next().unwrap_or("a");
    let root_tok = first_tok
        .trim_end_matches("minor")
        .trim_end_matches("major")
        .trim_end_matches('m');
    let pc = match root_tok {
        "c" => 0,
        "c#" | "db" => 1,
        "d" => 2,
        "d#" | "eb" => 3,
        "e" | "fb" => 4,
        "f" | "e#" => 5,
        "f#" | "gb" => 6,
        "g" => 7,
        "g#" | "ab" => 8,
        "a" => 9,
        "a#" | "bb" => 10,
        "b" | "cb" => 11,
        _ => 9,
    };
    (pc, is_minor)
}

pub fn key_root_freq_hz(key: &str) -> (f64, bool) {
    let (pc, is_minor) = parse_musical_key(key);
    // Reference around C3 (130.81 Hz) to B3 (246.94 Hz) for warm musical pads/bass
    let semitones_from_c3 = if pc >= 9 { pc as f64 - 12.0 } else { pc as f64 };
    let freq = 261.6256 * 2.0_f64.powf((semitones_from_c3 - 3.0) / 12.0);
    // Keep comfortably inside 146–277 Hz
    let adjusted = if freq < 145.0 { freq * 2.0 } else if freq > 280.0 { freq * 0.5 } else { freq };
    (adjusted, is_minor)
}

fn goertzel_power(samples: &[f64], sample_rate: f64, target_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 || target_hz <= 0.0 || target_hz >= sample_rate * 0.49 {
        return 0.0;
    }
    let omega = 2.0 * PI * target_hz / sample_rate;
    let coeff = 2.0 * omega.cos();
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    for &x in samples {
        let s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0)
}

fn pearson_corr(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let mean_a = a.iter().sum::<f64>() / 12.0;
    let mean_b = b.iter().sum::<f64>() / 12.0;
    let mut num = 0.0;
    let mut da2 = 0.0;
    let mut db2 = 0.0;
    for i in 0..12 {
        let da = a[i] - mean_a;
        let db = b[i] - mean_b;
        num += da * db;
        da2 += da * da;
        db2 += db * db;
    }
    let denom = (da2 * db2).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        num / denom
    }
}

pub fn extract_audio_fingerprint(wav_bytes: &[u8]) -> Option<AudioStyleFingerprint> {
    let (sample_rate, left, right) = parse_wav_pcm_stereo_f64(wav_bytes)?;
    let total = left.len();
    if total < 256 {
        return None;
    }

    // Downsample to mono slice (up to ~12 seconds centered) for fast Goertzel chroma
    let mono_full: Vec<f64> = left
        .iter()
        .zip(right.iter())
        .map(|(l, r)| 0.5 * (l + r))
        .collect();

    // Spectral bands using simple 1-pole filters at 250 Hz and 2500 Hz
    let sr = sample_rate as f64;
    let a_low = (-2.0 * PI * 250.0 / sr).exp();
    let a_mid = (-2.0 * PI * 2500.0 / sr).exp();
    let mut lp_low = 0.0;
    let mut lp_mid = 0.0;
    let mut e_low = 0.0;
    let mut e_mid = 0.0;
    let mut e_high = 0.0;
    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;

    // Track per-window RMS for dynamic range
    let win = (sample_rate as usize / 2).max(128);
    let mut win_rms = Vec::new();
    let mut w_sq = 0.0;
    let mut w_cnt = 0usize;

    let step = (total / 120_000).max(1);
    let mut sampled = 0usize;
    let mut i = 0usize;
    while i < total {
        let x = mono_full[i];
        let l = left[i];
        let r = right[i];
        let ax = l.abs().max(r.abs());
        if ax > peak_abs {
            peak_abs = ax;
        }
        let stereo_pow = l * l + r * r;
        sum_sq += stereo_pow;
        w_sq += stereo_pow;
        w_cnt += 1;
        if w_cnt >= win / step {
            win_rms.push((w_sq / w_cnt as f64).sqrt());
            w_sq = 0.0;
            w_cnt = 0;
        }

        // Approximate filter scaled by step
        let eff_sr = sr / step as f64;
        let al = if step == 1 { a_low } else { (-2.0 * PI * 250.0 / eff_sr.max(500.0)).exp() };
        let am = if step == 1 { a_mid } else { (-2.0 * PI * 2500.0 / eff_sr.max(6000.0)).exp() };
        lp_low = al * lp_low + (1.0 - al) * x;
        lp_mid = am * lp_mid + (1.0 - am) * x;
        let low = lp_low;
        let mid = lp_mid - lp_low;
        let high = x - lp_mid;
        e_low += low * low;
        e_mid += mid * mid;
        e_high += high * high;

        sampled += 1;
        i += step;
    }

    let mean_sq = if sampled > 0 { sum_sq / sampled as f64 } else { 0.0 };
    let estimated_lufs = if mean_sq > 1e-12 { (10.0 * mean_sq.log10() - 0.691).max(-70.0) } else { -70.0 };
    let peak_dbfs = if peak_abs > 1e-6 { 20.0 * peak_abs.log10() } else { -96.0 };

    let dynamic_range_db = if win_rms.len() >= 2 {
        let mut sorted = win_rms;
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p95 = sorted[(sorted.len() * 95 / 100).min(sorted.len() - 1)].max(1e-5);
        let p15 = sorted[(sorted.len() * 15 / 100).min(sorted.len() - 1)].max(1e-5);
        (20.0 * (p95 / p15).log10()).clamp(0.0, 40.0)
    } else {
        6.0
    };

    let e_total = (e_low + e_mid + e_high).max(1e-12);
    let low_ratio = e_low / e_total;
    let mid_ratio = e_mid / e_total;
    let high_ratio = e_high / e_total;
    let spectral_brightness_hz = (low_ratio * 140.0 + mid_ratio * 1100.0 + high_ratio * 4800.0).round();

    // Downsample to ~8 kHz for crisp Goertzel chroma across octaves 3..5
    let dec = (sample_rate / 8000).max(1) as usize;
    let eff_sr = sample_rate as f64 / dec as f64;
    let max_chroma_samples = (eff_sr * 10.0) as usize;
    let start_idx = total / 6;
    let mut chroma_pcm = Vec::with_capacity(max_chroma_samples);
    let mut idx = start_idx;
    while idx < total && chroma_pcm.len() < max_chroma_samples {
        let mut sum = 0.0;
        let mut cnt = 0usize;
        for k in 0..dec {
            if idx + k < total {
                sum += mono_full[idx + k];
                cnt += 1;
            }
        }
        if cnt > 0 {
            let win_pos = chroma_pcm.len() as f64 / max_chroma_samples.max(1) as f64;
            let hann = 0.5 - 0.5 * (2.0 * PI * win_pos).cos();
            chroma_pcm.push((sum / cnt as f64) * hann);
        }
        idx += dec;
    }

    let mut chroma = [0.0_f64; 12];
    for (pc, slot) in chroma.iter_mut().enumerate() {
        let mut power = 0.0;
        for octave in [3, 4, 5] {
            let midi = (octave + 1) * 12 + pc as i32;
            let hz = 440.0 * 2.0_f64.powf((midi as f64 - 69.0) / 12.0);
            power += goertzel_power(&chroma_pcm, eff_sr, hz).sqrt();
        }
        *slot = power;
    }

    let mut best_corr = f64::NEG_INFINITY;
    let mut second_best_corr = f64::NEG_INFINITY;
    let mut best_pc = 9usize;
    let mut best_minor = true;
    for root in 0..12 {
        let mut rotated = [0.0_f64; 12];
        for i in 0..12 {
            rotated[i] = chroma[(i + root) % 12];
        }
        for (c, is_min) in [
            (pearson_corr(&rotated, &MAJOR_PROFILE), false),
            (pearson_corr(&rotated, &MINOR_PROFILE), true),
        ] {
            if c > best_corr {
                second_best_corr = best_corr;
                best_corr = c;
                best_pc = root;
                best_minor = is_min;
            } else if c > second_best_corr {
                second_best_corr = c;
            }
        }
    }

    let chroma_energy: f64 = chroma.iter().sum();
    let key_confidence = if chroma_energy <= 1e-6 || !best_corr.is_finite() || best_corr <= 0.0 {
        0.0
    } else {
        let margin = if second_best_corr.is_finite() {
            (best_corr - second_best_corr).max(0.0)
        } else {
            0.0
        };
        let score = (best_corr * 0.65 + (margin * 2.5).min(0.35)).clamp(0.0, 0.99);
        (score * 100.0).round() / 100.0
    };

    let estimated_key = format!("{} {}", KEY_NAMES[best_pc], if best_minor { "minor" } else { "major" });

    Some(AudioStyleFingerprint {
        estimated_key,
        estimated_lufs: (estimated_lufs * 10.0).round() / 10.0,
        peak_dbfs: (peak_dbfs * 10.0).round() / 10.0,
        dynamic_range_db: (dynamic_range_db * 10.0).round() / 10.0,
        low_ratio: (low_ratio * 1000.0).round() / 1000.0,
        mid_ratio: (mid_ratio * 1000.0).round() / 1000.0,
        high_ratio: (high_ratio * 1000.0).round() / 1000.0,
        spectral_brightness_hz,
        key_confidence,
    })
}

fn key_compatibility_penalty(estimated: &str, target: &str) -> (i32, Option<String>) {
    let (epc, emin) = parse_musical_key(estimated);
    let (tpc, tmin) = parse_musical_key(target);
    if epc == tpc && emin == tmin {
        return (0, None);
    }
    // Relative major/minor (e.g., A minor <-> C major)
    if (emin && !tmin && (epc + 3) % 12 == tpc) || (!emin && tmin && (tpc + 3) % 12 == epc) {
        return (4, None);
    }
    // Parallel major/minor or fifth neighbor
    if epc == tpc || (epc + 7) % 12 == tpc || (tpc + 7) % 12 == epc {
        return (10, Some(format!("Tónina {estimated} mírně odbočuje od {target}.")));
    }
    (22, Some(format!("Tónina {estimated} se liší od cílové {target}.")))
}

pub fn compute_style_drift(
    take_fp: &AudioStyleFingerprint,
    take_bpm: i32,
    anchor_fp: Option<&AudioStyleFingerprint>,
    dna: &SessionStyleDna,
) -> StyleMatchReport {
    let mut score = 100i32;
    let mut warnings = Vec::new();

    // 1. BPM alignment
    let bpm_delta = if take_bpm < dna.bpm_min {
        dna.bpm_min - take_bpm
    } else if take_bpm > dna.bpm_max {
        take_bpm - dna.bpm_max
    } else {
        0
    };
    if bpm_delta > 0 {
        let pen = (bpm_delta * 2).min(30);
        score -= pen;
        warnings.push(format!(
            "BPM {take_bpm} je mimo rozsah projektu ({}–{} BPM).",
            dna.bpm_min, dna.bpm_max
        ));
    }

    // 2. Key alignment (prefer DNA target key, else anchor estimated key)
    let target_key = if !dna.musical_key.trim().is_empty() {
        dna.musical_key.clone()
    } else {
        anchor_fp.map(|a| a.estimated_key.clone()).unwrap_or_else(|| take_fp.estimated_key.clone())
    };
    let (key_pen, key_warn) = key_compatibility_penalty(&take_fp.estimated_key, &target_key);
    score -= key_pen;
    if let Some(w) = key_warn {
        warnings.push(w);
    }

    // 3. Loudness delta against target LUFS (or anchor)
    let ref_lufs = anchor_fp.map(|a| a.estimated_lufs).unwrap_or(dna.target_lufs);
    let loudness_delta = ((take_fp.estimated_lufs - ref_lufs) * 10.0).round() / 10.0;
    if loudness_delta.abs() > 3.0 {
        score -= ((loudness_delta.abs() - 2.0) * 3.0).round().min(18.0) as i32;
        warnings.push(format!(
            "Hlasitost se liší o {loudness_delta:+.1} LUFS oproti projektu."
        ));
    }

    // 4. Spectral brightness delta vs anchor
    let brightness_delta = if let Some(anchor) = anchor_fp {
        let diff = (take_fp.spectral_brightness_hz - anchor.spectral_brightness_hz).round();
        if diff.abs() > 450.0 {
            score -= ((diff.abs() - 400.0) / 80.0).round().min(20.0) as i32;
            warnings.push(if diff > 0.0 {
                format!("Zvuk je jasnější / ostřejší (+{diff:.0} Hz) než kotva projektu.")
            } else {
                format!("Zvuk je tmavší ({diff:.0} Hz) než kotva projektu.")
            });
        }
        diff
    } else {
        0.0
    };

    score = score.clamp(12, 100);
    let status = if score >= 82 {
        "locked"
    } else if score >= 60 {
        "drift"
    } else {
        "mismatch"
    }
    .to_string();

    StyleMatchReport {
        score_pct: score,
        status,
        estimated_key: take_fp.estimated_key.clone(),
        target_key,
        bpm_delta,
        loudness_delta,
        brightness_delta,
        warnings,
    }
}

pub fn compose_styled_prompt(
    base_prompt: &str,
    dna: Option<&SessionStyleDna>,
    role_hint: Option<&str>,
    sections_prompt: Option<&str>,
    explicit_negative: Option<&str>,
) -> (String, Option<String>) {
    let mut parts = Vec::new();
    let trimmed = base_prompt.trim();
    if !trimmed.is_empty() {
        parts.push(trimmed.to_string());
    }

    if let Some(role) = role_hint.map(|r| r.trim()).filter(|r| !r.is_empty() && *r != "main") {
        let role_desc = match role {
            "underscore" => "calm sparse underscore bed leaving wide midrange pocket for voiceover speech",
            "tension" => "rising rhythmic tension and suspense build with restrained melody",
            "outro" => "gentle resolving outro motif landing on a decisive final tonic chord",
            "bumper" => "short punchy branded bumper sting with immediate hook and clean tail",
            "sting" => "crisp dramatic transition sting, quick attack, clean decay",
            _ => role,
        };
        parts.push(format!("Arrangement role: {role_desc}"));
    }

    if let Some(sec) = sections_prompt.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        parts.push(format!("Song structure: {sec}"));
    }

    let mut negatives = Vec::new();
    if let Some(en) = explicit_negative.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        negatives.push(en.to_string());
    }

    if let Some(d) = dna.filter(|d| d.enabled) {
        let mut style_bits = Vec::new();
        if !d.genre.trim().is_empty() {
            style_bits.push(d.genre.trim().to_string());
        }
        if !d.subgenre.trim().is_empty() {
            style_bits.push(d.subgenre.trim().to_string());
        }
        if !d.musical_key.trim().is_empty() {
            style_bits.push(format!("in {}", d.musical_key.trim()));
        }
        style_bits.push(format!("{}–{} BPM range", d.bpm_min, d.bpm_max));
        if !d.instruments.is_empty() {
            style_bits.push(format!("instrumentation: {}", d.instruments.join(", ")));
        }
        if !d.production_notes.trim().is_empty() {
            style_bits.push(d.production_notes.trim().to_string());
        }
        if !style_bits.is_empty() {
            parts.push(format!("Project Style Lock (strength {}%): {}", d.style_strength, style_bits.join(", ")));
        }
        if !d.negative_elements.is_empty() {
            negatives.push(d.negative_elements.join(", "));
        }
    }

    let neg = if negatives.is_empty() {
        None
    } else {
        Some(negatives.join(", "))
    };
    (parts.join(". "), neg)
}

pub fn format_dna_for_copilot(dna: &SessionStyleDna, anchor_titles: &[String]) -> String {
    let mut lines = vec![
        format!("Genre: {} {}", dna.genre, dna.subgenre),
        format!("Mood: {}", dna.mood),
        format!("Key: {}", dna.musical_key),
        format!("BPM Range: {}-{}", dna.bpm_min, dna.bpm_max),
        format!("Target Loudness: {:.1} LUFS", dna.target_lufs),
        format!("Style Lock Strength: {}%", dna.style_strength),
    ];
    if !dna.instruments.is_empty() {
        lines.push(format!("Required Instruments: {}", dna.instruments.join(", ")));
    }
    if !dna.negative_elements.is_empty() {
        lines.push(format!("Forbidden Elements (NEVER include): {}", dna.negative_elements.join(", ")));
    }
    if !dna.production_notes.trim().is_empty() {
        lines.push(format!("Production Character: {}", dna.production_notes.trim()));
    }
    if !anchor_titles.is_empty() {
        lines.push(format!("Reference Anchor Tracks: {}", anchor_titles.join(" | ")));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{synthesize_demo_wav_styled, AudioProvenance, SynthStyleParams};

    #[test]
    fn parses_keys_and_composes_styled_prompt() {
        assert_eq!(parse_musical_key("A minor"), (9, true));
        assert_eq!(parse_musical_key("C major"), (0, false));
        assert_eq!(parse_musical_key("F# minor"), (6, true));
        assert_eq!(parse_musical_key("Bb major"), (10, false));

        let dna = SessionStyleDna {
            enabled: true,
            subgenre: "noir chamber".into(),
            instruments: vec!["felt piano".into(), "muted cello".into()],
            negative_elements: vec!["dubstep".into(), "trap hi-hats".into()],
            production_notes: "warm tape saturation".into(),
            ..Default::default()
        };

        let (prompt, neg) = compose_styled_prompt(
            "tense scene at the harbor",
            Some(&dna),
            Some("tension"),
            Some("Intro 0-5s -> Build 5-20s -> Outro 20-30s"),
            None,
        );
        assert!(prompt.contains("tense scene at the harbor"));
        assert!(prompt.contains("felt piano"));
        assert!(prompt.contains("A minor"));
        assert!(prompt.contains("Song structure:"));
        assert_eq!(neg.as_deref(), Some("dubstep, trap hi-hats"));
    }

    #[test]
    fn fingerprint_and_drift_score_reward_matching_tracks() {
        let anchor_wav = synthesize_demo_wav_styled(
            &SynthStyleParams {
                prompt: "warm noir piano",
                bpm: 100,
                seed: 42,
                musical_key: Some("A minor"),
                energy_level: 3,
                role_hint: Some("main"),
                outro_resolve: false,
            },
            8,
            &AudioProvenance { model_revision: "ace-step", job_id: "job_anchor" },
        );
        let matching_wav = synthesize_demo_wav_styled(
            &SynthStyleParams {
                prompt: "soft underscore",
                bpm: 102,
                seed: 99,
                musical_key: Some("A minor"),
                energy_level: 2,
                role_hint: Some("underscore"),
                outro_resolve: false,
            },
            8,
            &AudioProvenance { model_revision: "ace-step", job_id: "job_match" },
        );
        let mismatch_wav = synthesize_demo_wav_styled(
            &SynthStyleParams {
                prompt: "fast upbeat edm",
                bpm: 150,
                seed: 7,
                musical_key: Some("F# major"),
                energy_level: 5,
                role_hint: Some("main"),
                outro_resolve: false,
            },
            8,
            &AudioProvenance { model_revision: "ace-step", job_id: "job_miss" },
        );

        let anchor_fp = extract_audio_fingerprint(&anchor_wav).expect("anchor fp");
        let match_fp = extract_audio_fingerprint(&matching_wav).expect("match fp");
        let miss_fp = extract_audio_fingerprint(&mismatch_wav).expect("miss fp");

        let dna = SessionStyleDna {
            enabled: true,
            musical_key: "A minor".into(),
            bpm_min: 95,
            bpm_max: 108,
            ..Default::default()
        };

        let good = compute_style_drift(&match_fp, 102, Some(&anchor_fp), &dna);
        let bad = compute_style_drift(&miss_fp, 150, Some(&anchor_fp), &dna);
        assert!(good.score_pct >= 75, "expected good match score, got {good:?}");
        assert!(bad.score_pct < good.score_pct, "expected bad ({bad:?}) < good ({good:?})");
        assert!(!bad.warnings.is_empty());
    }
}
