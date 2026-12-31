# Architecture & Technical Reference

LocalioSound Studio is a standalone **Tauri 2** desktop application pairing a **React 19 + TypeScript + Tailwind v4** frontend (`app/`) with a compiled **Rust** backend (`src-tauri/`).

---

## 1. Repository Layout

```text
localiosoundapp/
├── app/                        # Standalone React 19 + Vite 6 + Tailwind v4 frontend
│   └── src/
│       ├── components/         # Sidebar, TopBar, StyleDnaBar, ComposerBar, TakeCard,
│       │                       # InspectorPanel, WaveformCanvas, SimilarTrackModal,
│       │                       # VoiceLabView, AudiobookView, VideoDubbingView,
│       │                       # ProducerAgentDrawer, AudioEditorModal, MultitrackMixerModal,
│       │                       # AiAssistModal, VideoMixPanel, VideoTimelineModal,
│       │                       # VersionTreeModal, LibraryView, AnalyticsView, ProvidersView,
│       │                       # QueueView, PromptTemplatesModal, ModelCompareModal,
│       │                       # TrashModal, BackupModal, AboutDialog, HelpPanel,
│       │                       # PrototypesModal, CuratorView, AccountView, TransportBar,
│       │                       # CommandPalette
│       ├── help/               # Bilingual offline Help manual (EN / CS)
│       ├── lib/
│       │   ├── ipc.ts          # Typed Tauri IPC bridge + browser preview fallback
│       │   ├── voiceApi.ts     # Typed Voice Lab, Audiobook & Dubbing IPC bridge
│       │   ├── audio-engine.ts # HMR-safe 4-slot A/B/C/D audio engine with LUFS matching
│       │   ├── catalog.ts      # Standalone genre & duration eligibility rules
│       │   ├── publishStatus.ts# Account-scoped curator status formatting helpers
│       │   └── actions.ts      # Cross-platform shortcut & environment labels
│       ├── i18n/strings.ts     # EN / CS UI strings
│       ├── styles/studio.css   # Dark / Light / System theme tokens
│       └── types.ts            # Shared TypeScript interfaces matching Rust structs
├── src-tauri/                  # Rust + Tauri 2 native backend
│   ├── capabilities/default.json
│   ├── icons/                  # .icns (macOS), .ico (Windows), PNG & Appx icons
│   ├── build.rs                # Injects macOS CFBundleVersion & build metadata
│   ├── tauri.conf.json         # Base config (unsigned local builds work out of the box)
│   ├── tauri.updater.conf.json # CI overlay enabling createUpdaterArtifacts: true
│   └── src/
│       ├── main.rs             # App bootstrap + 184 registered IPC commands
│       ├── mcp.rs              # Built-in MCP server (HTTP + --mcp stdio, 24 tools + 3 resources)
│       ├── voice.rs            # EN/CS normalizer, WER QA, EPUB/M4B, Dubbing M&E/atempo, LoRA dataset
│       ├── voice_db.rs         # SQLite tables for voice engines, profiles, projects, chapters, segments, jobs
│       ├── voice_commands.rs   # 37 Voice Lab, Audiobook & Video Dubbing IPC commands
│       ├── colab.rs            # Google Colab .ipynb + ZIP export/import (Voice LoRA & Batch Audiobook)
│       ├── producer_agent.rs   # Context-aware AI Producer chat + allowlisted clickable Studio actions
│       ├── db.rs               # Local SQLite (studio.db), trash, analytics & migrations
│       ├── secrets.rs          # Native OS Keychain (keyring v3) + write-through cache
│       ├── audio.rs            # Pure-Rust DSP: loop, extend, inpaint, EQ, stems, 128-pt peaks, QA
│       ├── studio_audio.rs     # Local import, sample-accurate editor, multitrack mixer, DAW export
│       ├── ai_assist.rs        # Local BPM/key/silence/energy/section analysis, Smart Cut, Mastering advice
│       ├── style.rs            # Goertzel chroma, Krumhansl key estimation, drift scoring
│       ├── video_studio.rs     # Accurate video preview, scene/speech detection, multi-clip timeline
│       ├── media.rs            # FFmpeg/FFprobe detection, offline video mix, file pickers
│       ├── backup.rs           # Portable project backup v2 (.lsstudio.tar: Music + Voice) with SHA-256 checks
│       ├── app_info.rs         # Identity, OS/DE detection, safe redacted diagnostics
│       ├── menu.rs             # Native OS menus (macOS, Windows, Linux)
│       ├── sync.rs             # PKCE S256 loopback auth, chunked upload, atomic status sync, voice:* publish block
│       ├── updater.rs          # Bunny.net Tauri v2 auto-updater (check/download/restart)
│       ├── prototypes.rs       # Labs 2.0 feasibility prototypes (hardware, archive diff, draft bundle)
│       └── providers/          # 11 music drivers, Custom HTTP Blueprint, 10 LLMs (4 CLI + 6 HTTP), SSRF guard
├── voice-worker/               # Optional local Python MLX/CUDA Voice & Whisper HTTP worker (127.0.0.1:8880)
├── scripts/
│   ├── check_versions.py       # Version parity checker across Cargo, package.json & tauri.conf
│   ├── test_check_versions.py  # Unit tests for version consistency checks
│   ├── publish_bunny.py        # Stdlib Python uploader for Bunny.net Storage & CDN purge
│   └── test_publish_bunny.py   # Unit tests for manifests, checksums, and dry-run CLI
└── .github/workflows/
    ├── ci.yml                  # Frontend + Rust + Python CI (macOS & Ubuntu)
    └── release.yml             # 3-OS build/sign → Bunny.net Storage release pipeline
```

---

## 2. Tauri IPC Command Reference (184 Commands)

All multi-argument commands use `#[tauri::command(rename_all = "snake_case")]`.

| Domain | Count | Commands |
| --- | --- | --- |
| **Sessions & Takes** | 9 | `list_sessions`, `create_session`, `update_session`, `delete_session`, `list_takes`, `generate_track`, `update_take`, `approve_take`, `delete_take` |
| **Social Cuts** | 4 | `create_social_cut`, `delete_cut`, `list_cuts`, `list_all_cuts` |
| **Style DNA & Studio DSP** | 10 | `get_session_style_dna`, `save_session_style_dna`, `extract_style_dna_from_take`, `pin_style_anchor`, `inpaint_take`, `extend_take`, `create_seamless_loop`, `apply_mastering_chain`, `separate_take_stems`, `export_project_sound_pack` |
| **Generation Queue & Costing** | 6 | `estimate_generation_cost_cmd`, `enqueue_generation_batch`, `run_generation_job`, `list_generation_queue`, `cancel_generation_job`, `clear_finished_generation_jobs` |
| **Import, Similar Style & Audio Studio** | 12 | `pick_local_audio_cmd`, `import_local_audio_cmd`, `build_similar_style_seed_cmd`, `inspect_wav_samples_cmd`, `get_take_edit_state_cmd`, `save_take_edit_state_cmd`, `render_edited_take_cmd`, `get_mixer_state_cmd`, `save_mixer_state_cmd`, `render_mixer_take_cmd`, `preview_daw_export_cmd`, `execute_daw_export_cmd` |
| **AI Analysis, Smart Cut, Mastering & Templates** | 10 | `analyze_take_audio_cmd`, `save_take_analysis_cmd`, `propose_smart_cuts_cmd`, `analyze_mastering_advice_cmd`, `render_mastering_preview_cmd`, `list_prompt_templates_cmd`, `save_prompt_template_cmd`, `delete_prompt_template_cmd`, `export_prompt_templates_json_cmd`, `import_prompt_templates_json_cmd` |
| **Smart Library & Analytics** | 11 | `update_take_annotations_cmd`, `list_collections_cmd`, `create_collection_cmd`, `delete_collection_cmd`, `toggle_take_collection_cmd`, `list_saved_filters_cmd`, `save_filter_cmd`, `delete_saved_filter_cmd`, `bulk_update_take_tags_cmd`, `find_duplicate_takes_cmd`, `get_production_analytics_cmd` |
| **AI Music Providers** | 9 | `list_providers`, `save_provider`, `delete_provider`, `test_provider`, `get_provider_credits`, `set_provider_secret`, `delete_provider_secret`, `export_provider_blueprint`, `import_provider_blueprint` |
| **LLM Co-pilot & CLI Agents** | 8 | `list_llms`, `save_llm`, `delete_llm`, `test_llm`, `detect_cli_agents_cmd`, `copilot_enhance_prompt`, `copilot_draft_lyrics`, `copilot_suggest_metadata` |
| **Voice Lab, Audiobooks & Dubbing** | 37 | `list_voice_engines_cmd`, `save_voice_engine_cmd`, `delete_voice_engine_cmd`, `test_voice_engine_cmd`, `list_voice_profiles_cmd`, `prepare_voice_sample_cmd`, `save_recorded_voice_sample_cmd`, `save_voice_profile_cmd`, `delete_voice_profile_cmd`, `synthesize_voice_clip_cmd`, `send_voice_clip_to_session_cmd`, `clone_voice_to_elevenlabs_cmd`, `list_voice_training_jobs_cmd`, `build_voice_training_dataset_cmd`, `list_pronunciation_rules_cmd`, `save_pronunciation_rule_cmd`, `delete_pronunciation_rule_cmd`, `preview_normalized_text_cmd`, `list_speech_projects_cmd`, `create_speech_project_cmd`, `delete_speech_project_cmd`, `get_speech_project_detail_cmd`, `pick_audiobook_file_cmd`, `import_audiobook_source_cmd`, `add_speech_segment_cmd`, `update_speech_segment_cmd`, `delete_speech_segment_cmd`, `generate_speech_segment_cmd`, `verify_speech_segment_qa_cmd`, `auto_cast_audiobook_llm_cmd`, `export_audiobook_cmd`, `prepare_video_dub_cmd`, `transcribe_video_dub_cmd`, `fit_dub_cue_isochrony_llm_cmd`, `extract_speaker_clone_from_dub_cmd`, `render_dub_preview_audio_cmd`, `render_video_dub_mp4_cmd` |
| **Google Colab GPU & Producer Agent** | 7 | `export_voice_lora_colab_cmd`, `pick_colab_file_cmd`, `import_voice_colab_checkpoint_cmd`, `export_audiobook_colab_cmd`, `import_audiobook_colab_wavs_cmd`, `producer_agent_chat_cmd`, `execute_producer_action_cmd` |
| **Built-in MCP Server** | 4 | `get_mcp_status`, `update_mcp_settings`, `regenerate_mcp_token`, `get_mcp_client_config` |
| **Cloud Auth, Sync & Devices** | 14 | `auth_begin_pkce`, `auth_exchange_code`, `auth_logout`, `account_me`, `get_cloud_url`, `open_external_url`, `list_desktop_devices`, `revoke_desktop_device_cmd`, `fetch_my_desktop_tracks_cmd`, `fetch_my_desktop_tracks_page_cmd`, `sync_published_statuses_cmd`, `download_authed_audio`, `publish_track`, `retry_upload_item` |
| **Library & Curator** | 6 | `list_upload_queue`, `fetch_cloud_library_cmd`, `curator_list_queue`, `curator_review_track`, `curator_revoke_track`, `fetch_curator_recent_tracks_cmd` |
| **Trash & Portable Backup** | 11 | `trash_session_cmd`, `trash_take_cmd`, `trash_cut_cmd`, `restore_trash_item_cmd`, `list_trash_cmd`, `preview_delete_impact_cmd`, `empty_trash_cmd`, `preview_project_backup`, `export_project_backup`, `pick_backup_archive`, `restore_project_backup` |
| **Video Mix & Multi-Clip Timeline** | 12 | `check_media_tools`, `probe_local_video`, `pick_local_video`, `render_offline_video_mix`, `reveal_in_finder`, `export_take_copy`, `render_accurate_video_preview_cmd`, `analyze_video_local_cmd`, `build_video_music_plan_cmd`, `get_video_timeline_cmd`, `save_video_timeline_cmd`, `render_multiclip_video_timeline_cmd` |
| **Storage, Settings & App Shell** | 10 | `get_storage_stats`, `cleanup_unapproved_takes`, `get_app_setting`, `set_app_setting`, `get_app_update_info`, `check_app_update`, `install_app_update`, `get_app_identity`, `get_safe_diagnostics`, `set_menu_language` |
| **Labs 2.0 Feasibility Prototypes** | 4 | `inspect_local_hardware_cmd`, `compare_backup_with_session_cmd`, `preview_localiobuzz_draft_cmd`, `export_localiobuzz_draft_cmd` |

> **Reference audio honesty:** Only `LocalAcestep` and `RunpodServerless` accept and transmit `reference_audio_base64` (`provider_sends_reference_audio`). All other providers guide style via the measured text profile, key, and BPM. `ComfyuiLocal` and DB rows dynamically enforce `supports_reference_audio = false` when loading providers.

---

## 3. Cross-Platform Behavior Matrix

| Capability | macOS | Windows | Linux |
| --- | --- | --- | --- |
| **Keychain vault (`keyring` v3)** | macOS Keychain (`apple-native`) | Windows Credential Manager (`windows-native`) | Secret Service (`sync-secret-service`) |
| **Video / audio file picker** | `osascript` native chooser | PowerShell `OpenFileDialog` (`CREATE_NO_WINDOW`) | `zenity` → fallback `kdialog` |
| **Reveal in folder** | `open -R` | `explorer /select,` | `xdg-open` parent directory |
| **Open external URL** | `open` | `cmd /C start` (`CREATE_NO_WINDOW`) | `xdg-open` |
| **FFmpeg H.264 encoder** | `h264_videotoolbox` | `h264_mf` | `libx264` |
| **Window top bar & menus** | Overlay traffic lights (`40px` drag spacer) + macOS menu bar | Native title bar (`8px` spacer) + menu | Native title bar (`8px` spacer) + GNOME/KDE menu |
| **Release bundles** | `.dmg` + signed `.app.tar.gz` | `.msi` + `.exe` (NSIS) | `.AppImage` + `.deb` |

All subprocess invocations of `ffmpeg`, `ffprobe`, `powershell`, and `cmd` on Windows use `CREATE_NO_WINDOW` (`0x0800_0000`) to avoid flashing console windows.

---

## 4. Security & Compliance

- **OS Keychain Vault:** API keys, LLM keys, and optional cloud tokens live strictly in native OS keystores under `com.localiolabs.localiosound`, backed by an in-memory write-through cache and delete-before-set overwrite logic. Secrets never enter WebView JS state and are redacted from error messages.
- **SSRF Protection:** Every outbound provider and LLM URL is validated through `src-tauri/src/providers/security.rs::validate_provider_url`. Loopback hosts are allowed exclusively for local engines (`local_acestep`, `comfyui_local`, `ollama`, `lm_studio`).
- **OAuth PKCE S256 & Account Isolation:** Optional cloud sign-in uses a random loopback port with strict `state` verification, `/favicon.ico` filtering, automatic window focus, best-effort server-side device revocation on logout, and atomic per-account status reconciliation (`BEGIN IMMEDIATE` / `COMMIT` / `ROLLBACK`).
- **Idempotency & Billing Safety:** Generation queue transitions are conditionally guarded (`WHERE status = 'queued'`), dropped connections/timeouts/5xx responses transition to `unknown_outcome`, and confirmed retries preserve `Idempotency-Key` headers.
- **Project Isolation & Shared-Media Protection:** Timeline saves/renders reject foreign-session clips (`TIMELINE_FOREIGN_CLIP`), reference audio enforces session ownership (`REFERENCE_FOREIGN_SESSION`), and Trash emptying protects files still referenced by any active project timeline or mixer state.
- **Signed Auto-Updates (Ed25519):** Release builds compile in the Bunny.net HTTPS endpoint and public key (`LOCALIOSOUND_UPDATER_ENDPOINT`, `LOCALIOSOUND_UPDATER_PUBKEY`). `tauri-plugin-updater` cryptographically verifies every downloaded payload before installing and restarting.
- **EU AI Act Art. 50 Metadata:** Generated WAV files carry RIFF provenance metadata and SHA-256 digests (`DEFAULT_WAVEFORM_PEAK_BINS = 128` -> 256 hex chars, matching the cloud upload limit). Imported audio and its cuts/stems omit AI Act watermarks and remain strictly private.
- **Voice Privacy, Consent & Anti-Abuse:** Every voice clone, LoRA dataset, Colab voice export, and ElevenLabs voice sync enforces explicit `consent_confirmed == true` (`CONSENT_REQUIRED`). Voice clips sent to a Music Session carry `provider_origin = voice:*` and are hard-blocked from public catalog publishing (`sync.rs::is_public_upload_blocked`).
- **CLI Subscription Agents & Producer Agent Guardrails:** Local CLI agents (`agy`, `gemini`, `claude`, `codex`) execute directly via `tokio::process::Command` without a shell, validate custom executable basenames against an allowlist, pass read-only sandbox/tool flags, and enforce a 120s timeout. Producer Agent actions are restricted to an explicit allowlist and execute only when clicked by the user.
- **Colab ZIP & Local Worker Hardening:** Colab ZIP imports perform pre-flight Zip-Slip traversal checks + canonical path containment and PCM WAV validation. The optional local Python Voice Worker (`voice-worker/server.py`) binds strictly to `127.0.0.1:8880` and rejects cross-origin browser requests (`Origin` CSRF guard returning HTTP 403).
- **Live Credits & Balance Display (`get_provider_credits`):** Fetches remaining credits directly in `TopBar` and `ProvidersView` for **LocalioSound Cloud**, **ElevenLabs**, **RunPod** GraphQL (`clientBalance`), and **Custom HTTP / Suno Gateway**, with automatic refresh after generation.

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
