use crate::db::LlmConfigRecord;
use crate::providers::security::validate_provider_url;
use crate::providers::types::ConnectionTestResult;
use crate::secrets::redact_secrets;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuggestedMetadata {
    pub title_en: String,
    pub title_cs: String,
    pub genre: String,
    pub mood: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedCliAgent {
    pub kind: String,
    pub label: String,
    pub binary_name: String,
    pub found: bool,
    pub resolved_path: Option<String>,
    pub version: Option<String>,
    pub recommended_model: String,
    pub subscription_hint_en: String,
    pub subscription_hint_cs: String,
    pub install_hint: String,
}

fn is_local_llm(kind: &str) -> bool {
    matches!(kind, "ollama" | "lm_studio")
}

pub fn is_cli_agent_llm(kind: &str) -> bool {
    matches!(kind, "cli_antigravity" | "cli_gemini" | "cli_claude" | "cli_codex")
}

fn expected_cli_binary(kind: &str) -> Option<&'static str> {
    match kind {
        "cli_antigravity" => Some("agy"),
        "cli_gemini" => Some("gemini"),
        "cli_claude" => Some("claude"),
        "cli_codex" => Some("codex"),
        _ => None,
    }
}

fn extra_cli_search_dirs() -> Vec<PathBuf> {
    let mut dirs_out: Vec<PathBuf> = Vec::new();
    if let Ok(path_var) = std::env::var("PATH") {
        for p in std::env::split_paths(&path_var) {
            if !p.as_os_str().is_empty() {
                dirs_out.push(p);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        dirs_out.push(PathBuf::from("/opt/homebrew/bin"));
        dirs_out.push(PathBuf::from("/usr/local/bin"));
        dirs_out.push(PathBuf::from(
            "/Applications/Antigravity.app/Contents/Resources/app/bin",
        ));
    }
    #[cfg(target_os = "linux")]
    {
        dirs_out.push(PathBuf::from("/usr/local/bin"));
        dirs_out.push(PathBuf::from("/usr/bin"));
    }
    if let Some(home) = dirs::home_dir() {
        dirs_out.push(home.join(".local").join("bin"));
        dirs_out.push(home.join(".npm-global").join("bin"));
        dirs_out.push(home.join(".cargo").join("bin"));
        dirs_out.push(home.join(".bun").join("bin"));
        dirs_out.push(home.join(".volta").join("bin"));
        // Common nvm current/versions paths
        let nvm_versions = home.join(".nvm").join("versions").join("node");
        if let Ok(entries) = std::fs::read_dir(nvm_versions) {
            for ent in entries.flatten() {
                let b = ent.path().join("bin");
                if b.is_dir() {
                    dirs_out.push(b);
                }
            }
        }
    }
    dirs_out
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|m| (m.permissions().mode() & 0o111) != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Validates and resolves the local CLI agent binary path without ever invoking a shell.
pub fn resolve_cli_agent_binary(kind: &str, custom_path: Option<&str>) -> Result<PathBuf, String> {
    let expected = expected_cli_binary(kind)
        .ok_or_else(|| format!("Unsupported CLI agent kind '{kind}'."))?;

    if let Some(raw) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        // Guard against URLs accidentally left over from HTTP templates
        if raw.starts_with("http://") || raw.starts_with("https://") {
            return resolve_cli_agent_binary(kind, None);
        }
        let candidate = PathBuf::from(raw);
        let fname = candidate
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let expected_lower = expected.to_ascii_lowercase();
        let matches_expected = fname == expected_lower
            || fname == format!("{expected_lower}.exe")
            || fname == format!("{expected_lower}.cmd")
            || fname == format!("{expected_lower}.mjs")
            || fname.starts_with(&format!("{expected_lower}-"));
        if !matches_expected {
            return Err(format!(
                "Security check: custom path for '{kind}' must point to the '{expected}' CLI executable."
            ));
        }
        if !is_executable_file(&candidate) {
            return Err(format!(
                "CLI executable not found or not executable at '{}'.",
                candidate.display()
            ));
        }
        return Ok(candidate);
    }

    let names: Vec<String> = if cfg!(target_os = "windows") {
        vec![
            format!("{expected}.cmd"),
            format!("{expected}.exe"),
            expected.to_string(),
        ]
    } else {
        vec![expected.to_string()]
    };

    for dir in extra_cli_search_dirs() {
        for name in &names {
            let candidate = dir.join(name);
            if is_executable_file(&candidate) {
                return Ok(candidate);
            }
        }
    }

    Err(format!(
        "CLI '{expected}' nebylo nalezeno v PATH. Nainstalujte ho a přihlaste se, nebo zadejte přesnou cestu k binárce."
    ))
}

fn build_augmented_path() -> String {
    let mut parts: Vec<PathBuf> = extra_cli_search_dirs();
    // Deduplicate while preserving order
    let mut unique: Vec<PathBuf> = Vec::new();
    for p in parts.drain(..) {
        if !unique.contains(&p) {
            unique.push(p);
        }
    }
    std::env::join_paths(unique)
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|_| std::env::var("PATH").unwrap_or_default())
}

async fn probe_cli_version(bin: &Path) -> Option<String> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.arg("--version")
        .env("PATH", build_augmented_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);

    let out = tokio::time::timeout(Duration::from_secs(6), cmd.output())
        .await
        .ok()?
        .ok()?;
    let combined = if !out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stdout).to_string()
    } else {
        String::from_utf8_lossy(&out.stderr).to_string()
    };
    let line = combined.lines().find(|l| !l.trim().is_empty())?.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.chars().take(80).collect())
    }
}

pub async fn detect_cli_agents() -> Vec<DetectedCliAgent> {
    let specs = [
        (
            "cli_antigravity",
            "Google Antigravity CLI (agy)",
            "agy",
            "gemini-4-neon",
            "Included with Google AI Pro / Ultra (Neon, Carbon, Hydrogen)",
            "Součást Google AI Pro / Ultra (Gemini 4 Neon, Carbon, Hydrogen)",
            "Install Antigravity CLI (`agy`) and sign in with your Google AI Pro account.",
        ),
        (
            "cli_gemini",
            "Google Gemini CLI (gemini)",
            "gemini",
            "gemini-2.5-pro",
            "Included with Google AI Pro / Google Account quota",
            "Součást Google AI Pro / Google účtu (vyšší limity)",
            "npm install -g @google/gemini-cli && gemini",
        ),
        (
            "cli_claude",
            "Claude Code CLI (claude)",
            "claude",
            "sonnet",
            "Uses your personal Claude Pro / Max CLI login locally",
            "Využívá lokální přihlášení Claude Pro / Max bez extra API klíče",
            "brew install --cask claude-code (or npm i -g @anthropic-ai/claude-code) && claude",
        ),
        (
            "cli_codex",
            "OpenAI Codex CLI (codex)",
            "codex",
            "gpt-5.4",
            "Uses your personal ChatGPT Plus / Pro Codex CLI login locally",
            "Využívá lokální přihlášení ChatGPT Plus / Pro bez extra API klíče",
            "npm install -g @openai/codex && codex",
        ),
    ];

    let mut out = Vec::with_capacity(specs.len());
    for (kind, label, bin_name, rec_model, hint_en, hint_cs, install_hint) in specs {
        let resolved = resolve_cli_agent_binary(kind, None).ok();
        let version = match &resolved {
            Some(path) => probe_cli_version(path).await,
            None => None,
        };
        out.push(DetectedCliAgent {
            kind: kind.to_string(),
            label: label.to_string(),
            binary_name: bin_name.to_string(),
            found: resolved.is_some(),
            resolved_path: resolved.map(|p| p.to_string_lossy().to_string()),
            version,
            recommended_model: rec_model.to_string(),
            subscription_hint_en: hint_en.to_string(),
            subscription_hint_cs: hint_cs.to_string(),
            install_hint: install_hint.to_string(),
        });
    }
    out
}

async fn run_cli_agent_completion(
    cfg: &LlmConfigRecord,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<String, String> {
    let bin = resolve_cli_agent_binary(&cfg.kind, cfg.base_url.as_deref())?;
    let model = cfg
        .model_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("default"));
    let combined_prompt = format!(
        "SYSTEM INSTRUCTIONS:\n{system_prompt}\n\nUSER REQUEST:\n{user_prompt}"
    );

    let mut cmd = tokio::process::Command::new(&bin);
    cmd.env("PATH", build_augmented_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);

    match cfg.kind.as_str() {
        "cli_claude" => {
            cmd.arg("-p")
                .arg("--output-format")
                .arg("text")
                .arg("--no-session-persistence")
                .arg("--disallowedTools")
                .arg("Bash,Edit,Write,MultiEdit,WebFetch,WebSearch,NotebookEdit");
            if let Some(m) = model {
                cmd.arg("--model").arg(m);
            }
            if !system_prompt.trim().is_empty() {
                cmd.arg("--append-system-prompt").arg(system_prompt);
            }
            cmd.arg(user_prompt);
        }
        "cli_codex" => {
            cmd.arg("exec")
                .arg("--skip-git-repo-check")
                .arg("--sandbox")
                .arg("read-only");
            if let Some(m) = model {
                cmd.arg("--model").arg(m);
            }
            cmd.arg(&combined_prompt);
        }
        "cli_gemini" => {
            cmd.arg("-p").arg(&combined_prompt);
            if let Some(m) = model {
                cmd.arg("-m").arg(m);
            }
        }
        "cli_antigravity" => {
            cmd.arg("-p").arg(&combined_prompt);
            if let Some(m) = model {
                cmd.arg("--model").arg(m);
            }
        }
        other => return Err(format!("Unsupported CLI agent kind: {other}")),
    }

    let output = tokio::time::timeout(Duration::from_secs(120), cmd.output())
        .await
        .map_err(|_| {
            format!(
                "CLI agent '{}' timed out after 120s. Verify you are signed in interactively in your terminal.",
                cfg.name
            )
        })?
        .map_err(|e| format!("Failed to launch CLI agent '{}': {e}", cfg.name))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        let snippet: String = if !stderr.is_empty() {
            stderr.chars().take(300).collect()
        } else {
            stdout.chars().take(300).collect()
        };
        return Err(format!(
            "CLI agent '{}' failed (exit {:?}): {}",
            cfg.name,
            output.status.code(),
            snippet
        ));
    }

    if stdout.is_empty() {
        return Err(format!(
            "CLI agent '{}' returned empty output. Check CLI login status.",
            cfg.name
        ));
    }

    Ok(stdout)
}

pub async fn test_llm_connection(
    http: &reqwest::Client,
    cfg: &LlmConfigRecord,
    secret: Option<&str>,
) -> ConnectionTestResult {
    let start = Instant::now();
    if is_cli_agent_llm(&cfg.kind) {
        return match resolve_cli_agent_binary(&cfg.kind, cfg.base_url.as_deref()) {
            Ok(bin) => match probe_cli_version(&bin).await {
                Some(ver) => ConnectionTestResult {
                    ok: true,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(0),
                    message: format!("CLI ready: {ver} ({})", bin.display()),
                },
                None => ConnectionTestResult {
                    ok: true,
                    latency_ms: start.elapsed().as_millis(),
                    status_code: Some(0),
                    message: format!("CLI found at {} (ensure you are logged in)", bin.display()),
                },
            },
            Err(e) => ConnectionTestResult {
                ok: false,
                latency_ms: start.elapsed().as_millis(),
                status_code: None,
                message: e,
            },
        };
    }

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
    if is_cli_agent_llm(&cfg.kind) {
        return run_cli_agent_completion(cfg, system_prompt, user_prompt).await;
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_agent_rejects_arbitrary_binary_override() {
        let err = resolve_cli_agent_binary("cli_claude", Some("/bin/sh")).unwrap_err();
        assert!(err.contains("Security check"));
        let err2 = resolve_cli_agent_binary("cli_codex", Some("/usr/bin/curl")).unwrap_err();
        assert!(err2.contains("Security check"));
    }

    #[test]
    fn identifies_cli_agent_kinds() {
        assert!(is_cli_agent_llm("cli_antigravity"));
        assert!(is_cli_agent_llm("cli_gemini"));
        assert!(is_cli_agent_llm("cli_claude"));
        assert!(is_cli_agent_llm("cli_codex"));
        assert!(!is_cli_agent_llm("ollama"));
        assert!(!is_cli_agent_llm("openai"));
    }
}
