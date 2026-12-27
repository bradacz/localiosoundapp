<div align="center">

# LocalioSound Studio

**Local-first, open-source AI music studio for macOS, Windows & Linux.**  
Generate music with your own AI models or cloud keys, import reference audio to generate similar tracks at any length and tempo, lock project-wide **Style DNA**, edit non-destructively with sample accuracy, analyze & master locally with pure-Rust DSP, mix onto multi-clip video timelines, and optionally publish curated tracks to [LocalioSound](https://localiosound.com).

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8D8?logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-native-111827)](#prerequisites)
[![EU AI Act](https://img.shields.io/badge/EU%20AI%20Act-Art.%2050%20metadata-10B981)](#compliance--security)

[Features](#-features) · [Screenshots](#-screenshots) · [Architecture](ARCHITECTURE.md) · [AI Providers](#-ai-engine-hub-11-providers--6-co-pilot-llms) · [Video Mix (FFmpeg)](#-offline-video-mix-ffmpeg) · [Quick Start](#-quick-start) · [Releasing](RELEASING.md) · [Český souhrn](#-český-souhrn)

<br />

<img src="docs/screenshots/studio-dark.png" alt="LocalioSound Studio — Dark Mode workspace with Style DNA, EQ Ribbon dropdown, AI & imported audio cards, Play/Pause/Stop transport with live time readout, and streamlined 5-section Inspector" width="100%" />

</div>

---

## Why LocalioSound Studio?

Most AI music tools live inside throwaway browser tabs with no project memory, no consistent sound across a series of tracks, and API keys pasted into third-party web forms.

**LocalioSound Studio** is built like a focused developer workstation (inspired by **Antigravity / Codex**, tailored for audio):

- **Local-first & open source (MIT)** — sessions, takes, cuts, analyses, Style DNA, edit/mixer/timeline states, and waveform caches live in a local SQLite database (`studio.db`).
- **Your keys never leave your OS** — API keys are stored natively in **macOS Keychain**, **Windows Credential Manager**, or **Linux Secret Service** and never enter the JavaScript/WebView context.
- **No Node.js bridge or Docker required** — the backend is a single compiled Rust binary powered by Tauri 2.
- **Optional cloud sync** — use Studio 100% standalone offline/BYOK, or sign in via PKCE S256 to sync approved tracks to the public LocalioSound catalog (with curator review kept neatly out of the way in Settings).

---

## 📸 Screenshots

| Light Mode Studio | Generate in a Similar Style |
| --- | --- |
| <img src="docs/screenshots/studio-light.png" alt="LocalioSound Studio Light Mode" width="100%" /> | <img src="docs/screenshots/similar-style.png" alt="Generate in a Similar Style modal with analyzed BPM/key/dynamics profile, audio-to-audio similarity slider, and custom duration/tempo controls" width="100%" /> |
| Full Light theme synced live with the `<canvas>` EQ waveform renderer, `EQ` dropdown, Play/Pause/Stop transport, and streamlined single-Title Inspector. | Automatic local analysis of imported or generated tracks with transparent audio-reference indicator (`Local ACE-Step` / `RunPod`) and free target duration & BPM overrides. |

| Local AI Analysis, Smart Cut & Mastering | AI Engine Hub (11 Providers + 6 Co-pilots) |
| --- | --- |
| <img src="docs/screenshots/ai-assist.png" alt="Local Analysis, Smart Cut and Mastering Assistant modal showing measured BPM, key, beats, energy curve, and editable sections" width="100%" /> | <img src="docs/screenshots/providers-hub.png" alt="LocalioSound Studio AI Engine Hub" width="100%" /> |
| Pure-Rust local DSP analysis (BPM, Krumhansl key, energy curve, editable sections), beat-aligned Smart Cut proposals, and loudness-matched Mastering Assistant. | Manage local & BYOK engines (`ACE-Step`, `RunPod`, `ComfyUI`, etc.) with live balance checks and keys stored strictly in your OS Keychain. |

<p align="center">
  <img src="docs/screenshots/settings-updates.png" alt="LocalioSound Studio Settings, Theme Selector, Bunny.net Auto-Updates, Trash, and Portable Backup" width="88%" />
  <br />
  <sub>Settings & Account — optional PKCE cloud sign-in, Dark/Light/System theme selector, signed Bunny.net CDN auto-updates, local cache cleanup, Trash & Restore, and portable project backups.</sub>
</p>

---

## ✨ Features

### Audio Import & Generate Similar Style
| Feature | What it does |
| --- | --- |
| **Non-Destructive Audio Import** | Import local `WAV`, `FLAC`, `MP3`, `AAC`, `M4A`, or `OGG` files. The original file is preserved untouched, working audio stays plain (no EU AI Act watermark added), and imported tracks are blocked from public library publishing to protect copyrights. |
| **Automatic BPM & Key Detection** | Every imported file is analyzed locally on import for real BPM (confidence-gated), Krumhansl-Schmuckler key, loudness, dynamics, and spectral balance. |
| **Generate in a Similar Style** | One-click **Similar** dialog on imported or generated tracks builds a measured sonic profile and lets you pick **any target length** (within provider limits) and **custom tempo (BPM)** — overriding the Style DNA ±8 BPM clamp when desired. |
| **Transparent Reference Support** | Clearly displays whether the active engine sends **direct audio reference (`reference_audio_base64`) + similarity strength slider** (`Local ACE-Step`, `RunPod Serverless`) or guides style via **measured text profile + key + BPM** (`LocalioSound Cloud`, `fal.ai`, `Replicate`, `ComfyUI`, `Google Lyria`, `ElevenLabs`, `Local CLI`, `Custom HTTP`). |

### 5 Equalizer Waveform Modes & Live Playback
| Feature | What it does |
| --- | --- |
| **5 Switchable EQ Curves** | Compact **`EQ`** dropdown in the Studio toolbar switches live across **Horizon** (FabFilter EQ curve + gradient), **Ribbon** (mirrored smooth curve + glow, default), **Osc** (precision oscilloscope line), **Dual EQ** (primary energy + transient detail lines), and **Hairline** (1 px EQ needles + top envelope). |
| **128-Point Smooth Rendering** | Newly generated, imported, and derived audio stores **128-point (256-hex)** waveforms rendered as smooth Catmull-Rom Bézier curves with distinct palettes: **orange** (`#FF5A36 → #FF8A3D`) for AI tracks and **blue/indigo** (`#38BDF8 → #818CF8`) for imported tracks. |
| **Explicit Play / Pause / Stop** | Dedicated, always-visible **Play**, **Pause**, and **Stop** controls on every track card, local library list, and bottom TransportBar with live elapsed time readout and click-to-seek directly on the EQ curve. |
| **A / B / C / D Auditioning + LUFS Match** | Instant 4-slot playback switching (`1`–`4`) with integrated loudness matching so louder takes never skew comparisons. |

### Style Consistency & Music Direction
| Feature | What it does |
| --- | --- |
| **Project Style DNA** | Lock genre, musical key/scale, BPM range (`min`/`max`), mood, instrumentation, style strength, and negative prompt for an entire session. |
| **Reference Anchors & Drift Check** | Pin winning takes as style anchors. Pure-Rust fingerprinting (Goertzel 12-pitch chroma + Krumhansl-Schmuckler key + 3-band spectral brightness) scores every take (`Style XX%`) with drift warnings. |
| **Motif Pack & Section Markers** | Batch-generate coordinated cues (`main`, `underscore`, `tension`, `sting`) clamped to provider limits, and build structured song prompts (`Intro → Verse → Chorus → Outro`). |
| **Seed / Energy Matrix & Generation Queue** | Persistent generation queue with idempotency keys, per-batch credit limits, cancellation, and safe retry classification (`failed` vs `unknown_outcome` to prevent accidental double billing). |

### Audio Editor, Multitrack Mixer, Smart Cut & Mastering
| Feature | What it does |
| --- | --- |
| **Sample-Accurate Audio Editor** | Non-destructive clip editor with split, trim, fade in/out, crossfade, gain, beat grid, and 20-step Undo/Redo. Original files stay untouched. |
| **Multitrack Mixer & DAW Export** | Multi-stem mixing with zero-sample-aligned `WAV` stem export, `markers.csv`, and `daw-session.json` (with automatic collision protection). |
| **Local AI Analysis & Smart Cut** | Offline DSP analysis detects BPM, key, silence regions, energy curve, and editable sections, plus beat-aligned `15 / 30 / 60s` Smart Cut proposals. |
| **Mastering Assistant** | Analyses LUFS, peak dBFS, dynamic range, and tonal balance with loudness-matched A/B preview before rendering. |
| **Pure-Rust DSP & Stem Separation** | Seamless Loop builder, offline DSP Inpaint / Extend / Outro (clearly tagged as DSP), and 4-stem separation (`demucs` neural CLI if available on `PATH`, falling back to built-in pure-Rust 4-band + Mid/Side splitter). |
| **Social Cut & Sound Pack Export** | Manual `15 / 30 / 60s` Social Cuts and bulk session Sound Pack export with optional LUFS normalization and voiceover-pocket EQ. |

### Video Studio, Organization & Desktop Polish
- **Multi-Clip Video Timeline & Analysis:** Offline FFmpeg video mixing (stream copy or hardware H.264), local speech & scene-change detection, local-first music cue planning, accurate 10–20s preview with content-hashed caching, and automatic silent-video padding.
- **Streamlined Single-Title Inspector:** Clean 5-section layout — **Basic Info** (unified **Title**, genre, mood, tags, file export, delete), **Studio Tools** (Audio Editor, AI Analysis/Smart Cut/Mastering, Style DNA, Split Stems), **Cuts & Offline DSP**, **Notes, Rating & QA** (personal 1–5 rating kept separate from `★ Kept`), and **Cloud Library (optional)**.
- **Smart Library & Version Tree:** Collections, saved filters, bulk tag editing, SHA-256 duplicate finder, production analytics, prompt templates (JSON import/export), side-by-side Model Compare, and branching Version Tree.
- **Trash & Portable Backups:** Safe soft-delete Trash with parent-chain restore and shared-media protection across projects, plus full portable project backup/restore archiving originals, nested Demucs stems, edit/mixer/timeline states, and integrity checksums.
- **Native Menus, Offline Help & Diagnostics:** OS-native menus (macOS, Windows, GNOME/KDE), bilingual offline Help (`F1` / `⌘?`), About dialog with release notes, safe redacted diagnostics, and **Bunny.net CDN** Ed25519-signed auto-updates.
- **Dark / Light / System Themes & Bilingual UI (EN / CS):** Live-synced with `<canvas>` waveforms and native menus.
- **Labs 2.0 (Feasibility Prototypes):** Hardware tier inspection, offline archive diff preview, and local LocalioBuzz concept draft bundler (local-only, never auto-publishes).

---

## 🧠 AI Engine Hub (11 Providers + 6 Co-pilot LLMs)

### Music Generation Providers
| Group | Provider ID | Name | Execution | Audio Reference | Default Distribution Rights |
| --- | --- | --- | --- | --- | --- |
| **Cloud** | `localiosound_cloud` | LocalioSound Cloud | Async poll | Text + BPM/key | `eligible_for_public_library` |
| **BYOK Cloud** | `runpod_serverless` | RunPod Serverless (ACE-Step) | Async poll | Direct audio ref | `eligible_for_public_library` |
| **BYOK Cloud** | `fal_ai` | fal.ai (ACE-Step) | Async poll | Text + BPM/key | `eligible_for_public_library` |
| **BYOK Cloud** | `replicate` | Replicate (ACE-Step) | Async poll | Text + BPM/key | `eligible_for_public_library` |
| **BYOK Cloud** | `google_lyria` | Google Vertex / Lyria | Sync JSON/URL | Text + key | `eligible_for_public_library` |
| **BYOK Cloud** | `elevenlabs_music` | ElevenLabs Music | Sync binary | Text + key | `private_library_only` |
| **BYOK Cloud** | `suno_gateway` | Suno / Udio Gateway | Custom gateway | Text + BPM/key | `private_library_only` |
| **Local AI** | `local_acestep` | Local ACE-Step (MPS / MLX / CUDA) | Sync binary | Direct audio ref | `eligible_for_public_library` |
| **Local AI** | `comfyui_local` | Local ComfyUI (Workflow) | WebSocket | Text + BPM/key | `eligible_for_public_library` |
| **Local AI** | `local_cli` | Local CLI / Custom Script | Subprocess | Text + BPM/key | `private_library_only` |
| **Custom** | `custom_http` | Universal Custom HTTP Adapter (Blueprint) | Configurable | Text + BPM/key | `private_library_only` |

### Style-Aware LLM Co-pilot
Used for prompt refinement, lyrics drafting, metadata suggestions, and style guidance aligned with the active session's **Style DNA**:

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
    ST["Take Stream + Style DNA Bar<br/>+ EQ Dropdown + Composer Bar"]
    IN["5-Section Inspector + Video Mix<br/>+ Modals + Transport (A/B/C/D)"]
  end

  subgraph CORE["Native Backend — src-tauri/ (Tauri 2 + Rust)"]
    CMD["135 Tauri IPC Commands<br/>(rename_all = snake_case)"]
    DB[("SQLite<br/>studio.db")]
    SEC["OS Keychain Vault<br/>(keyring v3)"]
    DSP["Pure-Rust DSP & Studio Audio<br/>Analysis · Editor · Mixer · Stems<br/>Chroma · Drift · RIFF Art. 50"]
    HUB["AI Engine Hub + LLM Co-pilot<br/>SSRF-validated HTTP / WebSocket / CLI"]
    SYNC["Cloud Sync, Backup & PKCE S256<br/>Portable ZIP · Trash · Account Isolation"]
  end

  subgraph EXT["Optional External Tools & Services"]
    FF["FFmpeg / FFprobe<br/>(Video Timeline, Mix & Audio Decode)"]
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

For **offline MP4 Video Mix & multi-clip timeline rendering** (H.264 / Apple VideoToolbox hardware acceleration, stream copy, adaptive sidechain ducking, accurate previews) and **compressed audio import/transcoding** (`FLAC`, `MP3`, `AAC`, `M4A`, `OGG`, `Opus`), install `ffmpeg` (includes `ffprobe`):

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
- *(Optional)* `ffmpeg` for offline MP4 Video Mix & codec import, `demucs` for neural stem separation.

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

# Rust check, clippy & unit tests (includes OS Keychain & PKCE loopback tests)
cargo check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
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
| `F1` / `⌘?` | Open offline contextual Help |
| `⌘,` / `Ctrl+,` | Open Settings & Account |
| `Space` | Play / Pause |
| `1` / `2` / `3` / `4` | Switch audition slot **A / B / C / D** (with LUFS loudness match) |
| `L` | Toggle Loop playback |
| `A` | Toggle Keep (`Vybrat`) on selected take |
| `↑` / `↓` | Select previous / next take in session |
| `⌘Enter` / `Ctrl+Enter` | Generate take(s) from Composer Bar |
| `Esc` | Close active modal / popover / Command Palette |

---

## 🔒 Compliance & Security

- **Native OS Keychain (`keyring` v3):** Secrets are stored using `apple-native`, `windows-native`, or `sync-secret-service` (`com.localiolabs.localiosound`) and redacted from error messages and logs.
- **SSRF Protection:** Outbound provider and LLM URLs are validated before every request, with loopback explicitly restricted to local providers (`local_acestep`, `comfyui_local`, `ollama`, `lm_studio`).
- **OAuth PKCE S256 & Account Isolation:** Optional cloud sign-in uses a random loopback listener with `state` validation, favicon filtering, automatic device revocation on sign-out, and per-account scoping of curator metadata.
- **EU AI Act Art. 50 Metadata:** Generated WAV files carry RIFF provenance metadata and SHA-256 digests; imported audio and derived cuts/stems never receive false AI provenance tags.
- See [SECURITY.md](SECURITY.md) for vulnerability reporting.

---

## 📁 Project Structure

```text
localiosoundapp/
├── app/                        # React 19 + TypeScript + Vite 6 + Tailwind v4 UI
│   └── src/
│       ├── components/         # Sidebar, TopBar, StyleDnaBar, ComposerBar, TakeCard,
│       │                       # InspectorPanel, WaveformCanvas, SimilarTrackModal,
│       │                       # AudioEditorModal, MultitrackMixerModal, AiAssistModal,
│       │                       # VideoMixPanel, VideoTimelineModal, VersionTreeModal,
│       │                       # LibraryView, AnalyticsView, ProvidersView, QueueView,
│       │                       # PromptTemplatesModal, ModelCompareModal, TrashModal,
│       │                       # BackupModal, AboutDialog, HelpPanel, PrototypesModal,
│       │                       # CuratorView, AccountView, TransportBar, CommandPalette
│       ├── help/               # Bilingual offline Help manual (EN / CS)
│       ├── lib/                # Typed IPC bridge, HMR-safe audio engine, catalog, status helpers
│       ├── i18n/               # EN / CS translations
│       └── styles/             # Dark / Light / System CSS tokens
├── src-tauri/                  # Rust + Tauri 2 native backend
│   ├── capabilities/           # Tauri v2 window/drag/shell permissions
│   └── src/
│       ├── main.rs             # 135 IPC commands & app bootstrap
│       ├── db.rs               # SQLite studio.db, trash, analytics, migrations
│       ├── secrets.rs          # OS Keychain vault + write-through cache
│       ├── audio.rs            # DSP: loop, extend, inpaint, mastering EQ, 4-stem split, 128-pt peaks
│       ├── studio_audio.rs     # Audio import, clip editor render, multitrack mixer, DAW export
│       ├── ai_assist.rs        # Local BPM/key/silence/energy/section analysis, Smart Cut, Mastering advice
│       ├── style.rs            # Style DNA, chroma/key estimation, drift scoring
│       ├── video_studio.rs     # Accurate video preview, speech/scene analysis, multi-clip timeline
│       ├── media.rs            # FFmpeg/FFprobe detection, offline video mix, file pickers
│       ├── backup.rs           # Portable project ZIP backup & restore with integrity checks
│       ├── app_info.rs         # Identity, OS/DE detection, safe redacted diagnostics
│       ├── menu.rs             # Native OS menus (macOS, Windows, Linux)
│       ├── updater.rs          # Bunny.net Tauri v2 auto-updater
│       ├── sync.rs             # PKCE S256 auth, chunked upload, atomic status sync
│       ├── prototypes.rs       # Labs 2.0 feasibility prototypes (hardware, archive diff, draft bundle)
│       └── providers/          # 11 music provider drivers, Custom HTTP, 6 LLM Co-pilots, SSRF guard
├── scripts/                    # Bunny.net publisher & version consistency checks
└── .github/                    # CI, cross-platform release workflow, issue/PR templates
```

---

## 🤝 Contributing & License

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a PR.

Licensed under the [MIT License](LICENSE) — Copyright © 2026 Localio Labs s.r.o.

---

## 🇨🇿 Český souhrn

**LocalioSound Studio** je open-source (MIT) desktopové AI hudební studio pro **macOS, Windows a Linux** postavené na **Tauri 2 + Rust + React 19**.

- **100 % lokální základ & bezpečnost:** Projekty, nahrávky, analýzy, střihy, stavy editoru/mixu/časové osy i Style DNA běží v lokální SQLite databázi (`studio.db`). API klíče jsou uloženy přímo v systémovém trezoru (macOS Keychain / Windows Credential Manager / Linux Secret Service).
- **Import hudby & „Vygenerovat v podobném stylu“:** Nedestruktivní import (`WAV`, `FLAC`, `MP3`, `AAC`, `M4A`, `OGG`) se zachováním originálu beze změny, automatické měření BPM a tóniny při importu a dialog **Podobná** s libovolnou cílovou délkou i vlastním tempem (obejde zámek ±8 BPM ve Style DNA). U každého poskytovatele je transparentně uvedeno, zda posílá přímou audio referenci (`Local ACE-Step`, `RunPod`), nebo jen textový profil + tóninu + BPM.
- **5 stylů EQ křivky & spolehlivé ovládání přehrávání:** Rozbalovací menu **`EQ`** v liště Studia (**Horizon**, **Ribbon**, **Osc**, **Dual EQ**, **Jehly / Hairline**), dvojnásobné rozlišení křivky (128 bodů), barevné odlišení vygenerovaných (oranžová) vs. importovaných (modrá/indigo) skladeb, samostatná tlačítka **Play / Pause / Stop** s živě běžícím časem a A/B/C/D přepínání se srovnáním hlasitosti (LUFS Match).
- **Nedestruktivní Audio Editor, Mixer & DAW export:** Klipový editor s přesností na vzorek (střih, fade, crossfade, 20 kroků zpět/vpřed), vícesstopý mixer a zarovnaný export stemů pro DAW (`WAV` + `markers.csv` + `daw-session.json` s ochranou proti přepsání).
- **AI Analýza, Smart Cut & Mastering Assistant:** Lokální DSP analýza BPM, tóniny, ticha, energetické křivky a sekcí, návrhy Smart Cut (`15 / 30 / 60 s`) a Mastering s hlasitostně srovnaným A/B náhledem.
- **Video Timeline & Offline Video Mix:** Víceklipová časová osa videa přes FFmpeg, lokální detekce scén a řeči, přesný 10–20s náhled s hashovanou cache, sidechain ducking a doplnění ticha u němých videí.
- **Přehledný Inspektor, knihovna, koš & zálohy:** Jednotné pole **Název**, 5 logických sekcí v Inspektoru, chytrá knihovna (kolekce, filtry, duplicity podle SHA-256, analytika), strom verzí, porovnání modelů, bezpečný **Koš** s ochranou sdílených médií a přenosné zálohy projektů.
- **11 AI providerů + 6 LLM Co-pilotů, offline nápověda & auto-aktualizace:** Nativní systémová menu, offline CS/EN nápověda (`F1` / `⌘?`), dialog O aplikaci s bezpečnou diagnostikou, volitelné PKCE S256 propojení s [localiosound.com](https://localiosound.com) a podepsané aktualizace přes **Bunny.net Storage / CDN** (návod v [RELEASING.md](RELEASING.md)).
