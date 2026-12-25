# Security Policy

## Security Model

LocalioSound Studio is designed as a **local-first** desktop application:

- **OS Keychain Vault:** Provider API keys, LLM keys, and optional cloud tokens are stored exclusively via native OS keystores (`keyring` v3: macOS Keychain, Windows Credential Manager, Linux Secret Service) under the `com.localiolabs.localiosound` service identifier. Raw secrets are never exposed to the JavaScript/WebView layer and are redacted from error messages.
- **SSRF Guardrails:** Every outbound request made by AI provider drivers and LLM Co-pilots passes through `src-tauri/src/providers/security.rs::validate_provider_url`. Local/loopback hosts are restricted to explicitly local engines (`local_acestep`, `comfyui_local`, `ollama`, `lm_studio`).
- **PKCE S256 Sign-In:** Optional cloud authentication uses OAuth PKCE S256 with a local loopback listener that rejects invalid `state` parameters, ignores `/favicon.ico`, and attempts best-effort server-side device revocation upon sign-out.
- **No Remote Telemetry for Local Sessions:** Local SQLite data (`studio.db`), audio takes, and Style DNA remain on your device unless you explicitly choose to upload an eligible track to LocalioSound Cloud.

## Supported Versions

Security fixes are applied to the latest release on the `main` branch (`1.x`).

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report security issues privately via email to **support@localiobuzz.com** with:
- A clear description of the issue and its potential impact.
- Reproduction steps or a minimal proof of concept.
- Your OS version and app version/commit hash.

We aim to acknowledge reports within 72 hours and coordinate a fix before public disclosure.
