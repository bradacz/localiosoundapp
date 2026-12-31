# Security Policy

## Security Model

LocalioSound Studio is designed as a **local-first** desktop application:

- **OS Keychain Vault:** Provider API keys, LLM keys, and optional cloud tokens are persisted exclusively via native OS keystores (`keyring` v3: macOS Keychain, Windows Credential Manager, Linux Secret Service) under the `com.localiolabs.localiosound` service identifier. When you enter a key in the Settings/Providers form, it briefly passes through ephemeral React component state and IPC solely to be saved into the vault; keys are never persisted to SQLite, `localStorage`, or exported Blueprints, never returned as raw values to JavaScript, and redacted from error messages.
- **SSRF & Same-Origin Guardrails:** Every outbound request made by AI provider drivers and LLM Co-pilots passes through `src-tauri/src/providers/security.rs::validate_provider_url`, blocking private/loopback/link-local/CGNAT IPv4, unique-local/link-local/IPv4-mapped IPv6, embedded URL credentials, and mismatched hosts. Account Bearer tokens are restricted strictly to the configured cloud origin (`validate_same_origin_url`), and URL path identifiers are validated via `validate_path_segment`.
- **No Shell Injection / Strict CSP:** External browser URLs are parsed and validated (`https://` or local loopback `http://`) and launched without a shell on Windows (`rundll32.exe url.dll,FileProtocolHandler`). WebView CSP enforces `script-src 'self'` with zero inline scripts.
- **API Key Hygiene:** Google Gemini keys are sent exclusively via the `x-goog-api-key` header (never in query strings), and provider/LLM HTTP errors redact secrets before surfacing to the UI.
- **Signed Auto-Updates (Ed25519):** Updates downloaded from Bunny.net CDN are cryptographically verified by `tauri-plugin-updater` before installation.
- **PKCE S256 Sign-In:** Optional cloud authentication uses OAuth PKCE S256 with a local loopback listener that rejects invalid `state` parameters, ignores `/favicon.ico`, and attempts best-effort server-side device revocation upon sign-out.
- **Voice Consent & Local-Only Privacy:** Voice cloning, LoRA dataset building, Colab voice exports, and BYOK ElevenLabs voice sync require explicit owner consent (`CONSENT_REQUIRED`). Voice profiles and clips (`voice:*`) are permanently excluded from public LocalioSound catalog uploads (`sync.rs::is_public_upload_blocked`), and voice engine secrets live strictly in the OS Keychain.
- **Local CLI Agents & Producer Agent Guardrails:** Local subscription CLI agents (`agy`, `gemini`, `claude`, `codex`) are spawned directly via `tokio::process::Command` without a shell, validate any custom binary path against the expected executable basename, enforce read-only sandbox/tool flags where supported, and apply a 120-second timeout. Built-in Producer Agent proposals are filtered through an explicit action allowlist and never execute automatically without a user click.
- **Colab Archive & Local Worker Hardening:** Imported Google Colab ZIP archives are checked for path traversal (`..` / absolute paths) before extraction and canonicalized within the target directory. The optional local Python Voice Worker (`voice-worker/server.py`) binds strictly to `127.0.0.1:8880` and rejects cross-origin browser requests (`Origin` header check returning HTTP 403).
- **No Remote Telemetry for Local Sessions:** Local SQLite data (`studio.db`), audio takes, voice profiles, speech projects, and Style DNA remain on your device unless you explicitly choose to upload an eligible music track to LocalioSound Cloud.

## Supported Versions

Security fixes are applied to the latest release on the `main` branch (`1.x`).

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report security issues privately via email to **support@localiobuzz.com** with:
- A clear description of the issue and its potential impact.
- Reproduction steps or a minimal proof of concept.
- Your OS version and app version/commit hash.

We aim to acknowledge reports within 72 hours and coordinate a fix before public disclosure.
