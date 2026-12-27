use crate::audio::{
    extend_wav_native, inpaint_wav_native, make_seamless_loop_wav, sniff_audio_format,
    synthesize_demo_wav_styled, AudioProvenance, SynthStyleParams,
};
use crate::db::ProviderConfigRecord;
use crate::providers::custom_http::{execute_custom_http, fetch_custom_http_balance, test_custom_http, CustomHttpConfig};
use crate::providers::security::{validate_path_segment, validate_provider_url, validate_same_origin_url};
use crate::providers::types::{
    is_vertex_lyria, provider_sends_reference_audio, ConnectionTestResult, GenerateTrackOutput,
    GenerateTrackRequest, ProviderCreditsInfo, ProviderKind,
};
use crate::secrets::redact_secrets;
use base64::Engine;
use chrono::Utc;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio_tungstenite::connect_async;
use uuid::Uuid;

pub async fn test_provider_connection(
    http: &reqwest::Client,
    provider: &ProviderConfigRecord,
    secret: Option<&str>,
) -> ConnectionTestResult {
    let start = Instant::now();
    match provider.kind {
        ProviderKind::LocaliosoundCloud => {
            let base = provider.base_url.as_deref().unwrap_or("https://localiosound.com");
            let url = format!("{}/api/v1/health", base.trim_end_matches('/'));
            match http.get(&url).timeout(Duration::from_secs(10)).send().await {
                Ok(resp) => ConnectionTestResult {
                    ok: resp.status().is_success(),
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(resp.status().as_u16()),
                    message: format!("LocalioSound Cloud HTTP {}", resp.status().as_u16()),
                },
                Err(e) => ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: format!("Nelze kontaktovat cloud: {e}"),
                },
            }
        }
        ProviderKind::RunpodServerless => {
            let endpoint = match provider.endpoint_id.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(id) => id,
                None => {
                    return ConnectionTestResult {
                        ok: false,
                        latency_ms: 0,
                        status_code: None,
                        message: "Chybí RunPod Endpoint ID.".into(),
                    }
                }
            };
            let Some(key) = secret.filter(|s| !s.trim().is_empty()) else {
                return ConnectionTestResult {
                    ok: false,
                    latency_ms: 0,
                    status_code: None,
                    message: "Chybí RunPod API klíč v OS Keychainu.".into(),
                };
            };
            let url = format!("https://api.runpod.ai/v2/{endpoint}/health");
            match http.get(url).bearer_auth(key).timeout(Duration::from_secs(10)).send().await {
                Ok(resp) => ConnectionTestResult {
                    ok: resp.status().is_success(),
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(resp.status().as_u16()),
                    message: format!("RunPod HTTP {}", resp.status().as_u16()),
                },
                Err(e) => ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: format!("RunPod nedostupný: {}", redact_secrets(&e.to_string(), &[key])),
                },
            }
        }
        ProviderKind::LocalAcestep => {
            let base = provider.base_url.as_deref().unwrap_or("http://127.0.0.1:8000");
            let url = match validate_provider_url(&format!("{}/health", base.trim_end_matches('/')), true, provider.allowed_host.as_deref()) {
                Ok(u) => u,
                Err(e) => {
                    return ConnectionTestResult {
                        ok: false,
                        latency_ms: 0,
                        status_code: None,
                        message: e,
                    }
                }
            };
            match http.get(url).timeout(Duration::from_secs(5)).send().await {
                Ok(resp) => ConnectionTestResult {
                    ok: resp.status().is_success(),
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(resp.status().as_u16()),
                    message: format!("Lokální ACE-Step HTTP {}", resp.status().as_u16()),
                },
                Err(e) => ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: format!("Lokální server neběží ({e}). Můžete použít offline demo režim."),
                },
            }
        }
        ProviderKind::ComfyuiLocal => {
            let base = provider.base_url.as_deref().unwrap_or("http://127.0.0.1:8188");
            let url = match validate_provider_url(&format!("{}/system_stats", base.trim_end_matches('/')), true, provider.allowed_host.as_deref()) {
                Ok(u) => u,
                Err(e) => {
                    return ConnectionTestResult {
                        ok: false,
                        latency_ms: 0,
                        status_code: None,
                        message: e,
                    }
                }
            };
            match http.get(url).timeout(Duration::from_secs(5)).send().await {
                Ok(resp) => ConnectionTestResult {
                    ok: resp.status().is_success(),
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(resp.status().as_u16()),
                    message: format!("ComfyUI HTTP {}", resp.status().as_u16()),
                },
                Err(e) => ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: format!("ComfyUI nedostupný: {e}"),
                },
            }
        }
        ProviderKind::LocalCli => {
            let bin = provider.base_url.as_deref().unwrap_or("").trim();
            if bin.is_empty() {
                return ConnectionTestResult {
                    ok: false,
                    latency_ms: 0,
                    status_code: None,
                    message: "Specify the path to an executable script or binary.".into(),
                };
            }
            let path = std::path::Path::new(bin);
            if !path.is_file() {
                return ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: "Specified file does not exist or is not a regular file.".into(),
                };
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(path).map(|m| m.permissions().mode()).unwrap_or(0);
                if mode & 0o111 == 0 {
                    return ConnectionTestResult {
                        ok: false,
                        latency_ms: start.elapsed().as_millis(),
                        status_code: None,
                        message: "File exists but is not executable (run chmod +x).".into(),
                    };
                }
            }
            ConnectionTestResult {
                ok: true,
                latency_ms: start.elapsed().as_millis(),
                status_code: None,
                message: "Executable found and ready.".into(),
            }
        }
        ProviderKind::CustomHttp | ProviderKind::SunoGateway => {
            let cfg: CustomHttpConfig = serde_json::from_str(&provider.config_json).unwrap_or_default();
            test_custom_http(
                http,
                provider.base_url.as_deref(),
                &cfg,
                secret,
                provider.allowed_host.as_deref(),
            )
            .await
        }
        ProviderKind::ElevenlabsMusic => {
            let Some(key) = secret.filter(|s| !s.trim().is_empty()) else {
                return ConnectionTestResult {
                    ok: false,
                    latency_ms: 0,
                    status_code: None,
                    message: "Missing ElevenLabs API key in OS Keychain.".into(),
                };
            };
            match http
                .get("https://api.elevenlabs.io/v1/user/subscription")
                .header("xi-api-key", key)
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) => ConnectionTestResult {
                    ok: resp.status().is_success(),
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(resp.status().as_u16()),
                    message: format!("ElevenLabs account HTTP {}", resp.status().as_u16()),
                },
                Err(e) => ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: format!("ElevenLabs unreachable: {}", redact_secrets(&e.to_string(), &[key])),
                },
            }
        }
        ProviderKind::Replicate => {
            let Some(key) = secret.filter(|s| !s.trim().is_empty()) else {
                return ConnectionTestResult {
                    ok: false,
                    latency_ms: 0,
                    status_code: None,
                    message: "Missing Replicate API key in OS Keychain.".into(),
                };
            };
            match http
                .get("https://api.replicate.com/v1/account")
                .bearer_auth(key)
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) => ConnectionTestResult {
                    ok: resp.status().is_success(),
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(resp.status().as_u16()),
                    message: format!("Replicate account HTTP {}", resp.status().as_u16()),
                },
                Err(e) => ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: format!("Replicate unreachable: {}", redact_secrets(&e.to_string(), &[key])),
                },
            }
        }
        ProviderKind::GoogleLyria => {
            let Some(key) = secret.map(str::trim).filter(|s| !s.is_empty()) else {
                return ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: "Missing Gemini API key / Vertex OAuth token in OS Keychain.".into(),
                };
            };
            if is_vertex_lyria(provider.model_id.as_deref(), provider.base_url.as_deref()) {
                return ConnectionTestResult {
                    ok: true,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: "Vertex OAuth token stored in OS Keychain (live API check not available — verify by running a test generation).".into(),
                };
            }
            let (gen_url, safe_model) = match build_gemini_lyria_endpoint(
                provider.base_url.as_deref(),
                provider.model_id.as_deref(),
            ) {
                Ok(pair) => pair,
                Err(e) => {
                    return ConnectionTestResult {
                        ok: false,
                        latency_ms: start.elapsed().as_millis(),
                        status_code: None,
                        message: e,
                    };
                }
            };
            let check_url = gen_url
                .strip_suffix(":generateContent")
                .unwrap_or(&gen_url)
                .to_string();
            let valid = match validate_provider_url(&check_url, false, provider.allowed_host.as_deref()) {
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
            match http
                .get(valid)
                .header("x-goog-api-key", key)
                .timeout(Duration::from_secs(15))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => ConnectionTestResult {
                    ok: true,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(resp.status().as_u16()),
                    message: format!("Google Lyria ({safe_model}) ready (HTTP {})", resp.status().as_u16()),
                },
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let err_msg = format_http_error(&format!("Google Lyria ({safe_model})"), resp, &[key]).await;
                    ConnectionTestResult {
                        ok: false,
                        latency_ms: start.elapsed().as_millis(),
                        status_code: Some(status),
                        message: err_msg,
                    }
                }
                Err(e) => ConnectionTestResult {
                    ok: false,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: None,
                    message: format!("Google Lyria unreachable: {}", redact_secrets(&e.to_string(), &[key])),
                },
            }
        }
        ProviderKind::FalAi => {
            let has_key = secret.map(|s| !s.trim().is_empty()).unwrap_or(false);
            ConnectionTestResult {
                ok: has_key,
                latency_ms: start.elapsed().as_millis(),
                status_code: None,
                message: if has_key {
                    "Key stored in OS Keychain (live API check not available — verify by running a test generation).".into()
                } else {
                    "Missing API key / token in OS Keychain.".into()
                },
            }
        }
    }
}

fn extract_error_detail(body: &str, secrets: &[&str]) -> String {
    let raw = if let Ok(v) = serde_json::from_str::<Value>(body) {
        v.get("message")
            .or_else(|| v.get("error"))
            .or_else(|| v.get("detail"))
            .map(|x| {
                if let Some(s) = x.as_str() {
                    s.to_string()
                } else {
                    x.to_string()
                }
            })
            .unwrap_or_default()
    } else {
        body.trim().to_string()
    };
    let redacted = redact_secrets(&raw, secrets);
    let compact: String = redacted.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() > 240 {
        let truncated: String = compact.chars().take(240).collect();
        format!("{truncated}…")
    } else {
        compact
    }
}

async fn format_http_error(label: &str, resp: reqwest::Response, secrets: &[&str]) -> String {
    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    let detail = extract_error_detail(&body, secrets);
    if detail.is_empty() {
        format!("{label} HTTP {status}")
    } else {
        format!("{label} HTTP {status}: {detail}")
    }
}

fn read_audio_b64_opt(path: Option<&str>) -> Option<String> {
    let p = path?.trim();
    if p.is_empty() {
        return None;
    }
    let meta = std::fs::metadata(p).ok()?;
    if meta.len() > 12 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(p).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(bytes))
}

fn read_audio_inline_part(path: Option<&str>) -> Option<(String, String)> {
    let p = path?.trim();
    if p.is_empty() {
        return None;
    }
    let meta = std::fs::metadata(p).ok()?;
    if meta.len() > 15 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(p).ok()?;
    let ext_hint = std::path::Path::new(p)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    let fmt = sniff_audio_format(&bytes).or(ext_hint.as_deref()).unwrap_or("wav");
    let mime = match fmt {
        "mp3" | "mpeg" => "audio/mpeg",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "m4a" | "aac" => "audio/mp4",
        _ => "audio/wav",
    };
    Some((
        mime.to_string(),
        base64::engine::general_purpose::STANDARD.encode(bytes),
    ))
}

pub fn build_gemini_lyria_endpoint(
    base_url: Option<&str>,
    model_id: Option<&str>,
) -> Result<(String, String), String> {
    let raw_base = base_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("https://generativelanguage.googleapis.com")
        .trim_end_matches('/');
    let clean_base = raw_base
        .strip_suffix("/v1beta")
        .or_else(|| raw_base.strip_suffix("/v1"))
        .unwrap_or(raw_base)
        .trim_end_matches('/');
    let raw_model = model_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("lyria-4");
    let raw_model = raw_model.strip_prefix("models/").unwrap_or(raw_model);
    let safe_model = validate_path_segment(raw_model, "Google Lyria model", false)?;
    Ok((
        format!("{clean_base}/v1beta/models/{safe_model}:generateContent"),
        safe_model.to_string(),
    ))
}

pub fn build_gemini_lyria_payload(
    req: &GenerateTrackRequest,
    model_id: &str,
    ref_audio: Option<(&str, &str)>,
) -> Value {
    let mut prompt = req.prompt.trim().to_string();
    let model_lower = model_id.trim().to_ascii_lowercase();

    if !model_lower.contains("clip") {
        prompt.push_str(&format!(
            "\nTarget duration: approximately {} seconds.",
            req.duration_sec
        ));
    }

    let lower = prompt.to_ascii_lowercase();
    if req.bpm > 0 && !lower.contains("bpm") {
        prompt.push_str(&format!("\nTempo: {} BPM.", req.bpm));
    }
    if let Some(k) = req.musical_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if !lower.contains(&k.to_ascii_lowercase()) {
            prompt.push_str(&format!("\nKey: {k}."));
        }
    }

    if req.voice == "instrumental" {
        prompt.push_str("\nInstrumental only, no vocals or lyrics.");
    } else {
        prompt.push_str(&format!(
            "\nVocals: {} ({}).",
            req.voice, req.vocal_language
        ));
        if let Some(lyr) = req.lyrics.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            prompt.push_str(&format!("\nLyrics:\n{lyr}"));
        }
    }

    if let Some(neg) = req
        .negative_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        prompt.push_str(&format!("\nAvoid: {neg}."));
    }

    let mut parts = vec![json!({ "text": prompt })];
    if let Some((mime, b64)) = ref_audio {
        let pct = (req.style_strength.unwrap_or(0.65) * 100.0)
            .round()
            .clamp(10.0, 100.0) as i32;
        if let Some(text_obj) = parts[0].as_object_mut() {
            if let Some(t) = text_obj.get("text").and_then(|v| v.as_str()).map(String::from) {
                text_obj.insert(
                    "text".into(),
                    json!(format!(
                        "{t}\nUse the attached reference audio to guide style, instrumentation, and production feel (similarity target: {pct}%)."
                    )),
                );
            }
        }
        parts.push(json!({
            "inlineData": {
                "mimeType": mime,
                "data": b64,
            }
        }));
    }

    json!({
        "contents": [{
            "role": "user",
            "parts": parts,
        }],
        "generationConfig": {
            "responseModalities": ["AUDIO", "TEXT"],
        }
    })
}

fn format_from_mime(mime: &str) -> &'static str {
    let m = mime.to_ascii_lowercase();
    if m.contains("wav") {
        "wav"
    } else if m.contains("flac") {
        "flac"
    } else if m.contains("ogg") || m.contains("opus") {
        "ogg"
    } else {
        "mp3"
    }
}

pub fn parse_gemini_lyria_response(rj: &Value) -> Result<(Vec<u8>, String), String> {
    let mut text_notes: Vec<String> = Vec::new();
    let mut fallback_audio: Option<(Vec<u8>, String)> = None;

    if let Some(parts) = rj
        .pointer("/candidates/0/content/parts")
        .and_then(|v| v.as_array())
    {
        for part in parts {
            if let Some(t) = part.get("text").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                text_notes.push(t.to_string());
            }
            let inline = part.get("inlineData").or_else(|| part.get("inline_data"));
            if let Some(obj) = inline {
                if let Some(raw_b64) = obj.get("data").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    let mime = obj
                        .get("mimeType")
                        .or_else(|| obj.get("mime_type"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let clean_b64 = raw_b64.split(',').next_back().unwrap_or(raw_b64);
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(clean_b64) {
                        let sniffed = sniff_audio_format(&bytes);
                        if mime.to_ascii_lowercase().starts_with("audio/") || sniffed.is_some() {
                            let fmt = sniffed.unwrap_or_else(|| format_from_mime(mime)).to_string();
                            return Ok((bytes, fmt));
                        }
                        if fallback_audio.is_none() {
                            fallback_audio = Some((bytes, format_from_mime(mime).to_string()));
                        }
                    }
                }
            }
        }
    }

    if let Some(outputs) = rj.get("outputs").and_then(|v| v.as_array()) {
        for out in outputs {
            if out.get("type").and_then(|v| v.as_str()) == Some("audio") {
                if let Some(raw_b64) = out.get("data").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    let mime = out
                        .get("mime_type")
                        .or_else(|| out.get("mimeType"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("audio/mpeg");
                    let clean_b64 = raw_b64.split(',').next_back().unwrap_or(raw_b64);
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(clean_b64) {
                        let fmt = sniff_audio_format(&bytes)
                            .unwrap_or_else(|| format_from_mime(mime))
                            .to_string();
                        return Ok((bytes, fmt));
                    }
                }
            }
        }
    }

    if let Some(found) = fallback_audio {
        return Ok(found);
    }

    let mut reasons = Vec::new();
    if let Some(br) = rj.pointer("/promptFeedback/blockReason").and_then(|v| v.as_str()) {
        reasons.push(format!("blockReason={br}"));
    }
    if let Some(fr) = rj.pointer("/candidates/0/finishReason").and_then(|v| v.as_str()) {
        reasons.push(format!("finishReason={fr}"));
    }
    if !text_notes.is_empty() {
        let joined: String = text_notes.join(" ").chars().take(180).collect();
        reasons.push(format!("text='{joined}'"));
    }
    if reasons.is_empty() {
        Err("Google Lyria response did not contain audio data (inlineData / outputs).".into())
    } else {
        Err(format!(
            "Google Lyria response did not contain audio data ({}).",
            reasons.join(", ")
        ))
    }
}

fn demo_fallback_output(req: &GenerateTrackRequest, model_rev: &str) -> Result<GenerateTrackOutput, String> {
    let jid = format!("demo_{}", Uuid::new_v4());
    let demo_rev = format!("{model_rev}-demo");
    let synth_params = SynthStyleParams {
        prompt: &req.prompt,
        bpm: req.bpm,
        seed: req.seed as u32,
        musical_key: req.musical_key.as_deref(),
        energy_level: req.energy_level.unwrap_or(3),
        role_hint: req.role_hint.as_deref(),
        outro_resolve: req.role_hint.as_deref() == Some("outro"),
    };
    let prov = AudioProvenance { model_revision: &demo_rev, job_id: &jid };
    let bytes = match req.generation_mode.as_str() {
        "extend" => {
            if let Some(src) = req.source_audio_path.as_deref() {
                let tmp = std::env::temp_dir().join(format!("ls_ext_{jid}.wav"));
                let out = extend_wav_native(
                    std::path::Path::new(src),
                    &tmp,
                    req.duration_sec,
                    req.role_hint.as_deref() == Some("outro"),
                    &req.prompt,
                    req.musical_key.as_deref(),
                    req.bpm,
                    req.seed as u32,
                    &demo_rev,
                    &jid,
                )?;
                let b = std::fs::read(&out.file_path).map_err(|e| e.to_string())?;
                let _ = std::fs::remove_file(&tmp);
                b
            } else {
                synthesize_demo_wav_styled(&synth_params, req.duration_sec, &prov)
            }
        }
        "inpaint" => {
            if let Some(src) = req.source_audio_path.as_deref() {
                let tmp = std::env::temp_dir().join(format!("ls_inp_{jid}.wav"));
                let out = inpaint_wav_native(
                    std::path::Path::new(src),
                    &tmp,
                    req.inpaint_start_sec.unwrap_or(0.0),
                    req.inpaint_end_sec.unwrap_or(5.0),
                    &req.prompt,
                    req.musical_key.as_deref(),
                    req.bpm,
                    req.seed as u32,
                    &demo_rev,
                    &jid,
                )?;
                let b = std::fs::read(&out.file_path).map_err(|e| e.to_string())?;
                let _ = std::fs::remove_file(&tmp);
                b
            } else {
                synthesize_demo_wav_styled(&synth_params, req.duration_sec, &prov)
            }
        }
        "loop" => {
            let base_wav = synthesize_demo_wav_styled(&synth_params, req.duration_sec + 2, &prov);
            let tmp_src = std::env::temp_dir().join(format!("ls_lsrc_{jid}.wav"));
            let tmp_dst = std::env::temp_dir().join(format!("ls_ldst_{jid}.wav"));
            let _ = std::fs::write(&tmp_src, &base_wav);
            let res = make_seamless_loop_wav(&tmp_src, &tmp_dst, 2.0, &demo_rev, &jid);
            let _ = std::fs::remove_file(&tmp_src);
            match res {
                Ok(out) => {
                    let b = std::fs::read(&out.file_path).unwrap_or(base_wav);
                    let _ = std::fs::remove_file(&tmp_dst);
                    b
                }
                Err(_) => base_wav,
            }
        }
        _ => synthesize_demo_wav_styled(&synth_params, req.duration_sec, &prov),
    };
    Ok(GenerateTrackOutput {
        bytes,
        audio_format: "wav".into(),
        model_revision: demo_rev,
        external_job_id: Some(jid),
        is_demo: true,
    })
}

pub fn build_localiosound_cloud_payload(req: &GenerateTrackRequest) -> Result<Value, String> {
    let is_instrumental = req.voice == "instrumental";
    if !is_instrumental {
        if !req.vocal_language.eq_ignore_ascii_case("en") {
            return Err("LocalioSound Cloud currently supports English vocals ('en') only.".into());
        }
        let has_lyrics = req.lyrics.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
        if !has_lyrics {
            return Err("Add English lyrics before generating a vocal track on LocalioSound Cloud.".into());
        }
    }
    if req.duration_sec != 15 && req.duration_sec != 30 {
        return Err(format!(
            "LocalioSound Cloud only supports 15s or 30s durations (got {}s).",
            req.duration_sec
        ));
    }
    let description: String = req.prompt.chars().take(400).collect();
    let mut map = serde_json::Map::new();
    map.insert("projectId".into(), json!("desktop"));
    map.insert("durationSec".into(), json!(req.duration_sec));
    map.insert("style".into(), json!(req.genre));
    map.insert("mood".into(), json!(req.mood));
    map.insert("bpm".into(), json!(req.bpm.clamp(60, 160)));
    map.insert("instrumental".into(), json!(is_instrumental));
    map.insert("voice".into(), json!(req.voice));
    if !is_instrumental {
        if let Some(lyr) = req.lyrics.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            map.insert("lyrics".into(), json!(lyr));
        }
    }
    map.insert("description".into(), json!(description));
    map.insert("hasSpeech".into(), json!(req.voiceover_safe));
    map.insert("providerId".into(), json!("localiosound-acestep"));
    map.insert("providerModel".into(), json!("ace-step-1.5-xl-turbo"));
    Ok(Value::Object(map))
}

pub async fn execute_generation(
    http: &reqwest::Client,
    provider: &ProviderConfigRecord,
    secret: Option<&str>,
    cloud_token: Option<&str>,
    req: &GenerateTrackRequest,
) -> Result<GenerateTrackOutput, String> {
    let model_rev = provider
        .model_id
        .as_deref()
        .unwrap_or("ace-step-1.5-xl-turbo")
        .to_string();

    match provider.kind {
        ProviderKind::LocalAcestep => {
            let base = provider.base_url.as_deref().unwrap_or("http://127.0.0.1:8000");
            let url = validate_provider_url(
                &format!("{}/generate", base.trim_end_matches('/')),
                true,
                provider.allowed_host.as_deref(),
            )?;
            let ref_b64 = read_audio_b64_opt(req.reference_audio_path.as_deref());
            let src_b64 = read_audio_b64_opt(req.source_audio_path.as_deref());
            let mut post_req = http.post(url).timeout(Duration::from_secs(600));
            if let Some(idem) = req.idempotency_key.as_deref().filter(|s| !s.trim().is_empty()) {
                post_req = post_req.header("Idempotency-Key", idem);
            }
            let res = post_req
                .json(&json!({
                    "prompt": req.prompt,
                    "negative_prompt": req.negative_prompt,
                    "lyrics": req.lyrics,
                    "duration_sec": req.duration_sec,
                    "bpm": req.bpm,
                    "seed": req.seed,
                    "musical_key": req.musical_key,
                    "style_strength": req.style_strength,
                    "sections_prompt": req.sections_prompt,
                    "generation_mode": req.generation_mode,
                    "inpaint_start_sec": req.inpaint_start_sec,
                    "inpaint_end_sec": req.inpaint_end_sec,
                    "reference_audio_base64": ref_b64,
                    "source_audio_base64": src_b64,
                    "voice": req.voice,
                    "energy_level": req.energy_level,
                    "vocal_language": req.vocal_language,
                    "model_variant": model_rev,
                }))
                .send()
                .await;

            match res {
                Ok(resp) if resp.status().is_success() => {
                    let ct = resp
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("audio/wav")
                        .to_ascii_lowercase();
                    if ct.contains("json") {
                        let json: Value = resp.json().await.map_err(super::generation_response_error)?;
                        if let Some(b64) = json["audio_base64"].as_str().or_else(|| json["wav_base64"].as_str()) {
                            let bytes = base64::engine::general_purpose::STANDARD
                                .decode(b64.split(',').next_back().unwrap_or(b64))
                                .map_err(|e| e.to_string())?;
                            let fmt = sniff_audio_format(&bytes).unwrap_or("wav");
                            return Ok(GenerateTrackOutput {
                                bytes,
                                audio_format: fmt.into(),
                                model_revision: model_rev,
                                external_job_id: json["job_id"].as_str().map(|s| s.to_string()),
                                is_demo: false,
                            });
                        }
                        Err("Local ACE-Step JSON response did not include audio_base64.".into())
                    } else {
                        let bytes = resp.bytes().await.map_err(super::generation_response_error)?.to_vec();
                        let fallback_fmt = if ct.contains("flac") { "flac" } else { "wav" };
                        let fmt = sniff_audio_format(&bytes).unwrap_or(fallback_fmt);
                        Ok(GenerateTrackOutput {
                            bytes,
                            audio_format: fmt.into(),
                            model_revision: model_rev,
                            external_job_id: None,
                            is_demo: false,
                        })
                    }
                }
                Ok(resp) => {
                    if req.demo_fallback {
                        demo_fallback_output(req, &model_rev)
                    } else {
                        Err(format!("Lokální ACE-Step vrátil HTTP {}", resp.status().as_u16()))
                    }
                }
                Err(e) => {
                    if req.demo_fallback {
                        demo_fallback_output(req, &model_rev)
                    } else {
                        Err(format!("Lokální ACE-Step neběží na {base}: {e}"))
                    }
                }
            }
        }
        ProviderKind::LocaliosoundCloud => {
            let mut active_token = cloud_token
                .ok_or_else(|| "Please sign in to your LocalioSound account.".to_string())?
                .to_string();
            let raw_base = provider.base_url.as_deref().unwrap_or("https://localiosound.com").trim_end_matches('/');
            let base_url = validate_provider_url(raw_base, false, provider.allowed_host.as_deref())?;
            let submit_url = validate_same_origin_url(base_url.as_str(), "/api/v1/music/generations")?;
            let payload = build_localiosound_cloud_payload(req)?;
            let idemp = req
                .idempotency_key
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("desk_{}", Uuid::new_v4()));
            let submit = http
                .post(submit_url)
                .bearer_auth(&active_token)
                .header("Idempotency-Key", idemp)
                .json(&payload)
                .send()
                .await
                .map_err(|e| format!("Cloud submit error: {e}"))?;
            if !submit.status().is_success() {
                return Err(format_http_error("LocalioSound Cloud", submit, &[&active_token]).await);
            }
            let submitted: Value = submit.json().await.map_err(super::generation_response_error)?;
            let job_id = validate_path_segment(
                submitted["jobId"]
                    .as_str()
                    .ok_or_else(|| "Missing jobId from LocalioSound Cloud.".to_string())?,
                "jobId",
                false,
            )?
            .to_string();

            for _ in 0..120 {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let poll_url = validate_same_origin_url(base_url.as_str(), &format!("/api/v1/music/jobs/{job_id}"))?;
                let mut st = http
                    .get(poll_url.clone())
                    .bearer_auth(&active_token)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if st.status().as_u16() == 401 {
                    if let Ok(fresh) = crate::sync::get_valid_access_token(http, base_url.as_str()).await {
                        active_token = fresh;
                        st = http.get(poll_url).bearer_auth(&active_token).send().await.map_err(|e| e.to_string())?;
                    }
                }
                if !st.status().is_success() {
                    continue;
                }
                let st_json: Value = st.json().await.map_err(super::generation_response_error)?;
                let state = st_json["state"].as_str().unwrap_or("");
                if state == "ready" {
                    let track_id = validate_path_segment(
                        st_json["trackId"].as_str().ok_or("Missing trackId on ready job.")?,
                        "trackId",
                        false,
                    )?;
                    let audio_url = validate_same_origin_url(
                        base_url.as_str(),
                        &format!("/api/v1/library/tracks/{track_id}/audio"),
                    )?;
                    let mut audio_resp = http
                        .get(audio_url.clone())
                        .bearer_auth(&active_token)
                        .send()
                        .await
                        .map_err(|e| e.to_string())?;
                    if audio_resp.status().as_u16() == 401 {
                        if let Ok(fresh) = crate::sync::get_valid_access_token(http, base_url.as_str()).await {
                            active_token = fresh;
                            audio_resp = http.get(audio_url).bearer_auth(&active_token).send().await.map_err(|e| e.to_string())?;
                        }
                    }
                    if !audio_resp.status().is_success() {
                        return Err(format!("Failed downloading generated audio: HTTP {}", audio_resp.status().as_u16()));
                    }
                    let ct = audio_resp
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let bytes = audio_resp.bytes().await.map_err(super::generation_response_error)?.to_vec();
                    let ct_fmt = if ct.contains("flac") {
                        "flac"
                    } else if ct.contains("ogg") || ct.contains("opus") {
                        "ogg"
                    } else if ct.contains("mpeg") || ct.contains("mp3") {
                        "mp3"
                    } else {
                        "wav"
                    };
                    let fmt = sniff_audio_format(&bytes).unwrap_or(ct_fmt);
                    return Ok(GenerateTrackOutput {
                        bytes,
                        audio_format: fmt.into(),
                        model_revision: "ace-step-1.5-xl-turbo".into(),
                        external_job_id: Some(job_id),
                        is_demo: false,
                    });
                }
                if state == "failed" || state == "cancelled" {
                    return Err(format!("Cloud job ended with state '{state}'."));
                }
            }
            Err("LocalioSound Cloud job timed out.".into())
        }
        ProviderKind::RunpodServerless => {
            let endpoint = validate_path_segment(
                provider.endpoint_id.as_deref().ok_or("Missing RunPod Endpoint ID.")?,
                "RunPod Endpoint ID",
                false,
            )?;
            let key = secret.ok_or("Chybí RunPod API klíč v OS Keychainu.")?;
            let ref_b64 = read_audio_b64_opt(req.reference_audio_path.as_deref());
            let mut runpod_req = http
                .post(format!("https://api.runpod.ai/v2/{endpoint}/run"))
                .bearer_auth(key);
            if let Some(idem) = req.idempotency_key.as_deref().filter(|s| !s.trim().is_empty()) {
                runpod_req = runpod_req.header("Idempotency-Key", idem);
            }
            let submit = runpod_req
                .json(&json!({
                    "input": {
                        "job_id": format!("desk_{}", Uuid::new_v4()),
                        "prompt": req.prompt,
                        "negative_prompt": req.negative_prompt,
                        "lyrics": req.lyrics,
                        "duration_sec": req.duration_sec,
                        "bpm": req.bpm,
                        "seed": req.seed,
                        "musical_key": req.musical_key,
                        "style_strength": req.style_strength,
                        "sections_prompt": req.sections_prompt,
                        "generation_mode": req.generation_mode,
                        "reference_audio_base64": ref_b64,
                        "model_variant": model_rev,
                    }
                }))
                .send()
                .await
                .map_err(|e| format!("RunPod submit error: {e}"))?;
            if !submit.status().is_success() {
                return Err(format_http_error("RunPod", submit, &[key]).await);
            }
            let data: Value = submit.json().await.map_err(super::generation_response_error)?;
            let job_id = data["id"].as_str().ok_or("RunPod response missing job id.")?.to_string();

            let max_polls = if req.duration_sec > 180 { 300 } else { 150 };
            for _ in 0..max_polls {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let poll = http
                    .get(format!("https://api.runpod.ai/v2/{endpoint}/status/{job_id}"))
                    .bearer_auth(key)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !poll.status().is_success() {
                    continue;
                }
                let pj: Value = poll.json().await.map_err(super::generation_response_error)?;
                match pj["status"].as_str().unwrap_or("") {
                    "COMPLETED" => {
                        if let Some(b64) = pj["output"]["audio_base64"].as_str().or_else(|| pj["output"]["flac_base64"].as_str()) {
                            let bytes = base64::engine::general_purpose::STANDARD
                                .decode(b64.split(',').next_back().unwrap_or(b64))
                                .map_err(|e| e.to_string())?;
                            let fmt = sniff_audio_format(&bytes)
                                .unwrap_or(if pj["output"]["flac_base64"].is_string() { "flac" } else { "wav" });
                            return Ok(GenerateTrackOutput {
                                bytes,
                                audio_format: fmt.into(),
                                model_revision: model_rev,
                                external_job_id: Some(job_id),
                                is_demo: false,
                            });
                        }
                        if let Some(url) = pj["output"]["audio_url"].as_str() {
                            let valid_url = validate_provider_url(url, false, None)?;
                            let dl = http.get(valid_url).send().await.map_err(|e| redact_secrets(&e.to_string(), &[key]))?;
                            if !dl.status().is_success() {
                                return Err(format!("RunPod audio download HTTP {}", dl.status().as_u16()));
                            }
                            let bytes = dl.bytes().await.map_err(super::generation_response_error)?.to_vec();
                            let fmt = sniff_audio_format(&bytes)
                                .unwrap_or(if url.contains(".flac") { "flac" } else { "wav" });
                            return Ok(GenerateTrackOutput {
                                bytes,
                                audio_format: fmt.into(),
                                model_revision: model_rev,
                                external_job_id: Some(job_id),
                                is_demo: false,
                            });
                        }
                        return Err("RunPod completed without audio output.".into());
                    }
                    "FAILED" | "CANCELLED" | "TIMED_OUT" => {
                        return Err(format!("RunPod job failed: {}", pj["status"].as_str().unwrap_or("error")));
                    }
                    _ => {}
                }
            }
            Err("RunPod job timed out.".into())
        }
        ProviderKind::FalAi => {
            let key = secret.ok_or("Missing fal.ai API key in OS Keychain.")?;
            let model = validate_path_segment(
                provider.model_id.as_deref().unwrap_or("fal-ai/ace-step"),
                "fal.ai model",
                true,
            )?;
            let mut body_map = serde_json::Map::new();
            body_map.insert("prompt".into(), json!(req.prompt));
            if req.voice != "instrumental" {
                if let Some(lyr) = req.lyrics.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    body_map.insert("lyrics".into(), json!(lyr));
                }
            }
            body_map.insert("duration".into(), json!(req.duration_sec));
            body_map.insert("seed".into(), json!(req.seed));
            let mut fal_req = http
                .post(format!("https://queue.fal.run/{model}"))
                .header("Authorization", format!("Key {key}"));
            if let Some(idem) = req.idempotency_key.as_deref().filter(|s| !s.trim().is_empty()) {
                fal_req = fal_req.header("Idempotency-Key", idem);
            }
            let submit = fal_req
                .json(&Value::Object(body_map))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !submit.status().is_success() {
                return Err(format_http_error("fal.ai", submit, &[key]).await);
            }
            let sub_json: Value = submit.json().await.map_err(super::generation_response_error)?;
            let status_url = sub_json["status_url"].as_str().ok_or("fal.ai missing status_url")?.to_string();
            let resp_url = sub_json["response_url"].as_str().ok_or("fal.ai missing response_url")?.to_string();
            let valid_status_url = validate_provider_url(&status_url, false, Some("queue.fal.run"))?;
            let valid_resp_url = validate_provider_url(&resp_url, false, Some("queue.fal.run"))?;
            let req_id = sub_json["request_id"].as_str().map(|s| s.to_string());

            let max_polls = if req.duration_sec > 180 { 240 } else { 120 };
            for _ in 0..max_polls {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let st = http.get(valid_status_url.clone()).header("Authorization", format!("Key {key}")).send().await.map_err(|e| redact_secrets(&e.to_string(), &[key]))?;
                if !st.status().is_success() {
                    return Err(format_http_error("fal.ai status", st, &[key]).await);
                }
                let sj: Value = st.json().await.map_err(super::generation_response_error)?;
                match sj["status"].as_str().unwrap_or("") {
                    "COMPLETED" => {
                        let res = http.get(valid_resp_url.clone()).header("Authorization", format!("Key {key}")).send().await.map_err(|e| redact_secrets(&e.to_string(), &[key]))?;
                        if !res.status().is_success() {
                            return Err(format_http_error("fal.ai result", res, &[key]).await);
                        }
                        let rj: Value = res.json().await.map_err(super::generation_response_error)?;
                        let audio_url = rj["audio"]["url"]
                            .as_str()
                            .or_else(|| rj["audio_file"]["url"].as_str())
                            .ok_or("fal.ai output missing audio URL")?;
                        let valid_audio_url = validate_provider_url(audio_url, false, None)?;
                        let dl = http.get(valid_audio_url).send().await.map_err(|e| e.to_string())?;
                        if !dl.status().is_success() {
                            return Err(format!("fal.ai audio download HTTP {}", dl.status().as_u16()));
                        }
                        let bytes = dl.bytes().await.map_err(super::generation_response_error)?.to_vec();
                        let fallback_fmt = if audio_url.contains(".flac") { "flac" } else if audio_url.contains(".mp3") { "mp3" } else { "wav" };
                        let fmt = sniff_audio_format(&bytes).unwrap_or(fallback_fmt);
                        return Ok(GenerateTrackOutput {
                            bytes,
                            audio_format: fmt.into(),
                            model_revision: model_rev,
                            external_job_id: req_id,
                            is_demo: false,
                        });
                    }
                    "FAILED" | "CANCELLED" | "ERROR" => {
                        let detail = sj["error"].as_str().unwrap_or("job failed");
                        return Err(format!("fal.ai job failed: {}", redact_secrets(detail, &[key])));
                    }
                    _ => {}
                }
            }
            Err("fal.ai job timed out.".into())
        }
        ProviderKind::Replicate => {
            let key = secret.ok_or("Missing Replicate API key in OS Keychain.")?;
            let model = provider.model_id.as_deref().unwrap_or("lucataco/ace-step").trim();
            let mut input_map = serde_json::Map::new();
            input_map.insert("prompt".into(), json!(req.prompt));
            if req.voice != "instrumental" {
                if let Some(lyr) = req.lyrics.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    input_map.insert("lyrics".into(), json!(lyr));
                }
            }
            input_map.insert("duration".into(), json!(req.duration_sec));
            input_map.insert("seed".into(), json!(req.seed));

            let (post_url, payload) = if let Some((_slug, version_hash)) = model.split_once(':') {
                (
                    "https://api.replicate.com/v1/predictions".to_string(),
                    json!({ "version": version_hash.trim(), "input": Value::Object(input_map) }),
                )
            } else if model.contains('/') {
                let (owner, name) = model.split_once('/').unwrap();
                let safe_owner = validate_path_segment(owner, "Replicate owner", false)?;
                let safe_name = validate_path_segment(name, "Replicate model", false)?;
                (
                    format!("https://api.replicate.com/v1/models/{safe_owner}/{safe_name}/predictions"),
                    json!({ "input": Value::Object(input_map) }),
                )
            } else {
                (
                    "https://api.replicate.com/v1/predictions".to_string(),
                    json!({ "version": model, "input": Value::Object(input_map) }),
                )
            };

            let submit = http
                .post(post_url)
                .bearer_auth(key)
                .json(&payload)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !submit.status().is_success() {
                return Err(format_http_error("Replicate", submit, &[key]).await);
            }
            let pj: Value = submit.json().await.map_err(super::generation_response_error)?;
            let poll_url = pj["urls"]["get"].as_str().ok_or("Replicate missing polling URL")?.to_string();
            let valid_poll_url = validate_provider_url(&poll_url, false, Some("api.replicate.com"))?;
            let job_id = pj["id"].as_str().map(|s| s.to_string());

            let max_polls = if req.duration_sec > 180 { 240 } else { 120 };
            for _ in 0..max_polls {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let res = http.get(valid_poll_url.clone()).bearer_auth(key).send().await.map_err(|e| redact_secrets(&e.to_string(), &[key]))?;
                if !res.status().is_success() {
                    return Err(format_http_error("Replicate status", res, &[key]).await);
                }
                let rj: Value = res.json().await.map_err(super::generation_response_error)?;
                match rj["status"].as_str().unwrap_or("") {
                    "succeeded" => {
                        let out_url = rj["output"].as_str().or_else(|| rj["output"][0].as_str()).ok_or("Replicate output missing audio URL")?;
                        let valid_out_url = validate_provider_url(out_url, false, None)?;
                        let dl = http.get(valid_out_url).send().await.map_err(|e| e.to_string())?;
                        if !dl.status().is_success() {
                            return Err(format!("Replicate audio download HTTP {}", dl.status().as_u16()));
                        }
                        let bytes = dl.bytes().await.map_err(super::generation_response_error)?.to_vec();
                        let fmt = sniff_audio_format(&bytes).unwrap_or(if out_url.contains(".mp3") { "mp3" } else { "wav" });
                        return Ok(GenerateTrackOutput {
                            bytes,
                            audio_format: fmt.into(),
                            model_revision: model_rev,
                            external_job_id: job_id,
                            is_demo: false,
                        });
                    }
                    "failed" | "canceled" => {
                        let detail = rj["error"].as_str().unwrap_or("prediction failed");
                        return Err(format!("Replicate prediction failed: {}", redact_secrets(detail, &[key])));
                    }
                    _ => {}
                }
            }
            Err("Replicate prediction timed out.".into())
        }
        ProviderKind::GoogleLyria => {
            if is_vertex_lyria(provider.model_id.as_deref(), provider.base_url.as_deref()) {
                let token = secret.ok_or("Missing Google Cloud / Vertex AI OAuth token in OS Keychain.")?;
                let url = provider.base_url.as_deref().ok_or("Missing Vertex AI endpoint URL for Google Lyria.")?;
                if !url.contains(":predict") {
                    return Err("Google Lyria Vertex URL must end with ':predict' (e.g. https://us-central1-aiplatform.googleapis.com/v1/projects/PROJECT/locations/us-central1/publishers/google/models/lyria-002:predict).".into());
                }
                let valid = validate_provider_url(url, false, provider.allowed_host.as_deref())?;
                let resp = http
                    .post(valid)
                    .bearer_auth(token)
                    .timeout(Duration::from_secs(180))
                    .json(&json!({
                        "instances": [{
                            "prompt": req.prompt,
                            "negative_prompt": req.negative_prompt,
                            "seed": req.seed,
                        }]
                    }))
                    .send()
                    .await
                    .map_err(|e| redact_secrets(&e.to_string(), &[token]))?;
                if !resp.status().is_success() {
                    return Err(format_http_error("Google Lyria (Vertex)", resp, &[token]).await);
                }
                let rj: Value = resp.json().await.map_err(super::generation_response_error)?;
                let b64 = rj["predictions"][0]["audioContent"]
                    .as_str()
                    .or_else(|| rj["predictions"][0]["bytesBase64Encoded"].as_str())
                    .ok_or("Lyria response missing audioContent/bytesBase64Encoded")?;
                let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
                let fmt = sniff_audio_format(&bytes).unwrap_or("wav");
                Ok(GenerateTrackOutput {
                    bytes,
                    audio_format: fmt.into(),
                    model_revision: model_rev,
                    external_job_id: None,
                    is_demo: false,
                })
            } else {
                let key = secret.ok_or("Missing Gemini API key in OS Keychain for Google Lyria.")?;
                let (endpoint_url, safe_model) = build_gemini_lyria_endpoint(
                    provider.base_url.as_deref(),
                    provider.model_id.as_deref(),
                )?;
                let valid = validate_provider_url(&endpoint_url, false, provider.allowed_host.as_deref())?;
                let ref_part = if provider_sends_reference_audio(
                    &provider.kind,
                    provider.model_id.as_deref(),
                    provider.base_url.as_deref(),
                ) {
                    read_audio_inline_part(req.reference_audio_path.as_deref())
                } else {
                    None
                };
                let ref_slice = ref_part.as_ref().map(|(m, b)| (m.as_str(), b.as_str()));
                let payload = build_gemini_lyria_payload(req, &safe_model, ref_slice);
                let resp = http
                    .post(valid)
                    .header("x-goog-api-key", key)
                    .timeout(Duration::from_secs(360))
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| redact_secrets(&e.to_string(), &[key]))?;
                if !resp.status().is_success() {
                    return Err(format_http_error("Google Lyria", resp, &[key]).await);
                }
                let rj: Value = resp.json().await.map_err(super::generation_response_error)?;
                let (bytes, fmt) = parse_gemini_lyria_response(&rj)?;
                Ok(GenerateTrackOutput {
                    bytes,
                    audio_format: fmt,
                    model_revision: safe_model,
                    external_job_id: None,
                    is_demo: false,
                })
            }
        }
        ProviderKind::ElevenlabsMusic => {
            let key = secret.ok_or("Missing ElevenLabs API key in OS Keychain.")?;
            let url = provider.base_url.as_deref().unwrap_or("https://api.elevenlabs.io/v1/music");
            let valid = validate_provider_url(url, false, provider.allowed_host.as_deref())?;
            let resp = http
                .post(valid)
                .header("xi-api-key", key)
                .timeout(Duration::from_secs(360))
                .json(&json!({
                    "prompt": req.prompt,
                    "music_length_ms": req.duration_sec * 1000,
                }))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format_http_error("ElevenLabs", resp, &[key]).await);
            }
            let bytes = resp.bytes().await.map_err(super::generation_response_error)?.to_vec();
            let fmt = sniff_audio_format(&bytes).unwrap_or("mp3");
            Ok(GenerateTrackOutput {
                bytes,
                audio_format: fmt.into(),
                model_revision: model_rev,
                external_job_id: None,
                is_demo: false,
            })
        }
        ProviderKind::ComfyuiLocal => {
            let base = provider.base_url.as_deref().unwrap_or("http://127.0.0.1:8188").trim_end_matches('/');
            let valid_http = validate_provider_url(&format!("{base}/prompt"), true, provider.allowed_host.as_deref())?;
            let client_id = Uuid::new_v4().to_string();
            let workflow_tmpl = if provider.config_json.trim().is_empty() || provider.config_json.trim() == "{}" {
                return Err("Upload a ComfyUI API Workflow JSON in provider settings.".into());
            } else {
                &provider.config_json
            };
            let rendered = crate::providers::custom_http::render_template(workflow_tmpl, req, None);
            let workflow: Value = serde_json::from_str(&rendered).map_err(|e| format!("ComfyUI workflow JSON invalid: {e}"))?;

            let ws_url = base
                .replacen("http://", "ws://", 1)
                .replacen("https://", "wss://", 1);
            let mut ws_stream = connect_async(format!("{ws_url}/ws?clientId={client_id}")).await.ok().map(|(s, _)| s);

            let resp = http
                .post(valid_http)
                .json(&json!({ "prompt": workflow, "client_id": client_id }))
                .send()
                .await
                .map_err(|e| format!("ComfyUI submit error: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("ComfyUI HTTP {}", resp.status().as_u16()));
            }
            let submit_json: Value = resp.json().await.map_err(super::generation_response_error)?;
            let prompt_id = submit_json["prompt_id"].as_str().ok_or("ComfyUI missing prompt_id")?.to_string();

            let ws_timeout_sec = if req.duration_sec > 180 { 360 } else { 180 };
            if let Some(ws) = ws_stream.as_mut() {
                let deadline = tokio::time::sleep(Duration::from_secs(ws_timeout_sec));
                tokio::pin!(deadline);
                loop {
                    tokio::select! {
                        _ = &mut deadline => break,
                        msg = ws.next() => {
                            if let Some(Ok(m)) = msg {
                                if let Ok(txt) = m.to_text() {
                                    if let Ok(v) = serde_json::from_str::<Value>(txt) {
                                        if v["type"] == "executing" && v["data"]["prompt_id"] == prompt_id && v["data"]["node"].is_null() {
                                            break;
                                        }
                                    }
                                }
                            } else {
                                break;
                            }
                        }
                    }
                }
            }

            // Poll /history/{prompt_id} so dropped/unavailable WebSockets still wait for completion.
            let max_attempts = if req.duration_sec > 180 { 180 } else { 90 };
            for attempt in 0..max_attempts {
                let hist_resp = http
                    .get(format!("{base}/history/{prompt_id}"))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if hist_resp.status().is_success() {
                    let hist: Value = hist_resp.json().await.map_err(super::generation_response_error)?;
                    if hist[&prompt_id]["status"]["status_str"].as_str() == Some("error") {
                        return Err("ComfyUI workflow ended with error status.".into());
                    }
                    if let Some(outputs) = hist[&prompt_id]["outputs"].as_object() {
                        for node_out in outputs.values() {
                            if let Some(audio) = node_out["audio"].as_array().and_then(|a| a.first()) {
                                let filename = audio["filename"].as_str().unwrap_or("");
                                let subfolder = audio["subfolder"].as_str().unwrap_or("");
                                let ftype = audio["type"].as_str().unwrap_or("output");
                                let view_resp = http
                                    .get(format!("{base}/view"))
                                    .query(&[("filename", filename), ("subfolder", subfolder), ("type", ftype)])
                                    .send()
                                    .await
                                    .map_err(|e| e.to_string())?;
                                if !view_resp.status().is_success() {
                                    return Err(format!("ComfyUI audio view HTTP {}", view_resp.status().as_u16()));
                                }
                                let bytes = view_resp.bytes().await.map_err(super::generation_response_error)?.to_vec();
                                let fmt = sniff_audio_format(&bytes)
                                    .unwrap_or(if filename.ends_with(".flac") { "flac" } else { "wav" });
                                return Ok(GenerateTrackOutput {
                                    bytes,
                                    audio_format: fmt.into(),
                                    model_revision: model_rev,
                                    external_job_id: Some(prompt_id),
                                    is_demo: false,
                                });
                            }
                        }
                        if hist[&prompt_id]["status"]["completed"].as_bool() == Some(true) {
                            return Err("ComfyUI workflow completed without audio output node.".into());
                        }
                    }
                }
                if attempt + 1 < max_attempts {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
            Err("ComfyUI workflow timed out before producing audio output.".into())
        }
        ProviderKind::LocalCli => {
            let bin = provider.base_url.as_deref().ok_or("Missing path to local CLI binary/script.")?;
            let bin_path = std::path::Path::new(bin);
            if !bin_path.is_file() {
                return Err(format!("Executable '{bin}' does not exist."));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(bin_path).map(|m| m.permissions().mode()).unwrap_or(0);
                if mode & 0o111 == 0 {
                    return Err(format!("Executable '{bin}' does not have execute permission (chmod +x)."));
                }
            }
            let out_path = std::env::temp_dir().join(format!("ls_cli_{}.wav", Uuid::new_v4()));
            let mut child = Command::new(bin)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .kill_on_drop(true)
                .spawn()
                .map_err(|e| format!("Failed starting local CLI: {e}"))?;
            let payload = json!({
                "prompt": req.prompt,
                "lyrics": req.lyrics,
                "duration_sec": req.duration_sec,
                "bpm": req.bpm,
                "seed": req.seed,
                "output_path": out_path.to_string_lossy(),
            });
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(payload.to_string().as_bytes()).await;
            }
            let output = tokio::time::timeout(Duration::from_secs(600), child.wait_with_output())
                .await
                .map_err(|_| {
                    let _ = std::fs::remove_file(&out_path);
                    "Local CLI timed out after 600s.".to_string()
                })?
                .map_err(|e| {
                    let _ = std::fs::remove_file(&out_path);
                    e.to_string()
                })?;
            if !output.status.success() {
                let _ = std::fs::remove_file(&out_path);
                return Err(format!("CLI exited with status {}: {}", output.status, String::from_utf8_lossy(&output.stderr)));
            }
            let chosen_path = {
                let stdout_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !stdout_str.is_empty() && std::path::Path::new(&stdout_str).exists() {
                    std::path::PathBuf::from(stdout_str)
                } else {
                    out_path.clone()
                }
            };
            let bytes_res = tokio::fs::read(&chosen_path).await;
            if chosen_path == out_path {
                let _ = tokio::fs::remove_file(&out_path).await;
            }
            let bytes = bytes_res.map_err(|e| format!("Cannot read CLI output file: {e}"))?;
            let fmt = sniff_audio_format(&bytes).unwrap_or(
                if chosen_path.extension().and_then(|s| s.to_str()) == Some("flac") { "flac" } else { "wav" },
            );
            Ok(GenerateTrackOutput {
                bytes,
                audio_format: fmt.into(),
                model_revision: model_rev,
                external_job_id: None,
                is_demo: false,
            })
        }
        ProviderKind::CustomHttp | ProviderKind::SunoGateway => {
            let cfg: CustomHttpConfig = serde_json::from_str(&provider.config_json).unwrap_or_default();
            execute_custom_http(
                http,
                provider.base_url.as_deref(),
                provider.model_id.as_deref(),
                &cfg,
                secret,
                provider.allowed_host.as_deref(),
                req,
            )
            .await
        }
    }
}

pub fn billing_url_for_kind(kind: &ProviderKind) -> Option<&'static str> {
    match kind {
        ProviderKind::LocaliosoundCloud => Some("https://localiosound.com/cs/ucet/"),
        ProviderKind::RunpodServerless => Some("https://www.runpod.io/console/user/billing"),
        ProviderKind::ElevenlabsMusic => Some("https://elevenlabs.io/app/subscription"),
        ProviderKind::FalAi => Some("https://fal.ai/dashboard/billing"),
        ProviderKind::Replicate => Some("https://replicate.com/account/billing"),
        ProviderKind::GoogleLyria => Some("https://aistudio.google.com/spend"),
        _ => None,
    }
}

pub fn parse_elevenlabs_subscription_json(v: &Value) -> Option<(f64, f64)> {
    let used = v.get("character_count").and_then(|x| x.as_f64())?;
    let limit = v.get("character_limit").and_then(|x| x.as_f64())?;
    Some(((limit - used).max(0.0), limit.max(0.0)))
}

pub fn parse_runpod_balance_json(v: &Value) -> Option<f64> {
    v.pointer("/data/myself/clientBalance")
        .and_then(|x| x.as_f64())
}

pub fn format_compact_number(n: f64) -> String {
    if n >= 1_000_000.0 {
        format!("{:.1}M", n / 1_000_000.0)
    } else if n >= 1_000.0 {
        let k = n / 1_000.0;
        if (k.fract()).abs() < 0.05 {
            format!("{k:.0}k")
        } else {
            format!("{k:.1}k")
        }
    } else if n.fract().abs() < 0.005 {
        format!("{n:.0}")
    } else {
        format!("{n:.2}")
    }
}

pub async fn fetch_provider_credits(
    http: &reqwest::Client,
    provider: &ProviderConfigRecord,
    secret: Option<&str>,
    cloud_token: Option<&str>,
    local_take_count: i64,
    local_total_sec: i64,
) -> ProviderCreditsInfo {
    let checked_at = Utc::now().to_rfc3339();
    let billing_url = if provider.kind == ProviderKind::GoogleLyria
        && is_vertex_lyria(provider.model_id.as_deref(), provider.base_url.as_deref())
    {
        Some("https://console.cloud.google.com/billing".to_string())
    } else {
        billing_url_for_kind(&provider.kind).map(String::from)
    };

    let base_info = |supported: bool, status: &str, message: String| ProviderCreditsInfo {
        provider_id: provider.id.clone(),
        supported,
        status: status.to_string(),
        badge_text: None,
        remaining: None,
        limit: None,
        unit: None,
        billing_url: billing_url.clone(),
        local_take_count,
        local_total_sec,
        checked_at: checked_at.clone(),
        message,
    };

    match provider.kind {
        ProviderKind::LocaliosoundCloud => {
            let Some(token) = cloud_token.filter(|s| !s.trim().is_empty()) else {
                return base_info(
                    true,
                    "not_configured",
                    "Sign in in Settings to view your credit balance.".into(),
                );
            };
            let raw_base = provider
                .base_url
                .as_deref()
                .unwrap_or("https://localiosound.com")
                .trim_end_matches('/');
            let url = match validate_provider_url(
                &format!("{raw_base}/api/v1/desktop/me"),
                false,
                provider.allowed_host.as_deref(),
            ) {
                Ok(u) => u,
                Err(e) => return base_info(true, "error", e),
            };
            match http
                .get(url)
                .bearer_auth(token)
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
                    Ok(v) => {
                        let bal = v["creditsBalance"].as_f64().unwrap_or(0.0);
                        let plan_name = v["plan"]["name"].as_str().unwrap_or("Plan");
                        let mut info = base_info(
                            true,
                            "ok",
                            format!("{plan_name} · {} credits available", format_compact_number(bal)),
                        );
                        info.remaining = Some(bal);
                        info.unit = Some("credits".into());
                        info.badge_text = Some(format!("{} cr.", format_compact_number(bal)));
                        info
                    }
                    Err(e) => base_info(true, "error", format!("Failed to parse balance response: {e}")),
                },
                Ok(resp) => base_info(
                    true,
                    "error",
                    format!("LocalioSound Cloud returned HTTP {}", resp.status().as_u16()),
                ),
                Err(e) => base_info(true, "error", format!("Failed to fetch credits: {e}")),
            }
        }
        ProviderKind::ElevenlabsMusic => {
            let Some(key) = secret.filter(|s| !s.trim().is_empty()) else {
                return base_info(
                    true,
                    "not_configured",
                    "Missing ElevenLabs API key in OS Keychain.".into(),
                );
            };
            match http
                .get("https://api.elevenlabs.io/v1/user/subscription")
                .header("xi-api-key", key)
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
                    Ok(v) => match parse_elevenlabs_subscription_json(&v) {
                        Some((rem, limit)) => {
                            let rem_fmt = format_compact_number(rem);
                            let lim_fmt = format_compact_number(limit);
                            let tier = v["tier"].as_str().unwrap_or("ElevenLabs");
                            let mut info = base_info(
                                true,
                                "ok",
                                format!("{tier} · {rem_fmt} / {lim_fmt} credits remaining"),
                            );
                            info.remaining = Some(rem);
                            info.limit = Some(limit);
                            info.unit = Some("credits".into());
                            info.badge_text = Some(format!("{rem_fmt} / {lim_fmt}"));
                            info
                        }
                        None => base_info(
                            true,
                            "error",
                            "ElevenLabs response missing character_count/character_limit.".into(),
                        ),
                    },
                    Err(e) => base_info(true, "error", format!("Failed to parse ElevenLabs response: {e}")),
                },
                Ok(resp) => base_info(
                    true,
                    "error",
                    format!("ElevenLabs HTTP {} (verify user_read permission)", resp.status().as_u16()),
                ),
                Err(e) => base_info(
                    true,
                    "error",
                    format!("ElevenLabs unreachable: {}", redact_secrets(&e.to_string(), &[key])),
                ),
            }
        }
        ProviderKind::RunpodServerless => {
            let Some(key) = secret.filter(|s| !s.trim().is_empty()) else {
                return base_info(
                    true,
                    "not_configured",
                    "Missing RunPod API key in OS Keychain.".into(),
                );
            };
            match http
                .post("https://api.runpod.io/graphql")
                .bearer_auth(key)
                .json(&json!({ "query": "query { myself { clientBalance currentSpendPerHr } }" }))
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
                    Ok(v) => match parse_runpod_balance_json(&v) {
                        Some(bal) => {
                            let spend = v.pointer("/data/myself/currentSpendPerHr").and_then(|x| x.as_f64());
                            let spend_note = spend
                                .filter(|s| *s > 0.0)
                                .map(|s| format!(" · current spend ${s:.2}/hr"))
                                .unwrap_or_default();
                            let mut info = base_info(
                                true,
                                "ok",
                                format!("RunPod balance: ${bal:.2}{spend_note}"),
                            );
                            info.remaining = Some(bal);
                            info.unit = Some("USD".into());
                            info.badge_text = Some(format!("${bal:.2}"));
                            info
                        }
                        None => base_info(
                            true,
                            "error",
                            "RunPod response missing clientBalance (verify API key).".into(),
                        ),
                    },
                    Err(e) => base_info(true, "error", format!("Failed to parse RunPod response: {e}")),
                },
                Ok(resp) => base_info(true, "error", format!("RunPod HTTP {}", resp.status().as_u16())),
                Err(e) => base_info(
                    true,
                    "error",
                    format!("RunPod unreachable: {}", redact_secrets(&e.to_string(), &[key])),
                ),
            }
        }
        ProviderKind::CustomHttp | ProviderKind::SunoGateway => {
            let cfg: CustomHttpConfig = serde_json::from_str(&provider.config_json).unwrap_or_default();
            if cfg.balance_url.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_none()
                || cfg.balance_path.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_none()
            {
                return base_info(
                    false,
                    "unsupported",
                    "Add balance_url and balance_path to config JSON to display credits.".into(),
                );
            }
            match fetch_custom_http_balance(http, &cfg, secret, provider.allowed_host.as_deref()).await {
                Ok((amount, unit)) => {
                    let badge = if unit.eq_ignore_ascii_case("USD") {
                        format!("${amount:.2}")
                    } else {
                        format!("{} {unit}", format_compact_number(amount))
                    };
                    let mut info = base_info(true, "ok", format!("Balance: {badge}"));
                    info.remaining = Some(amount);
                    info.unit = Some(unit);
                    info.badge_text = Some(badge);
                    info
                }
                Err(err) => base_info(true, "error", err),
            }
        }
        ProviderKind::LocalAcestep | ProviderKind::ComfyuiLocal | ProviderKind::LocalCli => {
            base_info(false, "ok", "Local free execution — no credits used.".into())
        }
        ProviderKind::FalAi | ProviderKind::Replicate | ProviderKind::GoogleLyria => base_info(
            false,
            "unsupported",
            "Standard API key does not expose wallet balance — use the Billing link.".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_elevenlabs_and_runpod_balances() {
        let el = json!({ "character_count": 11500, "character_limit": 30000 });
        assert_eq!(parse_elevenlabs_subscription_json(&el), Some((18500.0, 30000.0)));
        assert_eq!(format_compact_number(18500.0), "18.5k");
        assert_eq!(format_compact_number(30000.0), "30k");

        let rp = json!({ "data": { "myself": { "clientBalance": 12.345 } } });
        assert_eq!(parse_runpod_balance_json(&rp), Some(12.345));

        assert!(billing_url_for_kind(&ProviderKind::RunpodServerless).is_some());
        assert!(billing_url_for_kind(&ProviderKind::ElevenlabsMusic).is_some());
        assert!(billing_url_for_kind(&ProviderKind::FalAi).is_some());
        assert!(billing_url_for_kind(&ProviderKind::LocalAcestep).is_none());
    }

    #[test]
    fn extracts_and_redacts_api_error_details() {
        let j1 = r#"{"error":"plan_required","message":"Active plan required for generation"}"#;
        assert_eq!(extract_error_detail(j1, &[]), "Active plan required for generation");

        let j2 = r#"{"detail":"Unauthorized token sk-secret-12345"}"#;
        assert_eq!(extract_error_detail(j2, &["sk-secret-12345"]), "Unauthorized token [REDACTED]");

        let plain = "  Service   temporarily\nunavailable  ";
        assert_eq!(extract_error_detail(plain, &[]), "Service temporarily unavailable");
    }

    #[test]
    fn builds_valid_localiosound_cloud_payload_and_marks_demo() {
        let base_req = GenerateTrackRequest {
            prompt: "a".repeat(450),
            lyrics: None,
            negative_prompt: None,
            genre: "cinematic".into(),
            mood: "warm".into(),
            bpm: 110,
            duration_sec: 15,
            voice: "instrumental".into(),
            vocal_language: "en".into(),
            voiceover_safe: true,
            seed: 42,
            demo_fallback: true,
            musical_key: None,
            reference_audio_path: None,
            style_strength: None,
            sections_prompt: None,
            generation_mode: "generate".into(),
            source_audio_path: None,
            inpaint_start_sec: None,
            inpaint_end_sec: None,
            energy_level: Some(3),
            role_hint: Some("main".into()),
            idempotency_key: None,
        };

        // Instrumental 15s & 30s must NEVER serialize "lyrics": null
        let p15 = build_localiosound_cloud_payload(&base_req).unwrap();
        assert_eq!(p15["durationSec"], 15);
        assert!(p15.get("lyrics").is_none());
        assert_eq!(p15["description"].as_str().unwrap().chars().count(), 400);

        let mut req30 = base_req.clone();
        req30.duration_sec = 30;
        let p30 = build_localiosound_cloud_payload(&req30).unwrap();
        assert_eq!(p30["durationSec"], 30);
        assert!(p30.get("lyrics").is_none());

        // Unsupported duration (60s) must be rejected instead of silently coerced to 30s
        let mut req60 = base_req.clone();
        req60.duration_sec = 60;
        assert!(build_localiosound_cloud_payload(&req60).is_err());

        // Vocal without lyrics or non-English rejected
        let mut vocal = base_req.clone();
        vocal.voice = "female".into();
        assert!(build_localiosound_cloud_payload(&vocal).is_err());

        vocal.lyrics = Some("Bright morning light".into());
        vocal.vocal_language = "cs".into();
        assert!(build_localiosound_cloud_payload(&vocal).is_err());

        vocal.vocal_language = "en".into();
        let pv = build_localiosound_cloud_payload(&vocal).unwrap();
        assert_eq!(pv["lyrics"], "Bright morning light");

        // Demo output explicitly marked
        let mut short_demo = base_req;
        short_demo.duration_sec = 3;
        let demo = demo_fallback_output(&short_demo, "ace-step").unwrap();
        assert!(demo.is_demo);
        assert!(demo.model_revision.ends_with("-demo"));
    }

    #[test]
    fn google_lyria_capabilities_and_gemini_helpers() {
        use crate::providers::types::{
            effective_capabilities_for_provider, google_lyria_capabilities,
        };

        let c4 = google_lyria_capabilities(Some("lyria-4"), None);
        assert_eq!(c4.duration_mode, "range");
        assert_eq!(c4.min_duration_sec, 45);
        assert_eq!(c4.max_duration_sec, 300);
        assert!(c4.supports_vocals);
        assert!(c4.supports_lyrics);
        assert!(c4.supports_reference_audio);
        assert!(provider_sends_reference_audio(
            &ProviderKind::GoogleLyria,
            Some("lyria-4"),
            None,
        ));

        let c35 = google_lyria_capabilities(Some("lyria-3.5"), Some("https://generativelanguage.googleapis.com"));
        assert_eq!(c35.min_duration_sec, 15);
        assert_eq!(c35.max_duration_sec, 180);
        assert!(c35.supports_vocals);
        assert!(!c35.supports_reference_audio);
        assert!(!provider_sends_reference_audio(
            &ProviderKind::GoogleLyria,
            Some("lyria-3.5"),
            Some("https://generativelanguage.googleapis.com"),
        ));

        let cpro = google_lyria_capabilities(Some("lyria-3-pro-preview"), None);
        assert_eq!(cpro.duration_mode, "range");
        assert_eq!(cpro.max_duration_sec, 180);
        assert!(!cpro.supports_reference_audio);

        let cclip = google_lyria_capabilities(Some("lyria-3-clip-preview"), None);
        assert_eq!(cclip.duration_mode, "fixed_list");
        assert_eq!(cclip.allowed_durations_sec, Some(vec![30]));
        assert!(cclip.supports_vocals);
        assert!(!cclip.supports_reference_audio);

        let cvert = google_lyria_capabilities(
            Some("lyria-002"),
            Some("https://us-central1-aiplatform.googleapis.com/v1/projects/p/locations/us-central1/publishers/google/models/lyria-002:predict"),
        );
        assert_eq!(cvert.duration_mode, "fixed_list");
        assert_eq!(cvert.allowed_durations_sec, Some(vec![30]));
        assert!(!cvert.supports_vocals);
        assert!(!cvert.supports_reference_audio);

        let (ep, model) = build_gemini_lyria_endpoint(Some("https://generativelanguage.googleapis.com/v1beta/"), Some("models/lyria-4")).unwrap();
        assert_eq!(ep, "https://generativelanguage.googleapis.com/v1beta/models/lyria-4:generateContent");
        assert_eq!(model, "lyria-4");

        let vocal_req = GenerateTrackRequest {
            prompt: "Sunset indie pop".into(),
            lyrics: Some("[Verse]\nGolden sky".into()),
            negative_prompt: Some("heavy metal".into()),
            genre: "pop".into(),
            mood: "warm".into(),
            bpm: 118,
            duration_sec: 120,
            voice: "female".into(),
            vocal_language: "en".into(),
            voiceover_safe: false,
            seed: 7,
            demo_fallback: false,
            musical_key: Some("A major".into()),
            reference_audio_path: None,
            style_strength: Some(0.8),
            sections_prompt: None,
            generation_mode: "generate".into(),
            source_audio_path: None,
            inpaint_start_sec: None,
            inpaint_end_sec: None,
            energy_level: Some(3),
            role_hint: None,
            idempotency_key: None,
        };
        let payload = build_gemini_lyria_payload(&vocal_req, "lyria-4", Some(("audio/wav", "QUJD")));
        let txt = payload["contents"][0]["parts"][0]["text"].as_str().unwrap();
        assert!(txt.contains("120 seconds"));
        assert!(txt.contains("118 BPM"));
        assert!(txt.contains("A major"));
        assert!(txt.contains("Golden sky"));
        assert!(txt.contains("Avoid: heavy metal"));
        assert!(txt.contains("similarity target: 80%"));
        assert_eq!(payload["contents"][0]["parts"][1]["inlineData"]["mimeType"], "audio/wav");
        assert_eq!(payload["contents"][0]["parts"][1]["inlineData"]["data"], "QUJD");

        let mut inst_req = vocal_req.clone();
        inst_req.voice = "instrumental".into();
        let inst_payload = build_gemini_lyria_payload(&inst_req, "lyria-3-clip-preview", None);
        let inst_txt = inst_payload["contents"][0]["parts"][0]["text"].as_str().unwrap();
        assert!(inst_txt.contains("Instrumental only"));
        assert!(!inst_txt.contains("Target duration:"));
        assert!(inst_payload["contents"][0]["parts"].get(1).is_none());

        // Parse inlineData (camelCase), inline_data (snake_case), and Interactions outputs[]
        let fake_mp3 = b"ID3\x03\x00\x00\x00\x00\x00\x00";
        let fake_b64 = base64::engine::general_purpose::STANDARD.encode(fake_mp3);
        let resp_camel = json!({
            "candidates": [{
                "content": {
                    "parts": [
                        { "text": "Song plan" },
                        { "inlineData": { "mimeType": "audio/mpeg", "data": fake_b64 } }
                    ]
                }
            }]
        });
        let (bytes, fmt) = parse_gemini_lyria_response(&resp_camel).unwrap();
        assert_eq!(bytes, fake_mp3);
        assert_eq!(fmt, "mp3");

        let resp_snake = json!({
            "candidates": [{
                "content": {
                    "parts": [
                        { "inline_data": { "mime_type": "audio/wav", "data": fake_b64 } }
                    ]
                }
            }]
        });
        let (bytes2, _) = parse_gemini_lyria_response(&resp_snake).unwrap();
        assert_eq!(bytes2, fake_mp3);

        let resp_inter = json!({
            "outputs": [
                { "type": "text", "text": "Lyrics" },
                { "type": "audio", "mime_type": "audio/mpeg", "data": fake_b64 }
            ]
        });
        let (bytes3, fmt3) = parse_gemini_lyria_response(&resp_inter).unwrap();
        assert_eq!(bytes3, fake_mp3);
        assert_eq!(fmt3, "mp3");

        let resp_blocked = json!({
            "promptFeedback": { "blockReason": "SAFETY" },
            "candidates": [{ "finishReason": "SAFETY", "content": { "parts": [{ "text": "Blocked" }] } }]
        });
        let err = parse_gemini_lyria_response(&resp_blocked).unwrap_err();
        assert!(err.contains("SAFETY"));

        // effective_capabilities_for_provider overrides & cloud guard
        let cloud = effective_capabilities_for_provider(
            &ProviderKind::LocaliosoundCloud,
            Some("ace-step-1.5-xl-turbo"),
            Some("https://localiosound.com"),
            r#"{"max_duration_sec": 900}"#,
            None,
        );
        assert_eq!(cloud.duration_mode, "fixed_list");
        assert_eq!(cloud.allowed_durations_sec, Some(vec![15, 30]));
        assert_eq!(cloud.max_duration_sec, 30);

        let custom = effective_capabilities_for_provider(
            &ProviderKind::CustomHttp,
            Some("my-model"),
            Some("https://api.example.com"),
            r#"{"max_duration_sec": 1500}"#,
            None,
        );
        assert_eq!(custom.max_duration_sec, 1500);
        let custom_clamped = effective_capabilities_for_provider(
            &ProviderKind::CustomHttp,
            Some("my-model"),
            Some("https://api.example.com"),
            r#"{"max_duration_sec": 9999}"#,
            None,
        );
        assert_eq!(custom_clamped.max_duration_sec, 1800);
    }
}
