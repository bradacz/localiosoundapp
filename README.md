<div align="center">

# LocalioSound Studio

**Local-first, open-source AI music studio for macOS, Windows & Linux.**  
Generate music with your own AI models or cloud keys, lock project-wide **Style DNA** across every cue, edit stems & loops in pure Rust DSP, mix directly onto video, and optionally publish curated tracks to [LocalioSound](https://localiosound.com).

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8D8?logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-native-111827)](#prerequisites)
[![EU AI Act](https://img.shields.io/badge/EU%20AI%20Act-Art.%2050%20metadata-10B981)](#compliance--security)

[Features](#-features) · [Screenshots](#-screenshots) · [Architecture](ARCHITECTURE.md) · [AI Providers](#-ai-engine-hub-11-providers--6-co-pilot-llms) · [Video Mix (FFmpeg)](#-offline-video-mix-ffmpeg) · [Quick Start](#-quick-start) · [Releasing](RELEASING.md) · [Český souhrn](#-český-souhrn)

<br />

<img src="docs/screenshots/studio-dark.png" alt="LocalioSound Studio — Dark Mode workspace with Style DNA, Take Stream, Waveform, Social Cut, and Style Drift Check" width="100%" />

</div>

---

## Why LocalioSound Studio?

Most AI music tools live inside throwaway browser tabs with no project memory, no consistent sound across a series of tracks, and API keys pasted into third-party web forms.

**LocalioSound Studio** is built like a focused developer workstation (inspired by **Antigravity / Codex**, tailored for audio):

- **Local-first & open source (MIT)** — sessions, takes, cuts, Style DNA, and waveform caches live in a local SQLite database (`studio.db`).
- **Your keys never leave your OS** — API keys are stored natively in **macOS Keychain**, **Windows Credential Manager**, or **Linux Secret Service** and never enter the JavaScript/WebView context.
- **No Node.js bridge or Docker required** — the backend is a single compiled Rust binary powered by Tauri 2.
- **Optional cloud sync** — use Studio 100% standalone offline/BYOK, or sign in via PKCE S256 to sync approved tracks to the public LocalioSound catalog (with curator review kept neatly out of the way in Settings).

---

## 📸 Screenshots

| Light Mode Studio | AI Engine Hub (11 Providers + 6 Co-pilots) |
| --- | --- |
| <img src="docs/screenshots/studio-light.png" alt="LocalioSound Studio Light Mode" width="100%" /> | <img src="docs/screenshots/providers-hub.png" alt="LocalioSound Studio AI Engine Hub" width="100%" /> |
| Full Light theme synced live with the `<canvas>` waveform renderer, Style DNA bar, and Social Cut editor. | Manage local & BYOK engines (`ACE-Step`, `RunPod`, `ComfyUI`, etc.) with keys stored strictly in your OS Keychain. |

<p align="center">
  <img src="docs/screenshots/settings-updates.png" alt="LocalioSound Studio Settings, Theme Selector, and Bunny.net Auto-Updates" width="88%" />
  <br />
  <sub>Settings & Account — optional PKCE cloud sign-in, Dark/Light/System theme selector, signed Bunny.net CDN auto-updates, and local cache management.</sub>
</p>

---

## ✨ Features

### Style Consistency & Music Direction
| Feature | What it does |
| --- | --- |
| **Project Style DNA** | Lock genre, musical key/scale, BPM range (`min`/`max`), mood, instrumentation, style strength, and negative prompt for an entire session. All values are automatically injected and clamped on generation. |
| **Reference Anchors** | Pin any winning take as a style anchor (`Anchor` toggle) so subsequent takes stay harmonically and sonically cohesive. |
| **Style Drift Check** | Pure-Rust audio fingerprinting using Goertzel 12-pitch chroma + Krumhansl-Schmuckler key estimation and 3-band spectral brightness. Scores every take (`Shoda XX%`) with detailed drift breakdown. |
| **Motif Pack Generator** | One-click batch generation of coordinated cues (`hero`, `loop`, `sting`, `bed`, etc.) locked to the session's Style DNA and automatically clamped to the active provider's duration limits. |
| **Section Timeline & Markers** | Build structured song prompts (`Intro → Verse → Chorus → Outro`) with per-section timing and descriptions inside the Composer Bar. |
| **Seed / Energy Matrix** | Generate multi-take variations sweeping across either deterministic seeds or energy levels to audition directions fast. |

### Editing, Mastering & Pure-Rust Audio DSP
| Feature | What it does |
| --- | --- |
| **A / B / C / D Auditioning + LUFS Match** | Instant 4-slot playback switching (`1`–`4`) with integrated loudness matching so louder takes don't fool your ears. |
| **Waveform Inpainting** | Select a time range directly on the waveform to regenerate or patch a specific segment without re-rolling the whole track. |
| **Extend & Outro** | Seamlessly extend an existing take or generate a clean musical ending. |
| **Seamless Loop Builder** | Pure-Rust crossfade loop generator for background beds, apps, games, and social reels. |
| **Mastering & Voiceover Pocket EQ** | Biquad EQ chain with optional loudness normalization and a voiceover-safe mid-band pocket for spoken commentary. |
| **4-Stem Separation** | Automatically uses local `demucs` CLI when available on `PATH` for neural separation; falls back seamlessly to a built-in pure-Rust multi-band + Mid/Side 4-stem DSP splitter. |
| **Social Cut & Sound Pack Export** | Sample-accurate trim cuts and bulk export of session stems/takes (all or kept-only) with optional LUFS normalization and VO pocket processing. |
| **11 Built-in Genres** | `Vintage Radio`, `Jazz`, `Rock`, `Pop`, `Melancholy`, `Cinematic`, `Electronic`, `Acoustic`, `Sport & Action`, `Ambient`, and `Lo-Fi` (localized in EN & CS). |

### Workspace & UX
- **3-panel studio layout** — Sessions sidebar, Take Stream + Composer Bar, Inspector + Audio Tools + Video Mix panel.
- **Dark / Light / System themes** — instant theme toggle in the TopBar, synced live with the `<canvas>` waveform renderer and pre-mount flash prevention.
- **Bilingual UI (EN / CS)** — full English and Czech interface.
- **Command Palette (`⌘K` / `Ctrl+K`)** — quick keyboard navigation, theme switching, and actions.
- **Local Keep / Curate workflow** — star takes locally (`Vybrat / Keep`) independently of optional cloud publishing.
- **Signed In-App Auto-Updates (Bunny.net CDN)** — automatic background update check, SHA/Ed25519 signature verification via `tauri-plugin-updater`, download progress bar, and one-click restart in Settings.

---

## 🧠 AI Engine Hub (11 Providers + 6 Co-pilot LLMs)

### Music Generation Providers
| Group | Provider ID | Name | Execution | Default Distribution Rights |
| --- | --- | --- | --- | --- |
| **Cloud** | `localiosound_cloud` | LocalioSound Cloud | Async poll | `eligible_for_public_library` |
| **BYOK Cloud** | `runpod_serverless` | RunPod Serverless (ACE-Step) | Async poll | `eligible_for_public_library` |
| **BYOK Cloud** | `fal_ai` | fal.ai (ACE-Step) | Async poll | `eligible_for_public_library` |
| **BYOK Cloud** | `replicate` | Replicate (ACE-Step) | Async poll | `eligible_for_public_library` |
| **BYOK Cloud** | `google_lyria` | Google Vertex / Lyria | Sync JSON/URL | `eligible_for_public_library` |
| **BYOK Cloud** | `elevenlabs_music` | ElevenLabs Music | Sync binary | `private_library_only` |
| **BYOK Cloud** | `suno_gateway` | Suno / Udio Gateway | Custom gateway | `private_library_only` |
| **Local AI** | `local_acestep` | Local ACE-Step (MPS / MLX / CUDA) | Sync binary | `eligible_for_public_library` |
| **Local AI** | `comfyui_local` | Local ComfyUI (Workflow) | WebSocket | `eligible_for_public_library` |
| **Local AI** | `local_cli` | Local CLI / Custom Script | Subprocess | `private_library_only` |
| **Custom** | `custom_http` | Universal Custom HTTP Adapter (Blueprint) | Configurable | `private_library_only` |

### Style-Aware LLM Co-pilot
Used for prompt refinement, bilingual metadata suggestions (`title_en`, `title_cs`, `genre`, `mood`, `tags`), and style guidance aligned with the active session's **Style DNA**:

- **Ollama** (local, default `http://127.0.0.1:11434`)
- **LM Studio** (local, default `http://127.0.0.1:1234`)
- **OpenAI**
- **Anthropic**
- **Google Gemini**
- **OpenAI-compatible** endpoints

---

## 🏗️ Architecture

```mermaid
flowchart LR
  subgraph UI["Frontend — app/ (React 19 + TypeScript + Vite 6 + Tailwind v4)"]
    SB["Sidebar<br/>Sessions + Bottom Settings/Account"]
    ST["Take Stream + Style DNA Bar<br/>+ Composer Bar + Waveform"]
    IN["Inspector + Audio Tools<br/>+ Video Mix + Transport (A/B/C/D)"]
  end

  subgraph CORE["Native Backend — src-tauri/ (Tauri 2 + Rust)"]
    CMD["68 Tauri IPC Commands<br/>(rename_all = snake_case)"]
    DB[("SQLite<br/>studio.db")]
    SEC["OS Keychain Vault<br/>(keyring v3)"]
    DSP["Pure-Rust Audio DSP & Style<br/>Chroma · Drift · EQ · Loop · Stems<br/>RIFF Art. 50 · SHA-256"]
    HUB["AI Engine Hub + LLM Co-pilot<br/>SSRF-validated HTTP / WebSocket / CLI"]
    SYNC["Cloud Sync & PKCE S256<br/>Loopback Auth + Chunked Upload"]
  end

  subgraph EXT["Optional External Tools & Services"]
    FF["FFmpeg / FFprobe<br/>(Offline MP4 Video Mix & FLAC/Opus)"]
    DM["Demucs CLI<br/>(Neural 4-stem separation)"]
    AI["Local / BYOK AI Models<br/>(ACE-Step, ComfyUI, RunPod, etc.)"]
    WEB["LocalioSound Cloud<br/>(Optional library publishing)"]
    BN["Bunny.net Storage & CDN<br/>(Signed releases & latest.json)"]
  end

  UI <-->|"Typed IPC"| CMD
  CMD --> DB
  CMD --> SEC
  CMD --> DSP
  CMD --> HUB
  CMD --> SYNC
  CMD -.->|"auto-update"| BN
  DSP -.->|"if on PATH"| DM
  DSP -.->|"video mix / transcode"| FF
  HUB <--> AI
  SYNC <-->|"HTTPS + OS token"| WEB
```

---

## 🎬 Offline Video Mix (FFmpeg)

Audio synthesis, editing, looping, mastering, Style Drift analysis, and pure-Rust 4-stem separation work **out of the box with zero external dependencies**.

For **offline MP4 Video Mix** (H.264 / Apple VideoToolbox hardware acceleration, stream copy, adaptive sidechain ducking) and **FLAC/Opus transcoding**, install `ffmpeg` (includes `ffprobe`):

- **macOS (Homebrew):**
  ```bash
  brew install ffmpeg
  ```
- **Windows (winget):**
  ```powershell
  winget install Gyan.FFmpeg
  ```
- **Linux (Ubuntu / Debian):**
  ```bash
  sudo apt-get update && sudo apt-get install -y ffmpeg
  ```

**Optional — Neural 4-Stem Separation:**  
Install [`demucs`](https://github.com/facebookresearch/demucs) (`pip install demucs`). When `demucs` is found on `PATH`, LocalioSound Studio automatically uses it for stem separation; otherwise it falls back to the built-in pure-Rust DSP splitter.

---

## 🚀 Quick Start

### Prerequisites
- **Node.js** `>= 22`
- **Rust** (`rustup` stable toolchain)
- **Tauri 2 CLI**: `cargo install tauri-cli --version "^2"`
- **Linux only** (Ubuntu/Debian system libraries):
  ```bash
  sudo apt-get update
  sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libsecret-1-dev
  ```
- *(Optional)* `ffmpeg` for offline MP4 Video Mix, `demucs` for neural stem separation.

### Development
```bash
git clone https://github.com/bradacz/localiosoundapp.git
cd localiosoundapp

# 1. Install frontend dependencies
npm --prefix app ci

# 2. Run the native Tauri 2 desktop app (starts Vite dev server automatically)
cd src-tauri
cargo tauri dev
```

To preview only the frontend UI in a browser (with mock preview fallback):
```bash
npm --prefix app run dev
```

### Tests & Verification
```bash
# TypeScript typecheck & production bundle
npm --prefix app run check
npm --prefix app run build

# Rust check & unit tests (includes OS Keychain & PKCE loopback tests)
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

### Production Build & Bunny.net Releases
```bash
cd src-tauri
cargo tauri build
```
Automated cross-platform releases are published to **Bunny.net Storage + Pull Zone CDN** (with signed `latest.json` for in-app auto-updates, `downloads.json`, and `SHA256SUMS.txt`):
- **macOS**: `.dmg` + signed `.app.tar.gz` (`aarch64-apple-darwin`)
- **Windows**: `.msi` & `.exe` (NSIS, `x86_64-pc-windows-msvc`)
- **Linux**: `.AppImage` & `.deb` (`x86_64-unknown-linux-gnu`)

See **[RELEASING.md](RELEASING.md)** for the live Bunny.net configuration (`https://releases.localiosound.com`), Ed25519 signing keys, and GitHub Variables/Secrets. Full architecture, IPC command list, and cross-platform matrix are documented in **[ARCHITECTURE.md](ARCHITECTURE.md)**.

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `⌘K` / `Ctrl+K` | Open / close Command Palette |
| `Space` | Play / Pause |
| `1` / `2` / `3` / `4` | Switch audition slot **A / B / C / D** (with LUFS loudness match) |
| `L` | Toggle Loop playback |
| `A` | Toggle Keep (`Vybrat`) on selected take |
| `↑` / `↓` | Select previous / next take in session |
| `⌘Enter` / `Ctrl+Enter` | Generate take(s) from Composer Bar |
| `Esc` | Close active popover / Command Palette |

---

## 🔒 Compliance & Security

- **Native OS Keychain (`keyring` v3):** Secrets are stored using `apple-native`, `windows-native`, or `sync-secret-service` (`com.localiolabs.localiosound`) and redacted from error messages and logs.
- **SSRF Protection:** Outbound provider and LLM URLs are validated before every request, with loopback explicitly restricted to local providers (`local_acestep`, `comfyui_local`, `ollama`, `lm_studio`).
- **OAuth PKCE S256:** Optional cloud sign-in uses a random loopback listener with `state` validation, favicon filtering, and automatic device revocation on sign-out.
- **EU AI Act Art. 50 Metadata:** Generated WAV files carry RIFF provenance metadata and SHA-256 digests so AI-origin tracks remain traceable and auditable.
- See [SECURITY.md](SECURITY.md) for vulnerability reporting.

---

## 📁 Project Structure

```text
localiosoundapp/
├── app/                        # React 19 + TypeScript + Vite 6 + Tailwind v4 UI
│   └── src/
│       ├── components/         # Sidebar, TopBar, StyleDnaBar, ComposerBar, TakeCard,
│       │                       # InspectorPanel, WaveformCanvas, VideoMixPanel,
│       │                       # ProvidersView, CuratorView, AccountView, TransportBar
│       ├── lib/                # Typed IPC bridge, audio engine (A/B/C/D + LUFS), catalog
│       ├── i18n/               # EN / CS translations
│       └── styles/             # Dark / Light / System CSS tokens
├── src-tauri/                  # Rust + Tauri 2 native backend
│   ├── capabilities/           # Tauri v2 window/drag/shell permissions
│   └── src/
│       ├── main.rs             # 64 IPC commands & app bootstrap
│       ├── db.rs               # SQLite studio.db + forward-compatible migrations
│       ├── secrets.rs          # OS Keychain vault + in-memory write-through cache
│       ├── audio.rs            # DSP: loop, extend, inpaint, mastering EQ, 4-stem split, QA
│       ├── style.rs            # Style DNA, chroma/key estimation, drift scoring
│       ├── sync.rs             # PKCE S256 auth, chunked upload, curator queue
│       └── providers/          # 11 music provider drivers, Custom HTTP, 6 LLM Co-pilots, SSRF guard
└── .github/                    # CI, cross-platform release workflow, issue/PR templates
```

---

## 🤝 Contributing & License

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a PR.

Licensed under the [MIT License](LICENSE) — Copyright © 2026 Localio Labs s.r.o.

---

## 🇨🇿 Český souhrn

**LocalioSound Studio** je open-source (MIT) desktopové AI hudební studio pro **macOS, Windows a Linux** postavené na **Tauri 2 + Rust + React 19**.

- **100 % lokální základ:** Projekty, nahrávky, střihy a Style DNA běží v lokální databázi SQLite (`studio.db`), API klíče jsou uloženy přímo v systémovém trezoru (macOS Keychain / Windows Credential Manager / Linux Secret Service).
- **Konzistentní styl v celém projektu:** **Style DNA** (žánr, tónina, BPM, nálada, nástroje), **Reference Anchors**, automatické měření odchylky (**Style Drift Check / Shoda XX%**), **Motif Pack**, **Section Timeline** a **Seed/Energy Matrix**.
- **Editace & čistý Rust DSP:** A/B/C/D přepínání se srovnáním hlasitosti (LUFS Match), Inpainting přímo na waveformě, Extend/Outro, Seamless Loop, Mastering + Voiceover Pocket EQ, 4-stem separace (s volitelným `demucs`) a export Sound Packu.
- **11 AI providerů + 6 LLM Co-pilotů:** Od lokálního **ACE-Step / ComfyUI / CLI** přes **RunPod, fal.ai, Replicate, Google Lyria, ElevenLabs, Suno Gateway** až po univerzální **Custom HTTP** adaptér; Co-pilot podporuje Ollama, LM Studio, OpenAI, Anthropic, Gemini a OpenAI-compatible API.
- **Offline Video Mix:** Pro export MP4 videa s hudbou (H.264 / VideoToolbox, sidechain ducking) a FLAC/Opus transkódování stačí nainstalovat `ffmpeg` (`brew install ffmpeg` na macOS).
- **Volitelné propojení s cloudem & auto-aktualizace:** Aplikace funguje plně samostatně; přihlášení do [localiosound.com](https://localiosound.com) přes PKCE S256 a kurátorské schvalování jsou volitelné a schované v Nastavení. Nové verze a in-app auto-update běží přes **Bunny.net Storage / CDN** (návod v [RELEASING.md](RELEASING.md)).
