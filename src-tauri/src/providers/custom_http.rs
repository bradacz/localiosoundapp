use crate::providers::security::validate_provider_url;
use crate::providers::types::{ConnectionTestResult, GenerateTrackOutput, GenerateTrackRequest};
use crate::secrets::redact_secrets;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CustomHttpConfig {
    pub mode: Option<String>, // sync_binary | sync_json | async_poll
    pub auth_type: Option<String>, // bearer | header | basic | query | none
    pub auth_header_name: Option<String>,
    pub auth_query_param: Option<String>,
    pub health_url: Option<String>,
    pub submit_url: Option<String>,
    pub status_url_template: Option<String>,
    pub body_template: Option<String>,
    pub job_id_path: Option<String>,
    pub status_path: Option<String>,
    pub done_values: Option<Vec<String>>,
    pub failed_values: Option<Vec<String>>,
    pub audio_url_path: Option<String>,
    pub audio_base64_path: Option<String>,
    pub poll_interval_ms: Option<u64>,
    pub max_poll_attempts: Option<u32>,
    pub is_local: Option<bool>,
    pub balance_url: Option<String>,
    pub balance_path: Option<String>,
    pub balance_unit: Option<String>,
}

pub fn render_template(template: &str, req: &GenerateTrackRequest, job_id: Option<&str>) -> String {
    let mut out = template.to_string();
    let escape = |s: &str| {
        serde_json::to_string(s)
            .unwrap_or_else(|_| "\"\"".to_string())
            .trim_matches('"')
            .to_string()
    };
    out = out.replace("{{prompt}}", &escape(&req.prompt));
    out = out.replace("{{lyrics}}", &escape(req.lyrics.as_deref().unwrap_or("")));
    out = out.replace("{{negative_prompt}}", &escape(req.negative_prompt.as_deref().unwrap_or("")));
    out = out.replace("{{genre}}", &escape(&req.genre));
    out = out.replace("{{mood}}", &escape(&req.mood));
    out = out.replace("{{voice}}", &escape(&req.voice));
    out = out.replace("{{vocal_language}}", &escape(&req.vocal_language));
    out = out.replace("{{duration_sec}}", &req.duration_sec.to_string());
    out = out.replace("{{bpm}}", &req.bpm.to_string());
    out = out.replace("{{seed}}", &req.seed.to_string());
    out = out.replace("{{musical_key}}", &escape(req.musical_key.as_deref().unwrap_or("")));
    out = out.replace("{{sections_prompt}}", &escape(req.sections_prompt.as_deref().unwrap_or("")));
    out = out.replace("{{generation_mode}}", &escape(&req.generation_mode));
    if let Some(ss) = req.style_strength {
        out = out.replace("{{style_strength}}", &ss.to_string());
    }
    if let Some(jid) = job_id {
        out = out.replace("{{job_id}}", &escape(jid));
    }
    out
}

pub fn extract_json_path<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = root;
    for segment in path.trim().split('.') {
        if segment.is_empty() {
            continue;
        }
        if let Some(bracket_start) = segment.find('[') {
            let field = &segment[..bracket_start];
            if !field.is_empty() {
                cur = cur.get(field)?;
            }
            let rest = &segment[bracket_start..];
            for part in rest.split('[').skip(1) {
                let idx_str = part.trim_end_matches(']');
                let idx: usize = idx_str.parse().ok()?;
                cur = cur.as_array()?.get(idx)?;
            }
        } else {
            cur = cur.get(segment)?;
        }
    }
    Some(cur)
}

fn apply_auth(
    mut builder: reqwest::RequestBuilder,
    cfg: &CustomHttpConfig,
    secret: Option<&str>,
) -> reqwest::RequestBuilder {
    let Some(token) = secret.filter(|s| !s.trim().is_empty()) else {
        return builder;
    };
    match cfg.auth_type.as_deref().unwrap_or("bearer") {
        "none" => builder,
        "header" => {
            let name = cfg.auth_header_name.as_deref().unwrap_or("X-Api-Key");
            builder = builder.header(name, token);
            builder
        }
        "basic" => builder.header("Authorization", format!("Basic {token}")),
        "query" => {
            let key = cfg.auth_query_param.as_deref().unwrap_or("api_key");
            builder.query(&[(key, token)])
        }
        _ => builder.bearer_auth(token),
    }
}

pub async fn test_custom_http(
    http: &reqwest::Client,
    base_url: Option<&str>,
    cfg: &CustomHttpConfig,
    secret: Option<&str>,
    allowed_host: Option<&str>,
) -> ConnectionTestResult {
    let start = Instant::now();
    let target = cfg
        .health_url
        .as_deref()
        .or(cfg.submit_url.as_deref())
        .or(base_url)
        .unwrap_or("");
    let is_local = cfg.is_local.unwrap_or(false);
    let url = match validate_provider_url(target, is_local, allowed_host) {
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

    let req = apply_auth(http.get(url), cfg, secret).timeout(Duration::from_secs(10));
    match req.send().await {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let message = if code == 405 {
                "Server reachable (HTTP 405 on GET — POST generation endpoint not verified).".to_string()
            } else {
                format!("HTTP {code}")
            };
            ConnectionTestResult {
                ok: resp.status().is_success() || code == 405,
                latency_ms: start.elapsed().as_millis(),
                status_code: Some(code),
                message,
            }
        }
        Err(e) => {
            let safe = secret.map(|s| redact_secrets(&e.to_string(), &[s])).unwrap_or_else(|| e.to_string());
            ConnectionTestResult {
                ok: false,
                latency_ms: start.elapsed().as_millis(),
                status_code: None,
                message: format!("Spojení selhalo: {safe}"),
            }
        }
    }
}

pub async fn execute_custom_http(
    http: &reqwest::Client,
    base_url: Option<&str>,
    model_id: Option<&str>,
    cfg: &CustomHttpConfig,
    secret: Option<&str>,
    allowed_host: Option<&str>,
    req: &GenerateTrackRequest,
) -> Result<GenerateTrackOutput, String> {
    let is_local = cfg.is_local.unwrap_or(false);
    let submit_target = cfg
        .submit_url
        .as_deref()
        .or(base_url)
        .ok_or_else(|| "Custom HTTP provider requires submit_url or base_url.".to_string())?;
    let submit_url = validate_provider_url(submit_target, is_local, allowed_host)?;

    let default_body = r#"{"prompt":"{{prompt}}","lyrics":"{{lyrics}}","duration_sec":{{duration_sec}},"bpm":{{bpm}},"seed":{{seed}}}"#;
    let body_str = render_template(cfg.body_template.as_deref().unwrap_or(default_body), req, None);
    let body_json: Value = serde_json::from_str(&body_str)
        .map_err(|e| format!("Rendered request JSON is invalid: {e}"))?;

    let mut req_builder = apply_auth(http.post(submit_url).json(&body_json), cfg, secret);
    if let Some(idem) = req.idempotency_key.as_deref().filter(|s| !s.trim().is_empty()) {
        req_builder = req_builder.header("Idempotency-Key", idem);
    }
    let resp = req_builder
        .send()
        .await
        .map_err(|e| {
            let safe = secret.map(|s| redact_secrets(&e.to_string(), &[s])).unwrap_or_else(|| e.to_string());
            format!("HTTP request failed: {safe}")
        })?;

    if !resp.status().is_success() {
        return Err(format!("Provider returned HTTP {}", resp.status().as_u16()));
    }

    let mode = cfg.mode.as_deref().unwrap_or("sync_json");
    let model_rev = model_id.unwrap_or("custom-http").to_string();

    if mode == "sync_binary" {
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("audio/wav")
            .to_ascii_lowercase();
        let format = if ct.contains("flac") {
            "flac"
        } else if ct.contains("mpeg") || ct.contains("mp3") {
            "mp3"
        } else {
            "wav"
        };
        let bytes = resp.bytes().await.map_err(super::generation_response_error)?.to_vec();
        let detected = crate::audio::sniff_audio_format(&bytes).unwrap_or(format);
        return Ok(GenerateTrackOutput {
            bytes,
            audio_format: detected.to_string(),
            model_revision: model_rev,
            external_job_id: None,
            is_demo: false,
        });
    }

    let json: Value = resp.json().await.map_err(super::generation_response_error)?;

    if mode == "async_poll" {
        let job_path = cfg.job_id_path.as_deref().unwrap_or("id");
        let job_id = extract_json_path(&json, job_path)
            .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| Some(v.to_string())))
            .ok_or_else(|| format!("Job ID not found at '{job_path}'."))?;

        let status_tmpl = cfg
            .status_url_template
            .as_deref()
            .ok_or_else(|| "async_poll mode requires status_url_template.".to_string())?;
        let status_url_str = render_template(status_tmpl, req, Some(&job_id));
        let status_url = validate_provider_url(&status_url_str, is_local, allowed_host)?;

        let status_path = cfg.status_path.as_deref().unwrap_or("status");
        let done_values = cfg
            .done_values
            .clone()
            .unwrap_or_else(|| vec!["completed".into(), "succeeded".into(), "done".into(), "ready".into()]);
        let failed_values = cfg
            .failed_values
            .clone()
            .unwrap_or_else(|| vec!["failed".into(), "error".into(), "cancelled".into()]);
        let interval = Duration::from_millis(cfg.poll_interval_ms.unwrap_or(1500).clamp(500, 10_000));
        let max_attempts = cfg.max_poll_attempts.unwrap_or(120).clamp(1, 300);

        for _ in 0..max_attempts {
            tokio::time::sleep(interval).await;
            let poll_resp = apply_auth(http.get(status_url.clone()), cfg, secret)
                .send()
                .await
                .map_err(|e| format!("Polling failed: {e}"))?;
            if !poll_resp.status().is_success() {
                return Err(format!("Polling returned HTTP {}", poll_resp.status().as_u16()));
            }
            let last_json: Value = poll_resp.json().await.map_err(super::generation_response_error)?;
            let state = extract_json_path(&last_json, status_path)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if done_values.iter().any(|d| d.to_ascii_lowercase() == state) {
                return extract_audio_from_json(http, &last_json, cfg, model_rev, Some(job_id)).await;
            }
            if failed_values.iter().any(|f| f.to_ascii_lowercase() == state) {
                return Err(format!("Remote job ended with status '{state}'."));
            }
        }
        return Err("Polling timed out before completion.".to_string());
    }

    extract_audio_from_json(http, &json, cfg, model_rev, None).await
}

async fn extract_audio_from_json(
    http: &reqwest::Client,
    json: &Value,
    cfg: &CustomHttpConfig,
    model_revision: String,
    external_job_id: Option<String>,
) -> Result<GenerateTrackOutput, String> {
    if let Some(b64_path) = cfg.audio_base64_path.as_deref().filter(|s| !s.trim().is_empty()) {
        if let Some(b64) = extract_json_path(json, b64_path).and_then(|v| v.as_str()) {
            let clean = b64.split(',').next_back().unwrap_or(b64);
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(clean)
                .map_err(|e| format!("Invalid base64 audio: {e}"))?;
            let detected = crate::audio::sniff_audio_format(&bytes).unwrap_or("wav");
            return Ok(GenerateTrackOutput {
                bytes,
                audio_format: detected.to_string(),
                model_revision,
                external_job_id,
                is_demo: false,
            });
        }
    }

    let url_path = cfg.audio_url_path.as_deref().unwrap_or("audio_url");
    let audio_url = extract_json_path(json, url_path)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("Audio URL not found at '{url_path}'."))?;

    let valid_audio_url = validate_provider_url(audio_url, cfg.is_local.unwrap_or(false), None)?;
    let resp = http
        .get(valid_audio_url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading audio URL: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Audio download returned HTTP {}", resp.status().as_u16()));
    }
    let format = if audio_url.to_ascii_lowercase().contains(".flac") {
        "flac"
    } else if audio_url.to_ascii_lowercase().contains(".mp3") {
        "mp3"
    } else {
        "wav"
    };
    let bytes = resp.bytes().await.map_err(super::generation_response_error)?.to_vec();
    let detected = crate::audio::sniff_audio_format(&bytes).unwrap_or(format);
    Ok(GenerateTrackOutput {
        bytes,
        audio_format: detected.to_string(),
        model_revision,
        external_job_id,
        is_demo: false,
    })
}

pub fn extract_balance_value(root: &Value, path: &str) -> Option<f64> {
    let val = extract_json_path(root, path)?;
    val.as_f64()
        .or_else(|| val.as_i64().map(|n| n as f64))
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

pub async fn fetch_custom_http_balance(
    http: &reqwest::Client,
    cfg: &CustomHttpConfig,
    secret: Option<&str>,
    allowed_host: Option<&str>,
) -> Result<(f64, String), String> {
    let raw_url = cfg
        .balance_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Chybí balance_url v konfiguraci providera.".to_string())?;
    let path = cfg
        .balance_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Chybí balance_path v konfiguraci providera.".to_string())?;
    let valid_url = validate_provider_url(raw_url, cfg.is_local.unwrap_or(false), allowed_host)?;
    let req = apply_auth(http.get(valid_url).timeout(Duration::from_secs(10)), cfg, secret);
    let resp = req
        .send()
        .await
        .map_err(|e| {
            secret
                .map(|s| redact_secrets(&e.to_string(), &[s]))
                .unwrap_or_else(|| e.to_string())
        })?;
    if !resp.status().is_success() {
        return Err(format!("Balance endpoint vrátil HTTP {}", resp.status().as_u16()));
    }
    let body: Value = resp.json().await.map_err(|e| format!("Neplatný JSON z balance_url: {e}"))?;
    let amount = extract_balance_value(&body, path)
        .ok_or_else(|| format!("Pole '{path}' nebylo nalezeno nebo není číslo."))?;
    let unit = cfg
        .balance_unit
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("credits")
        .to_string();
    Ok((amount, unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_template_and_extracts_nested_json_paths() {
        let req = GenerateTrackRequest {
            prompt: "1920s \"silent\" film".into(),
            lyrics: Some("[Chorus]\nShine on".into()),
            negative_prompt: None,
            genre: "jazz".into(),
            mood: "warm".into(),
            bpm: 108,
            duration_sec: 45,
            voice: "female".into(),
            vocal_language: "en".into(),
            voiceover_safe: true,
            seed: 99,
            demo_fallback: false,
            musical_key: Some("A minor".into()),
            reference_audio_path: None,
            style_strength: Some(0.75),
            sections_prompt: None,
            generation_mode: "generate".into(),
            source_audio_path: None,
            inpaint_start_sec: None,
            inpaint_end_sec: None,
            energy_level: Some(3),
            role_hint: Some("main".into()),
            idempotency_key: None,
        };
        let rendered = render_template(
            r#"{"prompt":"{{prompt}}","dur":{{duration_sec}},"bpm":{{bpm}},"job":"{{job_id}}"}"#,
            &req,
            Some("job_123"),
        );
        let parsed: Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(parsed["prompt"], "1920s \"silent\" film");
        assert_eq!(parsed["dur"], 45);
        assert_eq!(parsed["bpm"], 108);
        assert_eq!(parsed["job"], "job_123");

        let sample = serde_json::json!({
            "data": { "outputs": [{ "audio_url": "https://cdn.example.com/a.flac" }] },
            "state": "completed"
        });
        assert_eq!(
            extract_json_path(&sample, "data.outputs[0].audio_url").and_then(|v| v.as_str()),
            Some("https://cdn.example.com/a.flac")
        );
        assert_eq!(
            extract_json_path(&sample, "state").and_then(|v| v.as_str()),
            Some("completed")
        );
    }

    #[test]
    fn extracts_balance_number_and_string() {
        let sample = serde_json::json!({
            "wallet": { "remaining": 128.5 },
            "credits_str": "42"
        });
        assert_eq!(extract_balance_value(&sample, "wallet.remaining"), Some(128.5));
        assert_eq!(extract_balance_value(&sample, "credits_str"), Some(42.0));
        assert_eq!(extract_balance_value(&sample, "wallet.missing"), None);
    }
}
