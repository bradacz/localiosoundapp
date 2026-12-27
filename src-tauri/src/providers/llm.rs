use crate::db::LlmConfigRecord;
use crate::providers::security::validate_provider_url;
use crate::providers::types::ConnectionTestResult;
use crate::secrets::redact_secrets;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuggestedMetadata {
    pub title_en: String,
    pub title_cs: String,
    pub genre: String,
    pub mood: String,
    pub tags: Vec<String>,
}

fn is_local_llm(kind: &str) -> bool {
    matches!(kind, "ollama" | "lm_studio")
}

pub async fn test_llm_connection(
    http: &reqwest::Client,
    cfg: &LlmConfigRecord,
    secret: Option<&str>,
) -> ConnectionTestResult {
    let start = Instant::now();
    let local = is_local_llm(&cfg.kind);
    let base = cfg.base_url.as_deref().unwrap_or(match cfg.kind.as_str() {
        "ollama" => "http://127.0.0.1:11434",
        "lm_studio" => "http://127.0.0.1:1234",
        "anthropic" => "https://api.anthropic.com",
        "google_gemini" => "https://generativelanguage.googleapis.com",
        _ => "https://api.openai.com",
    });

    let probe_url = match cfg.kind.as_str() {
        "ollama" => format!("{}/api/tags", base.trim_end_matches('/')),
        "anthropic" => format!("{}/v1/models", base.trim_end_matches('/')),
        "google_gemini" => format!("{}/v1beta/models", base.trim_end_matches('/')),
        _ => format!("{}/v1/models", base.trim_end_matches('/')),
    };

    let url = match validate_provider_url(&probe_url, local, cfg.allowed_host.as_deref()) {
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
        req = match cfg.kind.as_str() {
            "anthropic" => req.header("x-api-key", key).header("anthropic-version", "2023-06-01"),
            "google_gemini" => req.header("x-goog-api-key", key),
            _ => req.bearer_auth(key),
        };
    }

    match req.send().await {
        Ok(resp) => {
            let code = resp.status().as_u16();
            ConnectionTestResult {
                ok: resp.status().is_success(),
                latency_ms: start.elapsed().as_millis(),
                status_code: Some(code),
                message: format!("HTTP {code}"),
            }
        }
        Err(e) => {
            let safe = secret.map(|s| redact_secrets(&e.to_string(), &[s])).unwrap_or_else(|| e.to_string());
            ConnectionTestResult {
                ok: false,
                latency_ms: start.elapsed().as_millis(),
                status_code: None,
                message: format!("LLM nedostupný: {safe}"),
            }
        }
    }
}

pub async fn run_llm_completion(
    http: &reqwest::Client,
    cfg: &LlmConfigRecord,
    secret: Option<&str>,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<String, String> {
    let local = is_local_llm(&cfg.kind);
    let model = cfg.model_id.as_deref().unwrap_or("qwen2.5:7b");
    let base = cfg.base_url.as_deref().unwrap_or(match cfg.kind.as_str() {
        "ollama" => "http://127.0.0.1:11434",
        "lm_studio" => "http://127.0.0.1:1234",
        "anthropic" => "https://api.anthropic.com",
        "google_gemini" => "https://generativelanguage.googleapis.com",
        _ => "https://api.openai.com",
    }).trim_end_matches('/');

    match cfg.kind.as_str() {
        "ollama" => {
            let url = validate_provider_url(&format!("{base}/api/chat"), local, cfg.allowed_host.as_deref())?;
            let resp = http
                .post(url)
                .json(&json!({
                    "model": model,
                    "stream": false,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_prompt }
                    ]
                }))
                .send()
                .await
                .map_err(|e| format!("Ollama error: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Ollama HTTP {}", resp.status().as_u16()));
            }
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            body["message"]["content"]
                .as_str()
                .map(|s| s.trim().to_string())
                .ok_or_else(|| "Ollama returned empty response.".to_string())
        }
        "anthropic" => {
            let key = secret.ok_or_else(|| "Chybí Anthropic API klíč v Keychainu.".to_string())?;
            let url = validate_provider_url(&format!("{base}/v1/messages"), false, cfg.allowed_host.as_deref())?;
            let resp = http
                .post(url)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&json!({
                    "model": model,
                    "max_tokens": 1024,
                    "system": system_prompt,
                    "messages": [{ "role": "user", "content": user_prompt }]
                }))
                .send()
                .await
                .map_err(|e| format!("Anthropic error: {}", redact_secrets(&e.to_string(), &[key])))?;
            if !resp.status().is_success() {
                return Err(format!("Anthropic HTTP {}", resp.status().as_u16()));
            }
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            body["content"][0]["text"]
                .as_str()
                .map(|s| s.trim().to_string())
                .ok_or_else(|| "Anthropic returned empty response.".to_string())
        }
        "google_gemini" => {
            let key = secret.ok_or_else(|| "Chybí Gemini API klíč v Keychainu.".to_string())?;
            let url = validate_provider_url(
                &format!("{base}/v1beta/models/{model}:generateContent"),
                false,
                cfg.allowed_host.as_deref(),
            )?;
            let resp = http
                .post(url)
                .header("x-goog-api-key", key)
                .json(&json!({
                    "systemInstruction": { "parts": [{ "text": system_prompt }] },
                    "contents": [{ "parts": [{ "text": user_prompt }] }]
                }))
                .send()
                .await
                .map_err(|e| format!("Gemini error: {}", redact_secrets(&e.to_string(), &[key])))?;
            if !resp.status().is_success() {
                return Err(format!("Gemini HTTP {}", resp.status().as_u16()));
            }
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            body["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .map(|s| s.trim().to_string())
                .ok_or_else(|| "Gemini returned empty response.".to_string())
        }
        _ => {
            let url = validate_provider_url(
                &format!("{base}/v1/chat/completions"),
                local,
                cfg.allowed_host.as_deref(),
            )?;
            let mut req = http.post(url).json(&json!({
                "model": model,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            }));
            if let Some(key) = secret.filter(|s| !s.trim().is_empty()) {
                req = req.bearer_auth(key);
            }
            let resp = req.send().await.map_err(|e| {
                let safe = secret
                    .map(|s| redact_secrets(&e.to_string(), &[s]))
                    .unwrap_or_else(|| e.to_string());
                format!("LLM HTTP error: {safe}")
            })?;
            if !resp.status().is_success() {
                return Err(format!("LLM HTTP {}", resp.status().as_u16()));
            }
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            body["choices"][0]["message"]["content"]
                .as_str()
                .map(|s| s.trim().to_string())
                .ok_or_else(|| "LLM returned empty response.".to_string())
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn enhance_prompt(
    http: &reqwest::Client,
    cfg: &LlmConfigRecord,
    secret: Option<&str>,
    raw_prompt: &str,
    genre: &str,
    mood: &str,
    bpm: i32,
    duration_sec: i32,
    style_context: Option<&str>,
) -> Result<String, String> {
    let sys = if style_context.is_some() {
        "You are a music production prompt engineer. Convert the user's Czech or English description into a crisp, detailed English prompt suitable for AI music generators (ACE-Step, Lyria, Stable Audio). STRICTLY respect the Project Style DNA (key, BPM range, instrumentation, forbidden elements, production character). Return ONLY the prompt text, no quotes or commentary."
    } else {
        "You are a music production prompt engineer. Convert the user's Czech or English description into a crisp, detailed English prompt suitable for AI music generators (ACE-Step, Lyria, Stable Audio). Return ONLY the prompt text, no quotes or commentary."
    };
    let mut usr = format!("Description: {raw_prompt}\nGenre: {genre}\nMood: {mood}\nBPM: {bpm}\nDuration: {duration_sec}s");
    if let Some(ctx) = style_context.filter(|s| !s.trim().is_empty()) {
        usr.push_str(&format!("\n\nProject Style DNA:\n{ctx}"));
    }
    run_llm_completion(http, cfg, secret, sys, &usr).await
}

pub async fn draft_lyrics(
    http: &reqwest::Client,
    cfg: &LlmConfigRecord,
    secret: Option<&str>,
    prompt: &str,
    duration_sec: i32,
    language: &str,
    style_context: Option<&str>,
) -> Result<String, String> {
    let word_limit = if duration_sec == 15 {
        50
    } else if duration_sec == 30 {
        100
    } else {
        ((duration_sec as f64) * 3.4).round().clamp(15.0, 2500.0) as i32
    };
    let sys = format!(
        "Write original singable lyrics in language '{language}' for a {duration_sec}-second track (maximum {word_limit} words). Use section labels like [Intro], [Verse 1], [Chorus], [Outro] on their own lines. Match the project's musical mood and avoid forbidden themes. Return ONLY lyrics."
    );
    let mut usr = prompt.to_string();
    if let Some(ctx) = style_context.filter(|s| !s.trim().is_empty()) {
        usr.push_str(&format!("\n\nProject Style DNA:\n{ctx}"));
    }
    run_llm_completion(http, cfg, secret, &sys, &usr).await
}

pub async fn suggest_metadata(
    http: &reqwest::Client,
    cfg: &LlmConfigRecord,
    secret: Option<&str>,
    prompt: &str,
    genre: &str,
    mood: &str,
    style_context: Option<&str>,
) -> Result<SuggestedMetadata, String> {
    let sys = "Generate neutral catalog metadata for a music track (no client names or emails). Respond ONLY with valid JSON: {\"title_en\":\"...\",\"title_cs\":\"...\",\"genre\":\"...\",\"mood\":\"...\",\"tags\":[\"...\"]}";
    let mut usr = format!("Prompt: {prompt}\nHint genre: {genre}\nHint mood: {mood}");
    if let Some(ctx) = style_context.filter(|s| !s.trim().is_empty()) {
        usr.push_str(&format!("\n\nProject Style DNA:\n{ctx}"));
    }
    let raw = run_llm_completion(http, cfg, secret, sys, &usr).await?;
    let trimmed = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    serde_json::from_str::<SuggestedMetadata>(trimmed)
        .map_err(|e| format!("Could not parse LLM JSON metadata: {e}"))
}
