---
name: localiosound-studio
description: Control LocalioSound Studio (for Codex, Antigravity, and Claude) via its built-in MCP server to manage sessions, Style DNA, audio analysis, cuts, stems, mastering, video cue plans, playback, and music generation.
---

# LocalioSound Studio MCP Workflow

Use this skill whenever driving **LocalioSound Studio** through the `localiosound-studio` MCP server (supported in **1. Codex**, **2. Antigravity**, and **3. Claude**).

## Core Operating Rules

1. **Always inspect providers & limits first**
   - Call `list_providers` (or read `localiosound://providers`) before generating music.
   - Check `capabilities.min_duration_sec`, `capabilities.max_duration_sec`, `capabilities.duration_mode` (`fixed_list` vs `range`), `capabilities.supports_vocals`, `capabilities.supports_reference_audio`, and `capabilities.billing_mode`.
   - Never assume a provider supports custom lengths or audio-to-audio references — `LocalioSound Cloud` is fixed `[15, 30]s`, while `Local ACE-Step`, `RunPod Serverless`, and `Google Lyria 4` support direct audio reference.

2. **Respect cost & permission guardrails**
   - `allow_paid_generation` defaults to `false`. If a user asks to generate with a paid/BYOK/Cloud provider and MCP returns a permission error, ask the user to enable **Allow paid generation** in **Settings → Built-in MCP Server**, or offer a `local_free` provider.
   - Respect `max_variants_per_call` (clamped `1–4`). Start with `variants: 1` when iterating.
   - Check balances with `get_provider_credits` before multi-variant batches on cloud providers.

3. **Keep project Style DNA consistent**
   - Call `list_sessions` and `get_style_dna` before generating follow-up tracks in an existing project.
   - Use `set_style_dna` to lock genre, musical key, BPM range, instruments, and negative elements before creating a coordinated soundtrack.

4. **Analyze before generating similar tracks or cutting**
   - For imported or existing takes, call `analyze_track` (or `get_take_details`) to inspect measured BPM, key, loudness, silence regions, and sections.
   - Call `generate_similar_track` with `reference_take_id` when matching an existing song; pass explicit `duration_sec` and `bpm` when the user wants a custom length or tempo.
   - Use `propose_smart_cuts` before `create_cut` so cuts stay beat-aligned.

5. **Post-production & video workflow**
   - Use `split_stems` (Demucs neural CLI if installed, else pure-Rust 4-band DSP fallback) and `master_track` (non-destructive) to produce derived takes without modifying originals.
   - Call `analyze_video` with optional `session_id` to detect scenes/speech and obtain local-first music cue suggestions.
   - Use `control_playback` (`play`, `pause`, `stop`, optional `take_id` and `slot` `A`–`D`) to audition results directly in the open desktop GUI.

6. **Boundaries (never attempt)**
   - Public catalog publishing, emptying Trash, and reading/injecting raw API keys are intentionally excluded from MCP. Direct the user to perform those actions in the Studio UI.
