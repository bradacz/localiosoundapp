# Contributing to LocalioSound Studio

Thank you for contributing to **LocalioSound Studio**! This repository contains the standalone open-source Tauri 2 desktop app (`app/` React frontend + `src-tauri/` Rust backend).

## Local Development Setup

### Requirements
- **Node.js >= 22**
- **Rust** (`rustup` stable toolchain)
- **Tauri 2 CLI**: `cargo install tauri-cli --version "^2"`
- **Linux only**:
  ```bash
  sudo apt-get update
  sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libsecret-1-dev
  ```
- **Optional**: `ffmpeg` (for offline MP4 Video Mix & FLAC/Opus transcoding), `demucs` (for neural 4-stem separation).

### Running Locally
```bash
npm --prefix app ci
cd src-tauri && cargo tauri dev
```

## Verification Before Opening a PR

Please run all checks locally before submitting a pull request:

```bash
npm --prefix app run check
npm --prefix app run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

## Adding a New AI Provider or Blueprint

1. Define the `ProviderKind` variant, default capabilities, and distribution rights in `src-tauri/src/providers/types.rs`.
2. Implement the driver request/response logic in `src-tauri/src/providers/drivers.rs` (or use `custom_http.rs` for declarative HTTP Blueprints).
3. Validate every outbound URL with `providers::security::validate_provider_url` so SSRF guards remain intact.
4. Keep API keys exclusively in Rust via `crate::secrets` — never return raw secrets to the WebView or log them.
5. Add the provider template in `app/src/components/ProvidersView.tsx` and update the provider table in `README.md`.

## IPC Command Conventions

- Annotate every multi-argument Tauri command in `src-tauri/src/main.rs` with `#[tauri::command(rename_all = "snake_case")]` so TypeScript `invoke()` payloads in `app/src/lib/ipc.ts` match consistently.
- Keep `app/` completely standalone with zero relative imports outside this repository.

## Pull Request Checklist

- [ ] `npm --prefix app run check` and `npm --prefix app run build` pass with zero errors.
- [ ] `cargo check` and `cargo test` pass with zero new warnings.
- [ ] No secrets, `.db` files, or build artifacts (`target/`, `dist/`, `node_modules/`) are committed.
- [ ] UI changes work in both **Dark** and **Light** themes, and strings are added for both **EN** and **CS** (`app/src/i18n/strings.ts`).
- [ ] Security invariants (OS Keychain storage, SSRF validation, PKCE S256) are preserved.
