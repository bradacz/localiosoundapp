# Architecture & Technical Reference

LocalioSound Studio is a standalone **Tauri 2** desktop application pairing a **React 19 + TypeScript + Tailwind v4** frontend (`app/`) with a compiled **Rust** backend (`src-tauri/`).

---

## 1. Repository Layout

```text
localiosoundapp/
├── app/                        # Standalone React 19 + Vite 6 + Tailwind v4 frontend
│   └── src/
│       ├── components/         # Studio, Sidebar, TopBar, StyleDnaBar, ComposerBar,
│       │                       # TakeCard, InspectorPanel, WaveformCanvas, VideoMixPanel,
│       │                       # ProvidersView, LibraryView, QueueView, CuratorView,
│       │                       # AccountView, TransportBar, CommandPalette
│       ├── lib/
│       │   ├── ipc.ts          # Typed Tauri IPC bridge + browser preview fallback
│       │   ├── audio-engine.ts # 4-slot A/B/C/D Web Audio engine with LUFS matching
│       │   └── catalog.ts      # Standalone genre & duration eligibility rules
│       ├── i18n/strings.ts     # EN / CS UI strings
│       ├── styles/studio.css   # Dark / Light theme tokens
│       └── types.ts            # Shared TypeScript interfaces matching Rust structs
├── src-tauri/                  # Rust + Tauri 2 native backend
│   ├── capabilities/default.json
│   ├── icons/                  # .icns (macOS), .ico (Windows), PNG & Appx icons
│   ├── tauri.conf.json         # Base config (unsigned local builds work out of the box)
│   ├── tauri.updater.conf.json # CI overlay enabling createUpdaterArtifacts: true
│   └── src/
│       ├── main.rs             # App bootstrap + 68 registered IPC commands
│       ├── db.rs               # Local SQLite (studio.db) + forward-compatible migrations
│       ├── secrets.rs          # Native OS Keychain (keyring v3) + write-through cache
│       ├── audio.rs            # Pure-Rust DSP: loop, extend, inpaint, EQ, stems, QA
│       ├── style.rs            # Goertzel chroma, Krumhansl key estimation, drift scoring
│       ├── media.rs            # FFmpeg/FFprobe detection, offline video mix, file pickers
│       ├── sync.rs             # PKCE S256 loopback auth, chunked upload, curator API
│       ├── updater.rs          # Bunny.net Tauri v2 auto-updater (check/download/restart)
│       └── providers/          # 11 music drivers, Custom HTTP Blueprint, 6 LLMs, SSRF guard
├── scripts/
│   ├── publish_bunny.py        # Stdlib Python uploader for Bunny.net Storage & CDN purge
│   └── test_publish_bunny.py   # Unit tests for manifests, checksums, and dry-run CLI
└── .github/workflows/
    ├── ci.yml                  # Frontend + Rust + Python CI (macOS & Ubuntu)
    └── release.yml             # 3-OS build/sign → Bunny.net Storage release pipeline
```

---

## 2. Tauri IPC Command Reference (68 Commands)

All multi-argument commands use `#[tauri::command(rename_all = "snake_case")]`.

| Domain | Commands |
| --- | --- |
| **Sessions & Takes** (9) | `list_sessions`, `create_session`, `update_session`, `delete_session`, `list_takes`, `generate_track`, `update_take`, `approve_take`, `delete_take` |
| **Social Cuts** (3) | `create_social_cut`, `delete_cut`, `list_cuts` |
| **Style DNA & Studio DSP** (10) | `get_session_style_dna`, `save_session_style_dna`, `extract_style_dna_from_take`, `pin_style_anchor`, `inpaint_take`, `extend_take`, `create_seamless_loop`, `apply_mastering_chain`, `separate_take_stems`, `export_project_sound_pack` |
| **AI Music Providers** (9) | `list_providers`, `save_provider`, `delete_provider`, `test_provider`, `get_provider_credits`, `set_provider_secret`, `delete_provider_secret`, `export_provider_blueprint`, `import_provider_blueprint` |
| **LLM Co-pilot** (7) | `list_llms`, `save_llm`, `delete_llm`, `test_llm`, `copilot_enhance_prompt`, `copilot_draft_lyrics`, `copilot_suggest_metadata` |
| **Cloud Auth & Sync** (12) | `auth_begin_pkce`, `auth_exchange_code`, `auth_logout`, `account_me`, `get_cloud_url`, `open_external_url`, `list_desktop_devices`, `revoke_desktop_device_cmd`, `fetch_my_desktop_tracks_cmd`, `download_authed_audio`, `publish_track`, `retry_upload_item` |
| **Library & Curator** (5) | `list_upload_queue`, `fetch_cloud_library_cmd`, `curator_list_queue`, `curator_review_track`, `curator_revoke_track` |
| **Offline Video & Files** (6) | `check_media_tools`, `probe_local_video`, `pick_local_video`, `render_offline_video_mix`, `reveal_in_finder`, `export_take_copy` |
| **Storage & Settings** (4) | `get_storage_stats`, `cleanup_unapproved_takes`, `get_app_setting`, `set_app_setting` |
| **Auto-Updater** (3) | `get_app_update_info`, `check_app_update`, `install_app_update` |

> **Notes on low-level commands:** `set_provider_secret` and `get_session_style_dna` are exposed on `desktopApi` for tooling/programmatic use (the main UI passes secrets inline via `saveProvider` and hydrates Style DNA directly from `SessionRecord.style_dna_json`). `curator_revoke_track` is wired on the backend and `desktopApi` for curator moderation workflows; the embedded queue UI currently surfaces approve/reject via `curator_review_track`.

---

## 3. Cross-Platform Behavior Matrix

| Capability | macOS | Windows | Linux |
| --- | --- | --- | --- |
| **Keychain vault (`keyring` v3)** | macOS Keychain (`apple-native`) | Windows Credential Manager (`windows-native`) | Secret Service (`sync-secret-service`) |
| **Video file picker** | `osascript` native chooser | PowerShell `OpenFileDialog` (`CREATE_NO_WINDOW`) | `zenity` → fallback `kdialog` |
| **Reveal in folder** | `open -R` | `explorer /select,` | `xdg-open` parent directory |
| **Open external URL** | `open` | `cmd /C start` (`CREATE_NO_WINDOW`) | `xdg-open` |
| **FFmpeg H.264 encoder** | `h264_videotoolbox` | `h264_mf` | `libx264` |
| **Window top bar** | Overlay traffic lights (`40px` drag spacer) | Native title bar (`8px` spacer) | Native title bar (`8px` spacer) |
| **Release bundles** | `.dmg` + signed `.app.tar.gz` | `.msi` + `.exe` (NSIS) | `.AppImage` + `.deb` |

All subprocess invocations of `ffmpeg`, `ffprobe`, `powershell`, and `cmd` on Windows use `CREATE_NO_WINDOW` (`0x0800_0000`) to avoid flashing console windows.

---

## 4. Security & Compliance

- **OS Keychain Vault:** API keys, LLM keys, and optional cloud tokens live strictly in native OS keystores under `com.localiolabs.localiosound`, backed by an in-memory write-through cache and delete-before-set overwrite logic. Secrets never enter WebView JS state and are redacted from error messages.
- **SSRF Protection:** Every outbound provider and LLM URL is validated through `src-tauri/src/providers/security.rs::validate_provider_url`. Loopback hosts are allowed exclusively for local engines (`local_acestep`, `comfyui_local`, `ollama`, `lm_studio`).
- **OAuth PKCE S256:** Optional cloud sign-in uses a random loopback port with strict `state` verification, `/favicon.ico` filtering, automatic window focus, and best-effort server-side device revocation on logout.
- **Signed Auto-Updates (Ed25519):** Release builds compile in the Bunny.net HTTPS endpoint and public key (`LOCALIOSOUND_UPDATER_ENDPOINT`, `LOCALIOSOUND_UPDATER_PUBKEY`). `tauri-plugin-updater` cryptographically verifies every downloaded payload before installing and restarting.
- **EU AI Act Art. 50 Metadata:** Generated WAV files carry RIFF provenance metadata and SHA-256 digests.
- **Live Credits & Balance Display (`get_provider_credits`):** Fetches remaining credits directly in `TopBar` and `ProvidersView` for **LocalioSound Cloud** (`/api/v1/desktop/me`), **ElevenLabs** (`/v1/user/subscription`), **RunPod** GraphQL (`clientBalance`), and **Custom HTTP / Suno Gateway** (`balance_url`, `balance_path`, `balance_unit`), with automatic refresh after generation. Providers whose API keys do not expose billing balances display local SQLite usage stats (`takes` + minutes) and a quick **Billing ↗** link.

---

## 5. Production Release Infrastructure (Bunny.net)

| Component | Live Configuration |
| --- | --- |
| **Public repo** | `https://github.com/bradacz/localiosoundapp` (`PUBLIC` — free GitHub Actions) |
| **CDN URL** | `https://releases.localiosound.com` (Cloudflare DNS-only `CNAME` → `localiosound-releases.b-cdn.net`) |
| **TLS** | Bunny Free Let's Encrypt SSL + Force SSL enabled |
| **Storage Zone** | `localiosound-releases` (`DE` Frankfurt, `storage.bunnycdn.com`) |
| **Updater manifest** | `https://releases.localiosound.com/releases/latest.json` (uploaded last + cache-purged) |
| **Direct downloads index** | `https://releases.localiosound.com/releases/latest/downloads.json` |

See [RELEASING.md](RELEASING.md) for the full release workflow and credential checklist.
