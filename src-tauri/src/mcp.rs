use crate::ai_assist::propose_smart_cuts;
use crate::db::TakeMetadataUpdate;
use crate::providers::drivers::fetch_provider_credits;
use crate::secrets::{
    get_secret, mask_secret, provider_secret_key, set_secret, voice_engine_secret_key,
    MCP_AUTH_TOKEN_KEY,
};
use crate::voice::{is_local_voice_engine, normalize_speech_text, synthesize_voice_wav, SynthesizeVoiceParams};
use crate::style::SessionStyleDna;
use crate::sync::get_valid_access_token;
use crate::video_studio::build_video_music_plan;
use crate::{
    analyze_take_audio_core, analyze_video_core, apply_mastering_chain_core,
    build_similar_style_seed_core, create_social_cut_core, execute_single_generation,
    import_local_audio_core, recompute_session_style_matches, separate_take_stems_core, AppState,
    CreateCutInput, GenerateInput,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Emitter;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use uuid::Uuid;

pub const DEFAULT_MCP_PORT: u16 = 43118;
pub const MCP_SETTINGS_KEY: &str = "mcp_settings";
pub const MCP_CHANGED_EVENT: &str = "studio://mcp-changed";
pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
const MAX_HTTP_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_LOG_ENTRIES: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct McpSettings {
    pub enabled: bool,
    pub port: u16,
    pub allow_writes: bool,
    pub allow_paid_generation: bool,
    pub max_variants_per_call: i32,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_MCP_PORT,
            allow_writes: true,
            allow_paid_generation: false,
            max_variants_per_call: 2,
        }
    }
}

impl McpSettings {
    pub fn normalized(mut self) -> Self {
        self.port = self.port.clamp(1024, 65535);
        self.max_variants_per_call = self.max_variants_per_call.clamp(1, 4);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpLogEntry {
    pub timestamp: String,
    pub tool: String,
    pub ok: bool,
    pub duration_ms: u64,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpClientSnippet {
    pub id: String,
    pub name: String,
    pub config_path_hint: String,
    pub http_label: String,
    pub http_snippet: String,
    pub stdio_label: String,
    pub stdio_snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpStatusSnapshot {
    pub running: bool,
    pub endpoint_url: String,
    pub exe_path: String,
    pub settings: McpSettings,
    pub token_configured: bool,
    pub masked_token: Option<String>,
    pub tool_count: usize,
    pub clients: Vec<McpClientSnippet>,
    pub recent_logs: Vec<McpLogEntry>,
}

pub struct McpRuntime {
    shutdown_tx: Mutex<Option<watch::Sender<bool>>>,
    active_port: Mutex<Option<u16>>,
    runtime_token: Mutex<Option<String>>,
    logs: Mutex<VecDeque<McpLogEntry>>,
}

impl McpRuntime {
    pub fn new() -> Self {
        Self {
            shutdown_tx: Mutex::new(None),
            active_port: Mutex::new(None),
            runtime_token: Mutex::new(None),
            logs: Mutex::new(VecDeque::new()),
        }
    }

    pub fn set_runtime_token(&self, token: String) {
        if let Ok(mut slot) = self.runtime_token.lock() {
            *slot = Some(token);
        }
    }

    pub fn resolve_token(&self) -> Option<String> {
        if let Ok(slot) = self.runtime_token.lock() {
            if let Some(tok) = slot.as_ref().filter(|s| !s.trim().is_empty()) {
                return Some(tok.clone());
            }
        }
        get_secret(MCP_AUTH_TOKEN_KEY).ok().flatten()
    }

    pub fn push_log(&self, tool: &str, ok: bool, duration_ms: u64, summary: String) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push_front(McpLogEntry {
                timestamp: Utc::now().to_rfc3339(),
                tool: tool.to_string(),
                ok,
                duration_ms,
                summary,
            });
            while logs.len() > MAX_LOG_ENTRIES {
                logs.pop_back();
            }
        }
    }

    pub fn recent_logs(&self) -> Vec<McpLogEntry> {
        self.logs
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn active_port(&self) -> Option<u16> {
        self.active_port.lock().ok().and_then(|g| *g)
    }

    pub fn stop_server(&self) {
        if let Ok(mut tx) = self.shutdown_tx.lock() {
            if let Some(sender) = tx.take() {
                let _ = sender.send(true);
            }
        }
        if let Ok(mut port) = self.active_port.lock() {
            *port = None;
        }
    }

    fn set_running(&self, sender: watch::Sender<bool>, port: u16) {
        if let Ok(mut tx) = self.shutdown_tx.lock() {
            *tx = Some(sender);
        }
        if let Ok(mut p) = self.active_port.lock() {
            *p = Some(port);
        }
    }
}

pub fn load_mcp_settings(state: &AppState) -> McpSettings {
    state
        .db
        .lock()
        .ok()
        .and_then(|g| g.get_setting(MCP_SETTINGS_KEY).ok().flatten())
        .and_then(|raw| serde_json::from_str::<McpSettings>(&raw).ok())
        .unwrap_or_default()
        .normalized()
}

pub fn save_mcp_settings(state: &AppState, settings: &McpSettings) -> Result<(), String> {
    let clean = settings.clone().normalized();
    let raw = serde_json::to_string(&clean).map_err(|e| e.to_string())?;
    state
        .db
        .lock()
        .map_err(|_| "DB lock")?
        .set_setting(MCP_SETTINGS_KEY, &raw)
}

pub fn ensure_mcp_token() -> Result<String, String> {
    if let Some(existing) = get_secret(MCP_AUTH_TOKEN_KEY)? {
        if !existing.trim().is_empty() {
            return Ok(existing);
        }
    }
    regenerate_mcp_token()
}

pub fn regenerate_mcp_token() -> Result<String, String> {
    let token = format!("lsmcp_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    set_secret(MCP_AUTH_TOKEN_KEY, &token)?;
    Ok(token)
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn is_allowed_origin(origin: Option<&str>) -> bool {
    let Some(raw) = origin.map(str::trim).filter(|s| !s.is_empty()) else {
        return true;
    };
    let lower = raw.to_ascii_lowercase();
    lower == "tauri://localhost"
        || lower == "https://tauri.localhost"
        || lower.starts_with("http://127.0.0.1")
        || lower.starts_with("http://localhost")
        || lower.starts_with("http://[::1]")
}

fn current_exe_path_string() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop".to_string())
}

fn escape_toml_basic(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Generates client integration snippets strictly in order:
/// 1. Codex, 2. Antigravity, 3. Claude.
pub fn build_client_configs(port: u16, token: &str, exe_path: &str) -> Vec<McpClientSnippet> {
    let url = format!("http://127.0.0.1:{port}/mcp");
    let exe_toml = escape_toml_basic(exe_path);
    let exe_json = serde_json::to_string(exe_path).unwrap_or_else(|_| format!("\"{exe_path}\""));
    let tok_json = serde_json::to_string(token).unwrap_or_else(|_| format!("\"{token}\""));

    vec![
        McpClientSnippet {
            id: "codex".to_string(),
            name: "Codex".to_string(),
            config_path_hint: "~/.codex/config.toml".to_string(),
            http_label: "Codex CLI / ~/.codex/config.toml (HTTP)".to_string(),
            http_snippet: format!(
                "[mcp_servers.localiosound_studio]\nurl = \"{url}\"\nhttp_headers = {{ Authorization = \"Bearer {token}\" }}\n"
            ),
            stdio_label: "Codex CLI / ~/.codex/config.toml (stdio --mcp)".to_string(),
            stdio_snippet: format!(
                "[mcp_servers.localiosound_studio]\ncommand = \"{exe_toml}\"\nargs = [\"--mcp\"]\n"
            ),
        },
        McpClientSnippet {
            id: "antigravity".to_string(),
            name: "Antigravity".to_string(),
            config_path_hint: "~/.gemini/antigravity/mcp_config.json".to_string(),
            http_label: "Antigravity mcp_config.json (HTTP)".to_string(),
            http_snippet: format!(
                "{{\n  \"mcpServers\": {{\n    \"localiosound-studio\": {{\n      \"serverUrl\": \"{url}\",\n      \"headers\": {{\n        \"Authorization\": \"Bearer {token}\"\n      }}\n    }}\n  }}\n}}"
            ),
            stdio_label: "Antigravity mcp_config.json (stdio --mcp)".to_string(),
            stdio_snippet: format!(
                "{{\n  \"mcpServers\": {{\n    \"localiosound-studio\": {{\n      \"command\": {exe_json},\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}"
            ),
        },
        McpClientSnippet {
            id: "claude".to_string(),
            name: "Claude".to_string(),
            config_path_hint: "Claude Code CLI / claude_desktop_config.json".to_string(),
            http_label: "Claude Code CLI (HTTP)".to_string(),
            http_snippet: format!(
                "claude mcp add --transport http localiosound-studio {url} --header \"Authorization: Bearer {token}\""
            ),
            stdio_label: "Claude Desktop JSON (stdio --mcp)".to_string(),
            stdio_snippet: format!(
                "{{\n  \"mcpServers\": {{\n    \"localiosound-studio\": {{\n      \"command\": {exe_json},\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}"
            ),
        },
    ]
    .into_iter()
    .map(|mut s| {
        // Ensure token placeholder safety if caller passes an empty string
        if token.is_empty() {
            s.http_snippet = s.http_snippet.replace(&tok_json, "\"<YOUR_MCP_TOKEN>\"");
        }
        s
    })
    .collect()
}

pub fn get_status_snapshot(state: &AppState) -> McpStatusSnapshot {
    let settings = load_mcp_settings(state);
    let active_port = state.mcp.active_port();
    let port = active_port.unwrap_or(settings.port);
    let secret = get_secret(MCP_AUTH_TOKEN_KEY).ok().flatten();
    let token_configured = secret.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let masked_token = secret.as_deref().and_then(mask_secret);
    let exe_path = current_exe_path_string();

    McpStatusSnapshot {
        running: active_port.is_some(),
        endpoint_url: format!("http://127.0.0.1:{port}/mcp"),
        exe_path: exe_path.clone(),
        settings,
        token_configured,
        masked_token,
        tool_count: mcp_tool_definitions().len(),
        clients: build_client_configs(port, "<YOUR_MCP_TOKEN>", &exe_path),
        recent_logs: state.mcp.recent_logs(),
    }
}

pub fn get_client_config_with_secret(
    state: &AppState,
    client_id: &str,
) -> Result<McpClientSnippet, String> {
    let token = ensure_mcp_token()?;
    state.mcp.set_runtime_token(token.clone());
    let settings = load_mcp_settings(state);
    let port = state.mcp.active_port().unwrap_or(settings.port);
    let exe_path = current_exe_path_string();
    build_client_configs(port, &token, &exe_path)
        .into_iter()
        .find(|c| c.id == client_id)
        .ok_or_else(|| format!("Unknown MCP client id: {client_id}"))
}

pub async fn update_settings_and_apply(
    state: &AppState,
    settings: McpSettings,
) -> Result<McpStatusSnapshot, String> {
    let clean = settings.normalized();
    if clean.enabled {
        let token = ensure_mcp_token()?;
        state.mcp.set_runtime_token(token);
        let active = state.mcp.active_port();
        if active != Some(clean.port) {
            start_http_server(state.clone(), clean.port).await?;
        }
    } else {
        state.mcp.stop_server();
    }
    save_mcp_settings(state, &clean)?;
    Ok(get_status_snapshot(state))
}

pub fn auto_start_if_enabled(state: AppState) {
    let settings = load_mcp_settings(&state);
    if !settings.enabled {
        return;
    }
    if let Ok(token) = ensure_mcp_token() {
        state.mcp.set_runtime_token(token);
    }
    tauri::async_runtime::spawn(async move {
        if let Err(err) = start_http_server(state.clone(), settings.port).await {
            eprintln!("LocalioSound Studio MCP auto-start failed: {err}");
            state
                .mcp
                .push_log("server", false, 0, format!("Auto-start failed: {err}"));
        }
    });
}

fn emit_mcp_event(state: &AppState, payload: Value) {
    if let Ok(guard) = state.app_handle.lock() {
        if let Some(handle) = guard.as_ref() {
            let _ = handle.emit_to("main", MCP_CHANGED_EVENT, payload);
        }
    }
}

pub async fn start_http_server(state: AppState, port: u16) -> Result<u16, String> {
    state.mcp.stop_server();
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| format!("Cannot bind MCP server on 127.0.0.1:{port}: {e}"))?;
    let bound_port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    state.mcp.set_running(shutdown_tx, bound_port);
    state.mcp.push_log(
        "server",
        true,
        0,
        format!("Listening on http://127.0.0.1:{bound_port}/mcp"),
    );

    let accept_state = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                accepted = listener.accept() => {
                    match accepted {
                        Ok((stream, _)) => {
                            let conn_state = accept_state.clone();
                            tokio::spawn(async move {
                                let _ = handle_http_connection(conn_state, stream).await;
                            });
                        }
                        Err(e) => {
                            eprintln!("MCP accept error: {e}");
                            break;
                        }
                    }
                }
            }
        }
    });
    Ok(bound_port)
}

async fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> Result<(), String> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        body.len()
    );
    stream
        .write_all(header.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    if !body.is_empty() {
        stream.write_all(body).await.map_err(|e| e.to_string())?;
    }
    let _ = stream.flush().await;
    Ok(())
}

async fn handle_http_connection(state: AppState, mut stream: TcpStream) -> Result<(), String> {
    let mut reader = BufReader::new(&mut stream);
    let mut req_line = String::new();
    let n = tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut req_line))
        .await
        .map_err(|_| "Request timeout".to_string())?
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(());
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");

    let mut content_length: usize = 0;
    let mut auth_header: Option<String> = None;
    let mut origin_header: Option<String> = None;

    loop {
        let mut line = String::new();
        let hn = tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut line))
            .await
            .map_err(|_| "Header timeout".to_string())?
            .map_err(|e| e.to_string())?;
        if hn == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match key.as_str() {
                "content-length" => {
                    content_length = val.parse::<usize>().unwrap_or(0);
                }
                "authorization" => {
                    auth_header = Some(val.to_string());
                }
                "origin" => {
                    origin_header = Some(val.to_string());
                }
                _ => {}
            }
        }
    }

    if !is_allowed_origin(origin_header.as_deref()) {
        drop(reader);
        return write_http_response(
            &mut stream,
            "403 Forbidden",
            "application/json",
            br#"{"error":"Origin not allowed"}"#,
        )
        .await;
    }

    if content_length > MAX_HTTP_BODY_BYTES {
        drop(reader);
        return write_http_response(
            &mut stream,
            "413 Payload Too Large",
            "application/json",
            br#"{"error":"Payload too large"}"#,
        )
        .await;
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        tokio::time::timeout(Duration::from_secs(10), reader.read_exact(&mut body))
            .await
            .map_err(|_| "Body timeout".to_string())?
            .map_err(|e| e.to_string())?;
    }
    drop(reader);

    if method == "GET" && path == "/health" {
        let payload = json!({
            "ok": true,
            "service": "localiosound-studio-mcp",
            "version": env!("CARGO_PKG_VERSION"),
        });
        return write_http_response(
            &mut stream,
            "200 OK",
            "application/json",
            payload.to_string().as_bytes(),
        )
        .await;
    }

    let expected_token = state.mcp.resolve_token().unwrap_or_default();
    let provided = auth_header
        .as_deref()
        .and_then(|h| h.strip_prefix("Bearer ").or_else(|| h.strip_prefix("bearer ")))
        .map(str::trim)
        .unwrap_or("");
    if expected_token.is_empty()
        || !constant_time_eq(provided.as_bytes(), expected_token.as_bytes())
    {
        return write_http_response(
            &mut stream,
            "401 Unauthorized",
            "application/json",
            br#"{"error":"Invalid or missing Bearer token"}"#,
        )
        .await;
    }

    if path != "/mcp" && path != "/" {
        return write_http_response(
            &mut stream,
            "404 Not Found",
            "application/json",
            br#"{"error":"Not found"}"#,
        )
        .await;
    }

    if method != "POST" {
        return write_http_response(
            &mut stream,
            "405 Method Not Allowed",
            "application/json",
            br#"{"error":"Method not allowed"}"#,
        )
        .await;
    }

    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            let err = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("Parse error: {e}") }
            });
            return write_http_response(
                &mut stream,
                "400 Bad Request",
                "application/json",
                err.to_string().as_bytes(),
            )
            .await;
        }
    };

    match handle_jsonrpc_message(&state, parsed).await {
        Some(resp) => {
            write_http_response(
                &mut stream,
                "200 OK",
                "application/json",
                resp.to_string().as_bytes(),
            )
            .await
        }
        None => write_http_response(&mut stream, "202 Accepted", "text/plain", b"").await,
    }
}

/// Runs MCP over newline-delimited JSON-RPC stdio (`--mcp`).
/// Automatically forwards to a running GUI HTTP MCP server for live UI sync when available,
/// otherwise executes directly against the local SQLite database and OS Keychain.
pub async fn run_mcp_stdio(state: AppState) -> Result<(), String> {
    use std::io::{BufRead, Write};

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let locked = stdin.lock();
        for line in locked.lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    while let Some(line) = rx.recv().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let mut stdout = std::io::stdout().lock();
                writeln!(stdout, "{err}").map_err(|er| er.to_string())?;
                stdout.flush().map_err(|er| er.to_string())?;
                continue;
            }
        };

        let response = if let Some(forwarded) = try_forward_to_running_gui(&state, &parsed).await {
            forwarded
        } else {
            handle_jsonrpc_message(&state, parsed).await
        };

        if let Some(resp) = response {
            let mut stdout = std::io::stdout().lock();
            writeln!(stdout, "{resp}").map_err(|e| e.to_string())?;
            stdout.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

async fn try_forward_to_running_gui(state: &AppState, msg: &Value) -> Option<Option<Value>> {
    let settings = load_mcp_settings(state);
    if !settings.enabled {
        return None;
    }
    let token = get_secret(MCP_AUTH_TOKEN_KEY).ok().flatten()?;
    if token.trim().is_empty() {
        return None;
    }
    let health_url = format!("http://127.0.0.1:{}/health", settings.port);
    let health_ok = state
        .http
        .get(&health_url)
        .timeout(Duration::from_millis(300))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false);
    if !health_ok {
        return None;
    }
    let mcp_url = format!("http://127.0.0.1:{}/mcp", settings.port);
    // From here on the GUI may have accepted the command. An invalid or
    // missing response cannot safely authorize a second, local execution.
    Some(forward_mcp_request(state, &mcp_url, &token, msg).await)
}

async fn forward_mcp_request(state: &AppState, mcp_url: &str, token: &str, msg: &Value) -> Option<Value> {
    let resp = state
        .http
        .post(mcp_url)
        .bearer_auth(token)
        .timeout(Duration::from_secs(360))
        .json(msg)
        .send()
        .await;
    let id = msg.get("id")?; // Notifications have no response.
    if let Ok(resp) = resp {
        if resp.status().is_success() {
            if let Ok(body) = resp.json::<Value>().await {
                if body.get("id") == Some(id) && body["jsonrpc"] == "2.0"
                    && (body.get("result").is_some() ^ body.get("error").is_some())
                {
                    return Some(body);
                }
            }
        }
    }
    Some(json!({
        "jsonrpc": "2.0", "id": id,
        "error": { "code": -32001, "message": "Unknown MCP outcome. Check the Studio before retrying. No local retry was attempted." }
    }))
}

pub async fn handle_jsonrpc_message(state: &AppState, msg: Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

    if method.starts_with("notifications/") || id.is_none() {
        return None;
    }
    let req_id = id.unwrap_or(Value::Null);

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false }
            },
            "serverInfo": {
                "name": "localiosound-studio",
                "version": env!("CARGO_PKG_VERSION")
            },
            "instructions": "Control LocalioSound Studio (for Codex, Antigravity, and Claude). Always check list_providers and duration caps first, inspect/set Style DNA before batch generation, run analyze_track before generate_similar_track, and respect local-only vs paid generation permissions. Public catalog publishing and trash emptying are intentionally excluded."
        })),
        "ping" => Ok(json!({})),
        "resources/list" => Ok(json!({
            "resources": [
                {
                    "uri": "localiosound://sessions",
                    "name": "Studio Sessions",
                    "description": "All active LocalioSound Studio sessions.",
                    "mimeType": "application/json"
                },
                {
                    "uri": "localiosound://providers",
                    "name": "AI Providers (Redacted)",
                    "description": "Configured music engines, duration caps, and reference-audio capabilities without secrets.",
                    "mimeType": "application/json"
                },
                {
                    "uri": "localiosound://status",
                    "name": "Studio Status",
                    "description": "App version, safe MCP settings (token omitted), and local storage stats.",
                    "mimeType": "application/json"
                }
            ]
        })),
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            read_resource(state, uri)
        }
        "tools/list" => Ok(json!({ "tools": mcp_tool_definitions() })),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let started = Instant::now();
            match call_tool(state, name, &args).await {
                Ok(val) => {
                    let ms = started.elapsed().as_millis() as u64;
                    state.mcp.push_log(name, true, ms, "ok".to_string());
                    let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string());
                    Ok(json!({
                        "content": [{ "type": "text", "text": text }],
                        "isError": false
                    }))
                }
                Err(err) => {
                    let ms = started.elapsed().as_millis() as u64;
                    state.mcp.push_log(name, false, ms, err.clone());
                    Ok(json!({
                        "content": [{ "type": "text", "text": err }],
                        "isError": true
                    }))
                }
            }
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    };

    match result {
        Ok(res) => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": res
        })),
        Err((code, message)) => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": { "code": code, "message": message }
        })),
    }
}

fn read_resource(state: &AppState, uri: &str) -> Result<Value, (i32, String)> {
    let payload = match uri {
        "localiosound://sessions" => {
            let sessions = state
                .db
                .lock()
                .map_err(|_| (-32603, "DB lock".to_string()))?
                .list_sessions()
                .map_err(|e| (-32603, e))?;
            json!(sessions)
        }
        "localiosound://providers" => {
            let list = redacted_providers_json(state).map_err(|e| (-32603, e))?;
            json!(list)
        }
        "localiosound://status" => {
            let settings = load_mcp_settings(state);
            let storage = state
                .db
                .lock()
                .map_err(|_| (-32603, "DB lock".to_string()))?
                .storage_stats()
                .ok();
            json!({
                "version": env!("CARGO_PKG_VERSION"),
                "mcp_settings": settings,
                "storage": storage,
            })
        }
        _ => return Err((-32002, format!("Resource not found: {uri}"))),
    };
    Ok(json!({
        "contents": [{
            "uri": uri,
            "mimeType": "application/json",
            "text": serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string())
        }]
    }))
}

fn redacted_providers_json(state: &AppState) -> Result<Vec<Value>, String> {
    let list = state.db.lock().map_err(|_| "DB lock")?.list_providers()?;
    Ok(list
        .into_iter()
        .map(|p| {
            let has_key = get_secret(&provider_secret_key(&p.id))
                .ok()
                .flatten()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            json!({
                "id": p.id,
                "kind": p.kind,
                "name": p.name,
                "enabled": p.enabled,
                "is_default": p.is_default,
                "model_id": p.model_id,
                "distribution_rights": p.distribution_rights,
                "secret_configured": has_key,
                "capabilities": p.capabilities,
            })
        })
        .collect())
}

fn require_writes(settings: &McpSettings) -> Result<(), String> {
    if !settings.allow_writes {
        return Err("MCP writes are disabled in LocalioSound Studio Settings (allow_writes = false).".to_string());
    }
    Ok(())
}

fn require_generation_permission(
    settings: &McpSettings,
    billing_mode: &str,
) -> Result<(), String> {
    require_writes(settings)?;
    if billing_mode != "local_free" && !settings.allow_paid_generation {
        return Err(
            "Paid/BYOK generation via MCP is disabled in Settings (allow_paid_generation = false). Enable it in Settings → MCP or select a local-free provider."
                .to_string(),
        );
    }
    Ok(())
}

fn pick_default_provider_id(state: &AppState, requested: Option<&str>) -> Result<String, String> {
    if let Some(id) = requested.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(id.to_string());
    }
    let providers = state.db.lock().map_err(|_| "DB lock")?.list_providers()?;
    providers
        .iter()
        .find(|p| p.is_default && p.enabled)
        .or_else(|| providers.iter().find(|p| p.enabled))
        .map(|p| p.id.clone())
        .ok_or_else(|| "No enabled AI provider found.".to_string())
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty())
}

fn arg_req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    arg_str(args, key).ok_or_else(|| format!("Missing required string argument '{key}'."))
}

fn emit_refresh(state: &AppState, session_id: Option<&str>) {
    emit_mcp_event(
        state,
        json!({
            "kind": "refresh",
            "session_id": session_id,
        }),
    );
}

async fn call_tool(state: &AppState, name: &str, args: &Value) -> Result<Value, String> {
    let settings = load_mcp_settings(state);
    match name {
        "list_sessions" => {
            let list = state.db.lock().map_err(|_| "DB lock")?.list_sessions()?;
            Ok(json!({ "sessions": list }))
        }
        "create_session" => {
            require_writes(&settings)?;
            let title = arg_req_str(args, "title")?;
            let description = arg_str(args, "description").unwrap_or("");
            let provider_id = arg_str(args, "provider_id");
            let session = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .create_session(title, description, provider_id)?;
            emit_refresh(state, Some(&session.id));
            Ok(json!({ "session": session }))
        }
        "list_takes" => {
            let session_id = arg_str(args, "session_id");
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(100)
                .clamp(1, 500) as usize;
            let mut takes = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .list_takes(session_id)?;
            takes.truncate(limit);
            Ok(json!({ "takes": takes }))
        }
        "get_take_details" => {
            let take_id = arg_req_str(args, "take_id")?;
            let guard = state.db.lock().map_err(|_| "DB lock")?;
            let take = guard
                .get_take(take_id)?
                .ok_or_else(|| "Take not found.".to_string())?;
            let cuts = guard.list_cuts(take_id)?;
            let analysis: Option<Value> = guard
                .get_take_analysis(take_id)?
                .and_then(|raw| serde_json::from_str(&raw).ok());
            Ok(json!({
                "take": take,
                "cuts": cuts,
                "analysis": analysis,
            }))
        }
        "annotate_take" => {
            require_writes(&settings)?;
            let take_id = arg_req_str(args, "take_id")?;
            let existing = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .get_take(take_id)?
                .ok_or_else(|| "Take not found.".to_string())?;

            if args.get("title").is_some() || args.get("tags").is_some() {
                let title = arg_str(args, "title").unwrap_or(&existing.title_en);
                let tags: Vec<String> = if let Some(arr) = args.get("tags").and_then(|v| v.as_array()) {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                } else {
                    existing.tags.clone()
                };
                state.db.lock().map_err(|_| "DB lock")?.update_take_metadata(
                    take_id,
                    TakeMetadataUpdate {
                        title_en: title,
                        title_cs: title,
                        genre: &existing.genre,
                        mood: &existing.mood,
                        tags: &tags,
                        voiceover_safe: existing.voiceover_safe,
                    },
                )?;
            }

            if args.get("notes").is_some() || args.get("rating").is_some() {
                let notes = args
                    .get("notes")
                    .and_then(|v| v.as_str())
                    .or(existing.user_notes.as_deref());
                let rating = args
                    .get("rating")
                    .and_then(|v| v.as_i64())
                    .map(|n| n as i32)
                    .or(existing.rating);
                state.db.lock().map_err(|_| "DB lock")?.update_take_annotations(
                    take_id,
                    existing.branch_name.as_deref(),
                    notes,
                    rating,
                    existing.color_label.as_deref(),
                )?;
            }

            if let Some(approved) = args.get("approved").and_then(|v| v.as_bool()) {
                state
                    .db
                    .lock()
                    .map_err(|_| "DB lock")?
                    .set_take_approved(take_id, approved)?;
            }

            let updated = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .get_take(take_id)?
                .ok_or_else(|| "Take not found after update.".to_string())?;
            emit_refresh(state, Some(&updated.session_id));
            Ok(json!({ "take": updated }))
        }
        "list_providers" => {
            let list = redacted_providers_json(state)?;
            Ok(json!({ "providers": list }))
        }
        "get_provider_credits" => {
            let provider_id = arg_req_str(args, "provider_id")?;
            let (provider, count, total_sec) = {
                let guard = state.db.lock().map_err(|_| "DB lock")?;
                let p = guard
                    .get_provider(provider_id)?
                    .ok_or_else(|| "Provider not found.".to_string())?;
                let (c, s) = guard.provider_usage_stats(provider_id).unwrap_or((0, 0));
                (p, c, s)
            };
            let secret = get_secret(&provider_secret_key(&provider.id)).ok().flatten();
            let cloud_token = if matches!(
                provider.kind,
                crate::providers::types::ProviderKind::LocaliosoundCloud
            ) {
                get_valid_access_token(&state.http, &state.cloud_url).await.ok()
            } else {
                None
            };
            let info = fetch_provider_credits(
                &state.http,
                &provider,
                secret.as_deref(),
                cloud_token.as_deref(),
                count,
                total_sec,
            )
            .await;
            Ok(json!({ "credits": info }))
        }
        "get_style_dna" => {
            let session_id = arg_req_str(args, "session_id")?;
            let raw = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .get_session_style_dna(session_id)?;
            let dna: SessionStyleDna = raw
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            Ok(json!({ "session_id": session_id, "style_dna": dna }))
        }
        "set_style_dna" => {
            require_writes(&settings)?;
            let session_id = arg_req_str(args, "session_id")?;
            let mut dna: SessionStyleDna = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .get_session_style_dna(session_id)?
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();

            if let Some(v) = args.get("enabled").and_then(|x| x.as_bool()) {
                dna.enabled = v;
            }
            if let Some(v) = arg_str(args, "genre") {
                dna.genre = v.to_string();
            }
            if let Some(v) = arg_str(args, "subgenre") {
                dna.subgenre = v.to_string();
            }
            if let Some(v) = arg_str(args, "mood") {
                dna.mood = v.to_string();
            }
            if let Some(v) = arg_str(args, "musical_key") {
                dna.musical_key = v.to_string();
            }
            if let Some(v) = args.get("bpm_min").and_then(|x| x.as_i64()) {
                dna.bpm_min = (v as i32).clamp(40, 240);
            }
            if let Some(v) = args.get("bpm_max").and_then(|x| x.as_i64()) {
                dna.bpm_max = (v as i32).clamp(40, 240);
            }
            if dna.bpm_max < dna.bpm_min {
                dna.bpm_max = dna.bpm_min;
            }
            if let Some(arr) = args.get("instruments").and_then(|x| x.as_array()) {
                dna.instruments = arr
                    .iter()
                    .filter_map(|i| i.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            if let Some(arr) = args.get("negative_elements").and_then(|x| x.as_array()) {
                dna.negative_elements = arr
                    .iter()
                    .filter_map(|i| i.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            if let Some(v) = args.get("style_strength").and_then(|x| x.as_i64()) {
                dna.style_strength = (v as i32).clamp(0, 100);
            }
            if let Some(v) = arg_str(args, "production_notes") {
                dna.production_notes = v.to_string();
            }
            let js = serde_json::to_string(&dna).map_err(|e| e.to_string())?;
            state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .save_session_style_dna(session_id, &js)?;
            recompute_session_style_matches(&state.db, session_id, &dna);
            emit_refresh(state, Some(session_id));
            Ok(json!({ "session_id": session_id, "style_dna": dna }))
        }
        "get_generation_queue" => {
            let limit = args
                .get("limit")
                .and_then(|v| v.as_i64())
                .unwrap_or(50)
                .clamp(1, 500);
            let jobs = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .list_generation_jobs(limit)?;
            Ok(json!({ "jobs": jobs }))
        }
        "import_audio" => {
            require_writes(&settings)?;
            let session_id = arg_req_str(args, "session_id")?.to_string();
            let file_path = arg_req_str(args, "file_path")?.to_string();
            let title = arg_str(args, "title").map(String::from);
            let bpm = args.get("bpm").and_then(|v| v.as_i64()).map(|n| n as i32);
            let take = import_local_audio_core(
                state,
                session_id.clone(),
                file_path,
                title.clone(),
                title,
                bpm,
            )?;
            emit_refresh(state, Some(&session_id));
            Ok(json!({ "take": take }))
        }
        "analyze_track" => {
            let take_id = arg_req_str(args, "take_id")?.to_string();
            let force = args
                .get("force_recompute")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let report = analyze_take_audio_core(state, take_id, force)?;
            Ok(json!({ "analysis": report }))
        }
        "propose_smart_cuts" => {
            let take_id = arg_req_str(args, "take_id")?.to_string();
            let target_sec = args
                .get("target_sec")
                .and_then(|v| v.as_i64())
                .unwrap_or(30) as i32;
            let report = analyze_take_audio_core(state, take_id, false)?;
            let cuts = propose_smart_cuts(&report, target_sec);
            Ok(json!({ "proposals": cuts }))
        }
        "create_cut" => {
            require_writes(&settings)?;
            let parent_take_id = arg_req_str(args, "parent_take_id")?.to_string();
            let start_sec = args
                .get("start_sec")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| "Missing required number argument 'start_sec'.".to_string())?;
            let duration_sec = args
                .get("duration_sec")
                .and_then(|v| v.as_i64())
                .ok_or_else(|| "Missing required integer argument 'duration_sec'.".to_string())?
                as i32;
            let label = arg_str(args, "label")
                .map(String::from)
                .unwrap_or_else(|| format!("Cut {duration_sec}s"));
            let cut = create_social_cut_core(
                state,
                CreateCutInput {
                    parent_take_id,
                    label,
                    start_sec,
                    duration_sec,
                    fade_in_sec: args.get("fade_in_sec").and_then(|v| v.as_f64()),
                    fade_out_sec: args.get("fade_out_sec").and_then(|v| v.as_f64()),
                },
            )?;
            emit_refresh(state, None);
            Ok(json!({ "cut": cut }))
        }
        "split_stems" => {
            require_writes(&settings)?;
            let take_id = arg_req_str(args, "take_id")?.to_string();
            let stems = separate_take_stems_core(state, take_id).await?;
            emit_refresh(state, None);
            Ok(json!({ "stems": stems }))
        }
        "master_track" => {
            require_writes(&settings)?;
            let take_id = arg_req_str(args, "take_id")?.to_string();
            let target_lufs = args
                .get("target_lufs")
                .and_then(|v| v.as_f64())
                .unwrap_or(-14.0);
            let voiceover_pocket = args
                .get("voiceover_pocket")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let warmth_eq = args
                .get("warmth_eq")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mastered = apply_mastering_chain_core(
                state,
                take_id,
                target_lufs,
                voiceover_pocket,
                warmth_eq,
                None,
                None,
            )?;
            emit_refresh(state, Some(&mastered.session_id));
            Ok(json!({ "take": mastered }))
        }
        "analyze_video" => {
            let video_path = arg_req_str(args, "video_path")?.to_string();
            let report = analyze_video_core(state, video_path, true, true)?;
            let music_plan = if let Some(sid) = arg_str(args, "session_id") {
                let takes = state
                    .db
                    .lock()
                    .map_err(|_| "DB lock")?
                    .list_takes(Some(sid))?;
                Some(build_video_music_plan(&report, &takes))
            } else {
                None
            };
            Ok(json!({ "analysis": report, "music_plan": music_plan }))
        }
        "control_playback" => {
            require_writes(&settings)?;
            let action = arg_req_str(args, "action")?;
            if !matches!(action, "play" | "pause" | "stop") {
                return Err("action must be 'play', 'pause', or 'stop'.".to_string());
            }
            let take_id = arg_str(args, "take_id");
            let slot = arg_str(args, "slot").unwrap_or("A");
            emit_mcp_event(
                state,
                json!({
                    "kind": "playback",
                    "action": action,
                    "take_id": take_id,
                    "slot": slot,
                }),
            );
            Ok(json!({ "ok": true, "action": action, "take_id": take_id, "slot": slot }))
        }
        "generate_track" => {
            let session_id = arg_req_str(args, "session_id")?.to_string();
            let prompt = arg_req_str(args, "prompt")?.to_string();
            let provider_id = pick_default_provider_id(state, arg_str(args, "provider_id"))?;
            let provider = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .get_provider(&provider_id)?
                .ok_or_else(|| "Provider not found.".to_string())?;
            require_generation_permission(&settings, &provider.capabilities.billing_mode)?;

            let variants = args
                .get("variants")
                .and_then(|v| v.as_i64())
                .unwrap_or(1)
                .clamp(1, settings.max_variants_per_call as i64) as usize;
            let mut takes = Vec::new();
            for _ in 0..variants {
                let input = GenerateInput {
                    session_id: session_id.clone(),
                    parent_take_id: None,
                    provider_id: provider_id.clone(),
                    title_en: None,
                    title_cs: None,
                    prompt: prompt.clone(),
                    lyrics: arg_str(args, "lyrics").map(String::from),
                    negative_prompt: arg_str(args, "negative_prompt").map(String::from),
                    genre: arg_str(args, "genre").unwrap_or("cinematic").to_string(),
                    mood: arg_str(args, "mood").unwrap_or("warm").to_string(),
                    bpm: args.get("bpm").and_then(|v| v.as_i64()).unwrap_or(110) as i32,
                    duration_sec: args
                        .get("duration_sec")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(30) as i32,
                    voice: arg_str(args, "voice").unwrap_or("instrumental").to_string(),
                    vocal_language: arg_str(args, "vocal_language").unwrap_or("en").to_string(),
                    voiceover_safe: args
                        .get("voiceover_safe")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    seed: args.get("seed").and_then(|v| v.as_i64()),
                    demo_fallback: Some(false),
                    musical_key: arg_str(args, "musical_key").map(String::from),
                    sections_prompt: None,
                    generation_mode: Some("generate".to_string()),
                    energy_level: Some(3),
                    role_hint: Some("main".to_string()),
                    seamless_loop: args.get("seamless_loop").and_then(|v| v.as_bool()),
                    revision_of_track_id: None,
                    branch_name: None,
                    reference_take_id: None,
                    style_strength_override: None,
                    allow_custom_tempo: Some(false),
                };
                let created = execute_single_generation(state, input, None).await?;
                takes.push(created);
            }
            emit_refresh(state, Some(&session_id));
            Ok(json!({ "takes": takes, "variants_generated": takes.len() }))
        }
        "generate_similar_track" => {
            let ref_id = arg_req_str(args, "reference_take_id")?.to_string();
            let ref_take = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .get_take(&ref_id)?
                .ok_or_else(|| "Reference take not found.".to_string())?;
            let provider_id = pick_default_provider_id(state, arg_str(args, "provider_id"))?;
            let provider = state
                .db
                .lock()
                .map_err(|_| "DB lock")?
                .get_provider(&provider_id)?
                .ok_or_else(|| "Provider not found.".to_string())?;
            require_generation_permission(&settings, &provider.capabilities.billing_mode)?;

            let seed = build_similar_style_seed_core(state, ref_id.clone())?;
            let variants = args
                .get("variants")
                .and_then(|v| v.as_i64())
                .unwrap_or(1)
                .clamp(1, settings.max_variants_per_call as i64) as usize;
            let mut takes = Vec::new();
            for _ in 0..variants {
                let input = GenerateInput {
                    session_id: ref_take.session_id.clone(),
                    parent_take_id: Some(ref_id.clone()),
                    provider_id: provider_id.clone(),
                    title_en: None,
                    title_cs: None,
                    prompt: arg_str(args, "prompt")
                        .unwrap_or(&seed.suggested_prompt)
                        .to_string(),
                    lyrics: None,
                    negative_prompt: None,
                    genre: seed.suggested_genre.clone(),
                    mood: seed.suggested_mood.clone(),
                    bpm: args
                        .get("bpm")
                        .and_then(|v| v.as_i64())
                        .map(|n| n as i32)
                        .unwrap_or(seed.detected_bpm),
                    duration_sec: args
                        .get("duration_sec")
                        .and_then(|v| v.as_i64())
                        .map(|n| n as i32)
                        .unwrap_or(seed.source_duration_sec.max(15)),
                    voice: arg_str(args, "voice").unwrap_or("instrumental").to_string(),
                    vocal_language: "en".to_string(),
                    voiceover_safe: ref_take.voiceover_safe,
                    seed: None,
                    demo_fallback: Some(false),
                    musical_key: arg_str(args, "musical_key")
                        .map(String::from)
                        .or_else(|| (!seed.detected_key.is_empty()).then(|| seed.detected_key.clone())),
                    sections_prompt: None,
                    generation_mode: Some("generate".to_string()),
                    energy_level: Some(3),
                    role_hint: Some("main".to_string()),
                    seamless_loop: Some(false),
                    revision_of_track_id: None,
                    branch_name: Some("Similar".to_string()),
                    reference_take_id: Some(ref_id.clone()),
                    style_strength_override: args
                        .get("style_strength")
                        .and_then(|v| v.as_i64())
                        .map(|n| n as i32),
                    allow_custom_tempo: Some(true),
                };
                let created = execute_single_generation(state, input, None).await?;
                takes.push(created);
            }
            emit_refresh(state, Some(&ref_take.session_id));
            Ok(json!({
                "seed_profile": seed,
                "takes": takes,
                "variants_generated": takes.len()
            }))
        }
        "list_voice_profiles" => {
            let db = state.db.lock().map_err(|e| e.to_string())?;
            let profiles = db.list_voice_profiles()?;
            Ok(json!({ "voice_profiles": profiles, "count": profiles.len() }))
        }
        "list_speech_projects" => {
            let db = state.db.lock().map_err(|e| e.to_string())?;
            let projects = db.list_speech_projects()?;
            Ok(json!({ "speech_projects": projects, "count": projects.len() }))
        }
        "create_speech_project" => {
            require_writes(&settings)?;
            let kind = arg_str(args, "kind").unwrap_or("audiobook");
            if !matches!(kind, "voiceover" | "audiobook" | "video_dub") {
                return Err("kind must be 'voiceover', 'audiobook', or 'video_dub'.".to_string());
            }
            let title = arg_str(args, "title")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "title is required.".to_string())?;
            let source_lang = arg_str(args, "source_language").unwrap_or("en");
            let target_lang = arg_str(args, "target_language").unwrap_or("en");
            let voice_id = arg_str(args, "default_voice_profile_id");
            let db = state.db.lock().map_err(|e| e.to_string())?;
            let created = db.create_speech_project(kind, title, source_lang, target_lang, None, voice_id)?;
            emit_refresh(state, None);
            Ok(json!({ "project": created }))
        }
        "synthesize_voice_clip" => {
            require_writes(&settings)?;
            let voice_id = arg_str(args, "voice_profile_id")
                .ok_or_else(|| "voice_profile_id is required.".to_string())?;
            let text = arg_str(args, "text")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "text is required.".to_string())?;
            let requested_engine_id = arg_str(args, "engine_id");

            let (profile, engine, rules) = {
                let db = state.db.lock().map_err(|e| e.to_string())?;
                let profile = db
                    .get_voice_profile(voice_id)?
                    .ok_or_else(|| "Voice profile not found.".to_string())?;
                let engine = if let Some(eid) = requested_engine_id {
                    db.get_voice_engine(eid)?
                } else if let Some(ref deid) = profile.default_engine_id {
                    db.get_voice_engine(deid)?
                } else {
                    None
                }
                .or(db.get_default_voice_engine("voice_tts")?)
                .ok_or_else(|| "No enabled Voice TTS engine configured.".to_string())?;
                let rules = db.list_pronunciation_rules(None)?;
                (profile, engine, rules)
            };

            if profile.kind != "preset" && !profile.consent_confirmed {
                return Err("CONSENT_REQUIRED: Cloned voice profile has not been consented by the user.".to_string());
            }
            let local_engine = is_local_voice_engine(&engine.kind)
                || engine
                    .base_url
                    .as_deref()
                    .map(|u| u.contains("127.0.0.1") || u.contains("localhost"))
                    .unwrap_or(false);
            if !local_engine && !settings.allow_paid_generation {
                return Err("Paid cloud voice synthesis via MCP is disabled (enable allow_paid_generation in Settings -> MCP).".to_string());
            }

            let lang = arg_str(args, "language").unwrap_or(&profile.language);
            let normalized = normalize_speech_text(text, lang, &rules);
            let secret = get_secret(&voice_engine_secret_key(&engine.id)).ok().flatten();
            let job_id = format!("mcp_vc_{}", Uuid::new_v4().simple());
            let wav = synthesize_voice_wav(SynthesizeVoiceParams {
                engine: &engine,
                secret: secret.as_deref(),
                profile: &profile,
                text: &normalized,
                language: lang,
                speed: args.get("speed").and_then(|v| v.as_f64()).unwrap_or(1.0),
                expressiveness: args.get("expressiveness").and_then(|v| v.as_f64()).unwrap_or(0.55),
                emotion_hint: arg_str(args, "emotion").unwrap_or("calm"),
                job_id: &job_id,
                custom_ffmpeg: None,
            })
            .await?;

            let out_dir = state.media_dir.join("speech").join("clips");
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_path = out_dir.join(format!("{job_id}.wav"));
            std::fs::write(&out_path, &wav).map_err(|e| e.to_string())?;
            emit_refresh(state, None);
            Ok(json!({
                "audio_path": out_path.to_string_lossy(),
                "normalized_text": normalized,
                "engine": engine.name,
                "bytes": wav.len(),
                "ai_act_art50_marked": true
            }))
        }
        other => Err(format!("Unknown MCP tool: {other}")),
    }
}

pub fn mcp_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "list_sessions",
            "description": "List all active LocalioSound Studio project sessions.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "create_session",
            "description": "Create a new project session in LocalioSound Studio.",
            "inputSchema": {
                "type": "object",
                "required": ["title"],
                "properties": {
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "provider_id": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "list_takes",
            "description": "List audio takes, optionally filtered by session_id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 500 }
                }
            }
        }),
        json!({
            "name": "get_take_details",
            "description": "Get full metadata, cuts, and cached local DSP analysis for a take.",
            "inputSchema": {
                "type": "object",
                "required": ["take_id"],
                "properties": { "take_id": { "type": "string" } }
            }
        }),
        json!({
            "name": "annotate_take",
            "description": "Update a take's title, notes, rating (1-5), tags, or Keep/approved flag.",
            "inputSchema": {
                "type": "object",
                "required": ["take_id"],
                "properties": {
                    "take_id": { "type": "string" },
                    "title": { "type": "string" },
                    "notes": { "type": "string" },
                    "rating": { "type": "integer", "minimum": 1, "maximum": 5 },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "approved": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "list_providers",
            "description": "List configured music generation providers, duration caps, billing mode, and audio-reference support (no API keys).",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "get_provider_credits",
            "description": "Check live remaining credits or local usage stats for a provider.",
            "inputSchema": {
                "type": "object",
                "required": ["provider_id"],
                "properties": { "provider_id": { "type": "string" } }
            }
        }),
        json!({
            "name": "get_style_dna",
            "description": "Read the locked Style DNA configuration for a session.",
            "inputSchema": {
                "type": "object",
                "required": ["session_id"],
                "properties": { "session_id": { "type": "string" } }
            }
        }),
        json!({
            "name": "set_style_dna",
            "description": "Update a session's Style DNA (genre, mood, key, BPM range, instruments, negative elements, style strength) and recompute drift scores.",
            "inputSchema": {
                "type": "object",
                "required": ["session_id"],
                "properties": {
                    "session_id": { "type": "string" },
                    "enabled": { "type": "boolean" },
                    "genre": { "type": "string" },
                    "subgenre": { "type": "string" },
                    "mood": { "type": "string" },
                    "musical_key": { "type": "string" },
                    "bpm_min": { "type": "integer", "minimum": 40, "maximum": 240 },
                    "bpm_max": { "type": "integer", "minimum": 40, "maximum": 240 },
                    "instruments": { "type": "array", "items": { "type": "string" } },
                    "negative_elements": { "type": "array", "items": { "type": "string" } },
                    "style_strength": { "type": "integer", "minimum": 0, "maximum": 100 },
                    "production_notes": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "get_generation_queue",
            "description": "List recent durable generation queue jobs and statuses.",
            "inputSchema": {
                "type": "object",
                "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 500 } }
            }
        }),
        json!({
            "name": "import_audio",
            "description": "Non-destructively import a local WAV/FLAC/MP3/AAC/M4A/OGG file into a session (auto-measures BPM & key).",
            "inputSchema": {
                "type": "object",
                "required": ["session_id", "file_path"],
                "properties": {
                    "session_id": { "type": "string" },
                    "file_path": { "type": "string" },
                    "title": { "type": "string" },
                    "bpm": { "type": "integer", "minimum": 40, "maximum": 240 }
                }
            }
        }),
        json!({
            "name": "analyze_track",
            "description": "Run local pure-Rust DSP analysis (BPM, key, loudness, energy curve, silence, sections) on a take.",
            "inputSchema": {
                "type": "object",
                "required": ["take_id"],
                "properties": {
                    "take_id": { "type": "string" },
                    "force_recompute": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "propose_smart_cuts",
            "description": "Propose beat-aligned Smart Cut candidates (e.g. 15, 30, 60s) for a take.",
            "inputSchema": {
                "type": "object",
                "required": ["take_id"],
                "properties": {
                    "take_id": { "type": "string" },
                    "target_sec": { "type": "integer", "minimum": 5, "maximum": 300 }
                }
            }
        }),
        json!({
            "name": "create_cut",
            "description": "Create a trimmed Social Cut from an existing take.",
            "inputSchema": {
                "type": "object",
                "required": ["parent_take_id", "start_sec", "duration_sec"],
                "properties": {
                    "parent_take_id": { "type": "string" },
                    "start_sec": { "type": "number", "minimum": 0 },
                    "duration_sec": { "type": "integer", "minimum": 1 },
                    "label": { "type": "string" },
                    "fade_in_sec": { "type": "number", "minimum": 0 },
                    "fade_out_sec": { "type": "number", "minimum": 0 }
                }
            }
        }),
        json!({
            "name": "split_stems",
            "description": "Separate a take into 4 stems (uses Demucs if available on PATH, else built-in pure-Rust DSP splitter).",
            "inputSchema": {
                "type": "object",
                "required": ["take_id"],
                "properties": { "take_id": { "type": "string" } }
            }
        }),
        json!({
            "name": "master_track",
            "description": "Apply non-destructive mastering chain to create a new mastered take.",
            "inputSchema": {
                "type": "object",
                "required": ["take_id"],
                "properties": {
                    "take_id": { "type": "string" },
                    "target_lufs": { "type": "number" },
                    "voiceover_pocket": { "type": "boolean" },
                    "warmth_eq": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "analyze_video",
            "description": "Analyze a local video with FFmpeg/FFprobe for scenes and speech; optionally propose music cues from a session.",
            "inputSchema": {
                "type": "object",
                "required": ["video_path"],
                "properties": {
                    "video_path": { "type": "string" },
                    "session_id": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "control_playback",
            "description": "Control playback in the running LocalioSound Studio GUI (play, pause, stop).",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["play", "pause", "stop"] },
                    "take_id": { "type": "string" },
                    "slot": { "type": "string", "enum": ["A", "B", "C", "D"] }
                }
            }
        }),
        json!({
            "name": "generate_track",
            "description": "Generate new music track(s) using the selected provider (respects allow_paid_generation & max_variants_per_call).",
            "inputSchema": {
                "type": "object",
                "required": ["session_id", "prompt"],
                "properties": {
                    "session_id": { "type": "string" },
                    "prompt": { "type": "string" },
                    "provider_id": { "type": "string" },
                    "duration_sec": { "type": "integer", "minimum": 5, "maximum": 1800 },
                    "bpm": { "type": "integer", "minimum": 40, "maximum": 240 },
                    "genre": { "type": "string" },
                    "mood": { "type": "string" },
                    "voice": { "type": "string" },
                    "vocal_language": { "type": "string" },
                    "lyrics": { "type": "string" },
                    "musical_key": { "type": "string" },
                    "negative_prompt": { "type": "string" },
                    "voiceover_safe": { "type": "boolean" },
                    "seamless_loop": { "type": "boolean" },
                    "seed": { "type": "integer" },
                    "variants": { "type": "integer", "minimum": 1, "maximum": 4 }
                }
            }
        }),
        json!({
            "name": "generate_similar_track",
            "description": "Analyze a reference take and generate similar track(s) at custom length and tempo (uses direct audio reference on Local ACE-Step, RunPod, and Google Lyria 4).",
            "inputSchema": {
                "type": "object",
                "required": ["reference_take_id"],
                "properties": {
                    "reference_take_id": { "type": "string" },
                    "provider_id": { "type": "string" },
                    "duration_sec": { "type": "integer", "minimum": 5, "maximum": 1800 },
                    "bpm": { "type": "integer", "minimum": 40, "maximum": 240 },
                    "prompt": { "type": "string" },
                    "musical_key": { "type": "string" },
                    "style_strength": { "type": "integer", "minimum": 20, "maximum": 95 },
                    "voice": { "type": "string" },
                    "variants": { "type": "integer", "minimum": 1, "maximum": 4 }
                }
            }
        }),
        json!({
            "name": "list_voice_profiles",
            "description": "List local private voice profiles (presets and consented zero-shot clones) in Voice Lab.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "list_speech_projects",
            "description": "List Audiobook, Video Dubbing, and Voiceover projects with segment readiness counts.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "create_speech_project",
            "description": "Create a new Audiobook, Video Dubbing, or Voiceover project.",
            "inputSchema": {
                "type": "object",
                "required": ["title"],
                "properties": {
                    "title": { "type": "string" },
                    "kind": { "type": "string", "enum": ["audiobook", "video_dub", "voiceover"] },
                    "source_language": { "type": "string" },
                    "target_language": { "type": "string" },
                    "default_voice_profile_id": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "synthesize_voice_clip",
            "description": "Synthesize a private speech WAV clip using a consented voice profile (respects allow_paid_generation for cloud engines).",
            "inputSchema": {
                "type": "object",
                "required": ["voice_profile_id", "text"],
                "properties": {
                    "voice_profile_id": { "type": "string" },
                    "text": { "type": "string" },
                    "engine_id": { "type": "string" },
                    "language": { "type": "string" },
                    "speed": { "type": "number", "minimum": 0.75, "maximum": 1.35 },
                    "expressiveness": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "emotion": { "type": "string" }
                }
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::StudioDb;
    use crate::providers::security::build_safe_http_client;
    use std::sync::Arc;

    fn test_app_state() -> AppState {
        let dir = std::env::temp_dir().join(format!("ls_mcp_test_{}", Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        let db = StudioDb::open_in_memory().expect("open mem db");
        AppState {
            db: Arc::new(Mutex::new(db)),
            http: build_safe_http_client(),
            media_dir: dir,
            cloud_url: "https://localiosound.com".to_string(),
            mcp: Arc::new(McpRuntime::new()),
            app_handle: Arc::new(Mutex::new(None)),
        }
    }

    #[tokio::test]
    async fn mcp_initialize_tools_and_resources() {
        let state = test_app_state();
        let init = handle_jsonrpc_message(
            &state,
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        )
        .await
        .unwrap();
        assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert_eq!(init["result"]["serverInfo"]["name"], "localiosound-studio");

        let tools_resp = handle_jsonrpc_message(
            &state,
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
        )
        .await
        .unwrap();
        let tools = tools_resp["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 24);
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        for forbidden in ["publish_to_library", "empty_trash", "delete_provider_secret", "save_provider"] {
            assert!(!names.contains(&forbidden), "forbidden tool exposed: {forbidden}");
        }

        let res_list = handle_jsonrpc_message(
            &state,
            json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/list", "params": {} }),
        )
        .await
        .unwrap();
        assert_eq!(res_list["result"]["resources"].as_array().unwrap().len(), 3);

        let prov_read = handle_jsonrpc_message(
            &state,
            json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/read", "params": { "uri": "localiosound://providers" } }),
        )
        .await
        .unwrap();
        let text = prov_read["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(!text.contains("api_key"));
        assert!(!text.contains("lsmcp_"));

        let notif = handle_jsonrpc_message(
            &state,
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        )
        .await;
        assert!(notif.is_none());
    }

    #[test]
    fn mcp_auth_and_origin_guards() {
        assert!(constant_time_eq(b"lsmcp_abc123", b"lsmcp_abc123"));
        assert!(!constant_time_eq(b"lsmcp_abc123", b"lsmcp_abc124"));
        assert!(!constant_time_eq(b"short", b"longer"));

        assert!(is_allowed_origin(None));
        assert!(is_allowed_origin(Some("")));
        assert!(is_allowed_origin(Some("http://127.0.0.1:43118")));
        assert!(is_allowed_origin(Some("http://localhost:5173")));
        assert!(is_allowed_origin(Some("tauri://localhost")));
        assert!(!is_allowed_origin(Some("https://evil.example.com")));
        assert!(!is_allowed_origin(Some("http://attacker.com")));
    }

    #[tokio::test]
    async fn mcp_security_guardrails() {
        let state = test_app_state();
        let readonly = McpSettings {
            enabled: true,
            port: DEFAULT_MCP_PORT,
            allow_writes: false,
            allow_paid_generation: false,
            max_variants_per_call: 2,
        };
        save_mcp_settings(&state, &readonly).unwrap();

        let create_resp = handle_jsonrpc_message(
            &state,
            json!({
                "jsonrpc": "2.0",
                "id": 10,
                "method": "tools/call",
                "params": { "name": "create_session", "arguments": { "title": "Blocked" } }
            }),
        )
        .await
        .unwrap();
        assert_eq!(create_resp["result"]["isError"], true);
        assert!(create_resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("allow_writes"));

        let dna_resp = handle_jsonrpc_message(
            &state,
            json!({
                "jsonrpc": "2.0",
                "id": 11,
                "method": "tools/call",
                "params": { "name": "set_style_dna", "arguments": { "session_id": "sess_welcome", "enabled": true } }
            }),
        )
        .await
        .unwrap();
        assert_eq!(dna_resp["result"]["isError"], true);

        // Allow writes, deny paid generation
        let local_only = McpSettings {
            allow_writes: true,
            allow_paid_generation: false,
            max_variants_per_call: 1,
            ..readonly
        };
        save_mcp_settings(&state, &local_only).unwrap();

        let paid_resp = handle_jsonrpc_message(
            &state,
            json!({
                "jsonrpc": "2.0",
                "id": 12,
                "method": "tools/call",
                "params": {
                    "name": "generate_track",
                    "arguments": {
                        "session_id": "sess_welcome",
                        "prompt": "test",
                        "provider_id": "prov_localiosound_cloud"
                    }
                }
            }),
        )
        .await
        .unwrap();
        assert_eq!(paid_resp["result"]["isError"], true);
        assert!(paid_resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("allow_paid_generation"));
    }

    #[tokio::test]
    async fn mcp_end_to_end_session_dna_and_client_order() {
        let state = test_app_state();
        let clients = build_client_configs(43118, "tok_test", "/path/to/app");
        let order: Vec<&str> = clients.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(order, vec!["codex", "antigravity", "claude"]);
        assert!(clients[0].http_snippet.contains("[mcp_servers.localiosound_studio]"));
        assert!(clients[1].http_snippet.contains("serverUrl"));
        assert!(clients[2].http_snippet.contains("claude mcp add"));

        let created = handle_jsonrpc_message(
            &state,
            json!({
                "jsonrpc": "2.0",
                "id": 20,
                "method": "tools/call",
                "params": { "name": "create_session", "arguments": { "title": "MCP Project", "description": "Created by agent" } }
            }),
        )
        .await
        .unwrap();
        assert_eq!(created["result"]["isError"], false);
        let text = created["result"]["content"][0]["text"].as_str().unwrap();
        let parsed: Value = serde_json::from_str(text).unwrap();
        let sid = parsed["session"]["id"].as_str().unwrap().to_string();

        let set_dna = handle_jsonrpc_message(
            &state,
            json!({
                "jsonrpc": "2.0",
                "id": 21,
                "method": "tools/call",
                "params": {
                    "name": "set_style_dna",
                    "arguments": {
                        "session_id": sid,
                        "enabled": true,
                        "genre": "electronic",
                        "bpm_min": 120,
                        "bpm_max": 128,
                        "musical_key": "A minor"
                    }
                }
            }),
        )
        .await
        .unwrap();
        assert_eq!(set_dna["result"]["isError"], false);

        let get_dna = handle_jsonrpc_message(
            &state,
            json!({
                "jsonrpc": "2.0",
                "id": 22,
                "method": "tools/call",
                "params": { "name": "get_style_dna", "arguments": { "session_id": sid } }
            }),
        )
        .await
        .unwrap();
        let dna_val: Value =
            serde_json::from_str(get_dna["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(dna_val["style_dna"]["genre"], "electronic");
        assert_eq!(dna_val["style_dna"]["bpm_min"], 120);
        assert_eq!(dna_val["style_dna"]["musical_key"], "A minor");

        let list = handle_jsonrpc_message(
            &state,
            json!({
                "jsonrpc": "2.0",
                "id": 23,
                "method": "tools/call",
                "params": { "name": "list_sessions", "arguments": {} }
            }),
        )
        .await
        .unwrap();
        assert!(list["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("MCP Project"));
    }

    #[tokio::test]
    async fn forwarded_action_losing_its_reply_is_not_replayed() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let state = test_app_state();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let command = json!({
            "jsonrpc": "2.0", "id": "test-command", "method": "tools/call",
            "params": { "name": "create_session", "arguments": { "title": "Once" } }
        });
        let gui = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0; 4096];
            assert!(socket.read(&mut buf).await.unwrap() > 0);
            let result = handle_jsonrpc_message(&state, command.clone()).await.unwrap();
            assert_eq!(result["result"]["isError"], false);
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\n{").await.unwrap();
        };
        let (_, reply) = tokio::join!(gui, forward_mcp_request(&state, &url, "test", &command));
        let reply = reply.unwrap();
        assert_eq!(reply["id"], "test-command");
        assert_eq!(reply["error"]["code"], -32001);
    }

    #[tokio::test]
    async fn mcp_http_loopback_auth_and_rpc() {
        let state = test_app_state();
        let token = "lsmcp_test_loopback_token".to_string();
        state.mcp.set_runtime_token(token.clone());
        let port = start_http_server(state.clone(), 0).await.expect("bind ephemeral port");
        let base = format!("http://127.0.0.1:{port}");

        let health = state.http.get(format!("{base}/health")).send().await.unwrap();
        assert_eq!(health.status().as_u16(), 200);

        let unauth = state
            .http
            .post(format!("{base}/mcp"))
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status().as_u16(), 401);

        let bad_origin = state
            .http
            .post(format!("{base}/mcp"))
            .header("Origin", "https://evil.example.com")
            .bearer_auth(&token)
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_origin.status().as_u16(), 403);

        let ok_init = state
            .http
            .post(format!("{base}/mcp"))
            .bearer_auth(&token)
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }))
            .send()
            .await
            .unwrap();
        assert_eq!(ok_init.status().as_u16(), 200);
        let init_json: Value = ok_init.json().await.unwrap();
        assert_eq!(init_json["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);

        state.mcp.stop_server();
    }
}
