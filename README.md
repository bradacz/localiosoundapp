<div align="center">

# LocalioSound Studio

**Local-first, open-source AI music, voice, audiobook & video-dubbing studio for macOS, Windows & Linux — with a built-in native MCP server (`24` tools) and local CLI Agent Co-pilot for Codex, Antigravity, Gemini CLI & Claude.**<br>
Produce music and spoken audio in one native app: lock **Style DNA**, generate **full-length tracks (up to 10–30 min)** with **Google Lyria 4 / 3.5 (`Gemini API v1beta`)**, **Local ACE-Step**, **RunPod**, and 8 more engines; clone voices locally in **Voice Lab** (EN-first, CS-ready), produce **ACX M4B Audiobooks** with Whisper QA, dub videos with **M&E preservation**, run **Google Colab GPU** speaker adapter preparation and batch audiobook renders, chat with the built-in **AI Producer Agent**, and optionally publish curated music tracks to [LocalioSound](https://localiosound.com).

[![MCP Ready](https://img.shields.io/badge/MCP-Codex%20%C2%B7%20Antigravity%20%C2%B7%20Claude-FF5A36)](#-control-studio-from-codex-antigravity--claude-built-in-mcp-server)
[![Google Lyria 4 / 3.5](https://img.shields.io/badge/Google_Lyria-4_%2F_3.5_(v1beta)-4285F4?logo=google&logoColor=white)](#-ai-engine-hub-11-providers--6-co-pilot-llms)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8D8?logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-native-111827)](#prerequisites)
[![EU AI Act](https://img.shields.io/badge/EU%20AI%20Act-Art.%2050%20metadata-10B981)](#compliance--security)

[MCP (Codex · Antigravity · Claude)](#-control-studio-from-codex-antigravity--claude-built-in-mcp-server) · [Features](#-features) · [Screenshots](#-screenshots) · [AI Providers](#-ai-engine-hub-11-providers--6-co-pilot-llms) · [Architecture](ARCHITECTURE.md) · [Video Mix (FFmpeg)](#-offline-video-mix-ffmpeg) · [Quick Start](#-quick-start) · [Releasing](RELEASING.md)

<br />

<img src="docs/screenshots/studio-dark.png" alt="LocalioSound Studio — Dark Mode workspace with Style DNA, EQ Ribbon dropdown, AI & imported audio cards, Play/Pause/Stop transport with live time readout, and streamlined 5-section Inspector" width="100%" />

</div>

---

## Why LocalioSound Studio?

Most AI music tools live inside throwaway browser tabs with no project memory, no consistent sound across a series of tracks, and API keys pasted into third-party web forms.

**LocalioSound Studio** is built like a focused developer workstation (inspired by **Codex, Antigravity & Claude**, tailored for audio):

- **AI-Agent Native (Built-in MCP Server + CLI Co-pilots)** — control the entire studio directly from **Codex**, **Antigravity**, or **Claude** over local Streamable HTTP (`127.0.0.1:43118/mcp`) with live GUI updates, or `--mcp` stdio mode (**24 tools + 3 resources** covering Music + Voice built straight into the Rust binary). Or go the other direction: connect your locally signed-in **`agy`**, **`gemini`**, **`claude`**, or **`codex`** CLI directly inside Studio as a zero-API-key Co-pilot and **AI Producer Agent**.
- **Local-first & open source (MIT)** — sessions, takes, cuts, analyses, Style DNA, edit/mixer/timeline states, and waveform caches live in a local SQLite database (`studio.db`).
- **Your keys never leave your OS** — API keys are stored natively in **macOS Keychain**, **Windows Credential Manager**, or **Linux Secret Service** and never enter the JavaScript/WebView context.
- **No Node.js bridge or Docker required** — the backend is a single compiled Rust binary powered by Tauri 2.
- **Optional cloud sync** — use Studio 100% standalone offline/BYOK, or sign in via PKCE S256 to sync approved tracks to the public LocalioSound catalog (with curator review kept neatly out of the way in Settings).

---

## 🤖 Control Studio from Codex, Antigravity & Claude (Built-in MCP Server)

Turn **Codex**, **Antigravity**, or **Claude** into your hands-on AI music producer. Because the **MCP (Model Context Protocol)** server lives natively inside LocalioSound Studio's Rust backend, there is nothing extra to install — **no Node.js, no Python, no external wrapper**.

- **Streamable HTTP (`http://127.0.0.1:43118/mcp`)** — real-time live GUI sync (`studio://mcp-changed`) and live playback control (`play` / `pause` / `stop` across slots `A`–`D`) while the app is open.
- **stdio mode (`localiosound-desktop --mcp`)** — automatically forwards to the running GUI HTTP server when reachable for live UI updates, or runs headless directly against `studio.db` + OS Keychain for scripts and batch jobs.
- **Companion Skill & Plugin Pack** — ready-to-use workflow instructions and plugin manifest live in [`agent-plugin/`](agent-plugin/README.md) ([`SKILL.md`](agent-plugin/skills/localiosound-studio/SKILL.md) · [`antigravity/plugin.json`](agent-plugin/antigravity/plugin.json)).

### 3-Step Setup

1. Open **LocalioSound Studio → Settings → Built-in MCP Server** and toggle **Enable MCP**.
2. Pick your agent tab: **1. Codex**, **2. Antigravity**, or **3. Claude**.
3. Click **Copy** (automatically includes your OS Keychain Bearer token) and paste into your client config:

#### 1. Codex (`~/.codex/config.toml`)
```toml
[mcp_servers.localiosound_studio]
url = "http://127.0.0.1:43118/mcp"
http_headers = { Authorization = "Bearer <YOUR_MCP_TOKEN>" }
```
*(Or headless/auto-forwarding stdio: `command = "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop"`, `args = ["--mcp"]`.)*

#### 2. Antigravity (`~/.gemini/antigravity/mcp_config.json`)
```json
{
  "mcpServers": {
    "localiosound-studio": {
      "serverUrl": "http://127.0.0.1:43118/mcp",
      "headers": { "Authorization": "Bearer <YOUR_MCP_TOKEN>" }
    }
  }
}
```
*(Includes ready-to-use manifest at [`agent-plugin/antigravity/plugin.json`](agent-plugin/antigravity/plugin.json).)*

#### 3. Claude (`claude mcp add` / `claude_desktop_config.json`)
```bash
claude mcp add --transport http localiosound-studio http://127.0.0.1:43118/mcp \
  --header "Authorization: Bearer <YOUR_MCP_TOKEN>"
```
*(Claude Desktop stdio JSON snippet is one click away in Settings.)*

### 24 MCP Tools & 3 Resources

| Area | Tools / Resources |
| --- | --- |
| **Projects & Style DNA** | `list_sessions`, `create_session`, `get_style_dna`, `set_style_dna` |
| **Providers & Queue** | `list_providers` (redacted), `get_provider_credits`, `get_generation_queue` |
| **Music Generation** | `generate_track`, `generate_similar_track` (audio ref on `Local ACE-Step`, `RunPod`, `Google Lyria 4`) |
| **Import, DSP & Editing** | `import_audio`, `analyze_track`, `propose_smart_cuts`, `create_cut`, `split_stems`, `master_track` |
| **Video & Auditioning** | `analyze_video`, `list_takes`, `get_take_details`, `annotate_take`, `control_playback` |
| **Voice, Audiobooks & Dubbing** | `list_voice_profiles`, `list_speech_projects`, `create_speech_project`, `synthesize_voice_clip` (consent-enforced) |
| **Read-Only Resources** | `localiosound://sessions`, `localiosound://providers`, `localiosound://status` |

> **Security by Default:** Disabled out of the box (`enabled = false`), bound strictly to `127.0.0.1` with constant-time Bearer token auth (stored in OS Keychain), `Origin` validation (blocks browser DNS rebinding/CSRF), 2 MB payload cap, `allow_paid_generation = false` by default, configurable `max_variants_per_call` (`1–4`), and **live activity log** (last 50 calls) in Settings. **Public catalog publishing, emptying Trash, and reading/injecting raw API keys are permanently excluded from MCP.**

---

## 📸 Screenshots

| Voice Lab · Local Voice Cloning | Audiobook Studio · Chapters, Cast & Colab GPU |
| --- | --- |
| <img src="docs/screenshots/voice-lab.png" alt="Voice Lab with local private voice profiles, waveforms, and Quick Test Playground" width="100%" /> | <img src="docs/screenshots/audiobook-studio.png" alt="Audiobook Studio with chapter rail, cast assignments, Auto-Cast, Colab GPU export, Whisper QA, and ACX M4B export" width="100%" /> |
| Clone any consented voice locally (mic + VU meter or WAV/MP3), test live in the Inspector, or export a Google Colab GPU speaker adapter notebook. | Import `.txt`/`.md`/`.epub`, run LLM Auto-Cast and Whisper QA, batch-render on Google Colab GPU, and export chaptered ACX M4B. |

| Local CLI Agents (Zero Extra API Keys) | Built-in AI Producer Agent Drawer |
| --- | --- |
| <img src="docs/screenshots/providers-cli.png" alt="AI Engine Hub showing auto-detected Local Subscription CLI Agents for Antigravity, Gemini CLI, Claude Code, and Codex" width="100%" /> | <img src="docs/screenshots/producer-agent.png" alt="Built-in AI Producer Agent chat drawer with live session and voice context" width="100%" /> |
| Auto-detect and connect locally signed-in `agy`, `gemini`, `claude`, and `codex` CLIs in 1 click without paying for extra LLM API keys. | Context-aware AI Producer inside Studio proposing clickable actions (Style DNA, prompts, Auto-Cast, Colab exports) — never runs without your click. |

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

### Google Lyria 4 / 3.5 & Full-Length Track Generation
| Feature | What it does |
| --- | --- |
| **Google Lyria 4 / 3.5 (`Gemini API v1beta`)** | First-class Gemini API support with one-click presets for **`lyria-4`** (45–300s, vocals & lyrics, **direct audio reference** `inlineData`), **`lyria-3.5`** / **`lyria-3-pro-preview`** (15–180s, vocals & lyrics), **`lyria-3-clip-preview`** (30s loops), plus backward-compatible legacy Vertex AI (`lyria-002`, `:predict`). Includes live connection check (`GET /v1beta/models/{model}`) and accurate billing links (AI Studio vs. Cloud Console). |
| **Longer Tracks Across All Engines** | Raised default duration caps for range providers: **600s (10 min)** on `ACE-Step` / `RunPod` / `ComfyUI`, **480s (8 min)** on `fal.ai` / `Replicate` / `Suno`, **1200s (20 min)** on `Local CLI` / `Custom HTTP`, plus an optional per-provider **Max track duration (10–1800s / 30 min)** override inside AI Engine Hub. |
| **Long-Form Lyrics & Timeouts** | Scaled request & polling timeouts (`360–600s`), expanded duration presets in Composer / Similar Style / Model Compare / Templates, and lyric word cap raised from `900` to **`2,500` words** for full songs. |

### Audio Import & Generate Similar Style
| Feature | What it does |
| --- | --- |
| **Non-Destructive Audio Import** | Import local `WAV`, `FLAC`, `MP3`, `AAC`, `M4A`, or `OGG` files. The original file is preserved untouched, working audio stays plain (no EU AI Act watermark added), and imported tracks are blocked from public library publishing to protect copyrights. |
| **Automatic BPM & Key Detection** | Every imported file is analyzed locally on import for real BPM (confidence-gated), Krumhansl-Schmuckler key, loudness, dynamics, and spectral balance. |
| **Generate in a Similar Style** | One-click **Similar** dialog on imported or generated tracks builds a measured sonic profile and lets you pick **any target length** (within provider limits) and **custom tempo (BPM)** — overriding the Style DNA ±8 BPM clamp when desired. |
| **Transparent Reference Support** | Clearly displays whether the active engine sends **direct audio reference** + similarity strength slider (`Local ACE-Step`, `RunPod Serverless`, `Google Lyria 4`) or guides style via **measured text profile + key + BPM** (`LocalioSound Cloud`, `fal.ai`, `Replicate`, `ComfyUI`, `Google Lyria 3.5 / 3`, `ElevenLabs`, `Local CLI`, `Custom HTTP`). |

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

### Voice Studio (Voice Lab, Audiobooks, Video Dubbing & Google Colab GPU)
| Feature | What it does |
| --- | --- |
| **Voice Lab (EN-first, CS-ready)** | 3-step voice cloning wizard (file upload or live microphone recording with VU meter, FFmpeg 24 kHz mono prep & SNR QA), Quick Test Playground, 1-click **Send to Music Session / Mixer**, optional 1-click **ElevenLabs Instant Voice Clone (BYOK)**, and **Voice Dataset Builder** (8s 24 kHz slices + `metadata.csv`). All voices enforce explicit consent (`CONSENT_REQUIRED`) and are permanently blocked from public catalog publishing (`voice:*`). |
| **Audiobook Studio** | Import `.txt`, `.md`, or `.epub` (or paste scripts), sentence-level chapter chunking, **LLM Auto-Cast** for speakers & emotions, EN/CS text normalization + Pronunciation Dictionary, **Whisper STT QA** with Levenshtein WER checks, chapter playback, and **ACX M4B** (with chapters & `-20 LUFS`), Podcast MP3, or Master WAV export. |
| **Video Dubbing Studio** | 4-step pipeline: Demucs/DSP **M&E (Music & Effects) stem separation**, Whisper STT + speaker diarization, **LLM Isochrony Shorten** to fit original time slots, synced `Original / Dub Only / Dub + M&E` monitor, clamped `atempo` (`0.88–1.15`) audio timing fit, and MP4 mux export. |
| **Local Python Voice Worker** | Optional companion worker at [`voice-worker/server.py`](voice-worker/README.md) (`127.0.0.1:8880` with Origin CSRF guard) supporting **Chatterbox** (EN + Multilingual), **Kokoro-82M**, and **mlx-whisper / faster-whisper** + `VOICE_DRY_RUN=1` testing. |
| **Google Colab GPU Export & Import** | 1-click **Export Google Colab Notebook (`.ipynb` + ZIP)** in both **Voice Lab** (multi-clip speaker embedding averaging, ZIP import and confirmed local Chatterbox playback) and **Audiobook Studio** (batch GPU render with Chatterbox or Kokoro + 1-click `rendered_segments.zip` import with DSP QA & waveform peaks) — designed to leverage **Google AI Pro** monthly Colab GPU Compute Units. |
| **Built-in AI Producer Agent** | Context-aware chat drawer (`AI Agent` in TopBar or `⌘K`) powered by your selected local CLI Agent (`agy`, `gemini`, `claude`, `codex`) or LLM Co-pilot. Proposes clickable Studio actions (fill Music Composer, update Style DNA, create speech projects, add segments/pronunciation rules, run Auto-Cast, export Colab bundles) — never executes without your explicit click. |
| **Backup Manifest v2** | Portable project backups (`.lsstudio.tar`) archive Music sessions **plus** Voice Profiles (WAV + SHA-256), Speech Projects, Chapters, Segments, and Pronunciation Rules without ever exporting API secrets (backward compatible with v1). |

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
| Group | Provider ID | Name | Execution | Max Duration (Default) | Audio Reference | Default Distribution Rights |
| --- | --- | --- | --- | --- | --- | --- |
| **Cloud** | `localiosound_cloud` | LocalioSound Cloud | Async poll | Fixed `15 / 30s` | Text + BPM/key | `eligible_for_public_library` |
| **BYOK Cloud** | `runpod_serverless` | RunPod Serverless (ACE-Step) | Async poll | `5–600s` (10 min)* | Direct audio ref | `eligible_for_public_library` |
| **BYOK Cloud** | `fal_ai` | fal.ai (ACE-Step) | Async poll | `10–480s` (8 min)* | Text + BPM/key | `eligible_for_public_library` |
| **BYOK Cloud** | `replicate` | Replicate (ACE-Step) | Async poll | `10–480s` (8 min)* | Text + BPM/key | `eligible_for_public_library` |
| **BYOK Cloud** | `google_lyria` | Google Lyria 4 / 3.5 (Gemini API `v1beta`; legacy Vertex `lyria-002`) | Sync JSON | `45–300s` (`lyria-4`) / `15–180s` (`3.5`)* | Direct audio ref (`lyria-4`) / Text + key + BPM | `eligible_for_public_library` |
| **BYOK Cloud** | `elevenlabs_music` | ElevenLabs Music | Sync binary | `5–300s` (5 min)* | Text + key | `private_library_only` |
| **BYOK Cloud** | `suno_gateway` | Suno / Udio Gateway | Custom gateway | `10–480s` (8 min)* | Text + BPM/key | `private_library_only` |
| **Local AI** | `local_acestep` | Local ACE-Step (MPS / MLX / CUDA) | Sync binary | `5–600s` (10 min)* | Direct audio ref | `eligible_for_public_library` |
| **Local AI** | `comfyui_local` | Local ComfyUI (Workflow) | WebSocket | `5–600s` (10 min)* | Text + BPM/key | `eligible_for_public_library` |
| **Local AI** | `local_cli` | Local CLI / Custom Script | Subprocess | `5–1200s` (20 min)* | Text + BPM/key | `private_library_only` |
| **Custom** | `custom_http` | Universal Custom HTTP Adapter (Blueprint) | Configurable | `5–1200s` (20 min)* | Text + BPM/key | `private_library_only` |

<sub>*Range providers support an optional per-provider `max_duration_sec` override up to **`1800s` (30 min)** in AI Engine Hub. `LocalioSound Cloud` remains strictly fixed to `[15, 30]s`.</sub>

### Style-Aware LLM Co-pilot & Local CLI Subscription Agents (10 Options)
Used for prompt refinement, lyrics drafting, metadata suggestions, **Audiobook Auto-Cast**, **Video Dubbing Isochrony**, and the built-in **AI Producer Agent**:

- **Local CLI Subscription Agents (Zero extra API keys, auto-detected in AI Engine Hub):**
  - **Google Antigravity CLI (`agy`)** — Google AI Pro / Ultra (Gemini 4 Neon, Carbon, Hydrogen)
  - **Google Gemini CLI (`gemini`)** — Google AI Pro / Google Account
  - **Claude Code CLI (`claude`)** — personal Claude Pro / Max login (`--disallowedTools` read-only)
  - **OpenAI Codex CLI (`codex`)** — personal ChatGPT Plus / Pro login (`--sandbox read-only`)
- **Local & Cloud HTTP LLMs:**
  - **Ollama** (local, default `http://127.0.0.1:11434`)
  - **LM Studio** (local, default `http://127.0.0.1:1234`)
  - **OpenAI API**, **Anthropic API**, **Google Gemini API**, **OpenAI-compatible** endpoints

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
    CMD["184 Tauri IPC Commands<br/>(rename_all = snake_case)"]
    MCP["Built-in MCP Server (mcp.rs)<br/>HTTP 127.0.0.1 + --mcp stdio · 24 Tools<br/>(Codex · Antigravity · Claude)"]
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

**Optional — Neural 4-Stem Separation:**<br>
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

The native smoke test uses a temporary home directory and requires FFmpeg and ffprobe.
Run `cargo build --locked --manifest-path src-tauri/Cargo.toml`, then `python3 scripts/test_studio_mcp.py`.
For the offline browser smoke test, install Chrome and make `playwright-core` available to Node
(for example via `npm install --no-save --package-lock=false playwright-core` in the repository root).
Run `node scripts/test_studio_browser.cjs` after building the frontend.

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
├── agent-plugin/               # Companion MCP setup guide, skill & plugin manifest
│   ├── README.md               # 1. Codex · 2. Antigravity · 3. Claude setup guide
│   ├── skills/localiosound-studio/SKILL.md
│   └── antigravity/plugin.json
├── app/                        # React 19 + TypeScript + Vite 6 + Tailwind v4 UI
│   └── src/
│       ├── components/         # Sidebar, TopBar, StyleDnaBar, ComposerBar, TakeCard,
│       │                       # InspectorPanel, WaveformCanvas, SimilarTrackModal,
│       │                       # AudioEditorModal, MultitrackMixerModal, AiAssistModal,
│       │                       # VideoMixPanel, VideoTimelineModal, VersionTreeModal,
│       │                       # LibraryView, AnalyticsView, ProvidersView, QueueView,
│       │                       # PromptTemplatesModal, ModelCompareModal, TrashModal,
│       │                       # BackupModal, AboutDialog, HelpPanel, PrototypesModal,
│       │                       # McpSettingsCard, CuratorView, AccountView, TransportBar, CommandPalette
│       ├── help/               # Bilingual offline Help manual (EN / CS)
│       ├── lib/                # Typed IPC bridge, HMR-safe audio engine, catalog, status helpers
│       ├── i18n/               # EN / CS translations
│       └── styles/             # Dark / Light / System CSS tokens
├── src-tauri/                  # Rust + Tauri 2 native backend
│   ├── capabilities/           # Tauri v2 window/drag/shell permissions
│   └── src/
│       ├── main.rs             # 139 IPC commands, --mcp stdio & app bootstrap
│       ├── mcp.rs              # Built-in MCP server (HTTP + stdio for Codex, Antigravity, Claude)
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
