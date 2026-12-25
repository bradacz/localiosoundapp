import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AccountOverview,
  AppUpdateCheckResult,
  AppUpdateProgressEvent,
  CloudLibraryTrack,
  ConnectionTestResult,
  CuratorQueueItem,
  DesktopDeviceInfo,
  LlmView,
  MediaToolsStatus,
  MyDesktopTrack,
  PkceStartInfo,
  ProjectPackResult,
  ProviderCreditsInfo,
  ProviderKind,
  ProviderView,
  SecretStatus,
  SessionRecord,
  SessionStyleDna,
  StemFileOutput,
  StorageStats,
  SuggestedMetadata,
  TakeCutRecord,
  TakeRecord,
  UploadQueueRecord,
  VideoMixResult,
  VideoProbeResult,
} from '../types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function mediaUrlFromPath(path: string | null | undefined): string | null {
  if (!path) return null;
  if (path.startsWith('http://') || path.startsWith('https://') || path.startsWith('blob:')) return path;
  if (isTauriRuntime()) {
    return convertFileSrc(path);
  }
  return null;
}

async function call<T>(cmd: string, args?: Record<string, unknown>, fallback?: () => T | Promise<T>): Promise<T> {
  if (isTauriRuntime()) {
    return invoke<T>(cmd, args);
  }
  if (fallback) {
    return fallback();
  }
  throw new Error(`Tauri command '${cmd}' requires Desktop Studio runtime.`);
}

// ---------- Browser Preview Fallback Store ----------
const previewState = {
  sessions: [
    {
      id: 'sess_preview_1',
      title: 'Lost Age • Collection 1925',
      description: 'Browser preview mode — full native engine in Tauri Desktop app.',
      active_provider_id: 'prov_local_acestep',
      pinned_video_path: null,
      pinned_video_duration_sec: 18.4,
      style_dna_json: JSON.stringify({
        enabled: true,
        genre: 'cinematic',
        subgenre: 'noir',
        mood: 'suspense',
        musical_key: 'A minor',
        bpm_min: 96,
        bpm_max: 112,
        instruments: ['piano', 'strings', 'clockwork perc'],
        negative_elements: ['trap hats', 'heavy synth'],
        production_notes: 'Warm vintage room tone, soft transients for voiceover.',
        vocal_persona: 'instrumental',
        vocal_language: 'en',
        target_lufs: -16.0,
        anchor_take_ids: ['take_preview_1'],
        style_strength: 80,
      }),
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      archived: false,
      take_count: 2,
      approved_count: 1,
    },
    {
      id: 'sess_preview_2',
      title: 'SaaS Launch • Hero & Loop',
      description: 'Clean electronic background beds for product demo reel.',
      active_provider_id: 'prov_runpod',
      pinned_video_path: null,
      pinned_video_duration_sec: 30.0,
      style_dna_json: JSON.stringify({
        enabled: true,
        genre: 'electronic',
        subgenre: 'minimal',
        mood: 'uplifting',
        musical_key: 'D major',
        bpm_min: 118,
        bpm_max: 124,
        instruments: ['warm synth', 'plucks', 'tight kick'],
        negative_elements: ['vocals', 'distortion'],
        production_notes: '',
        vocal_persona: 'instrumental',
        vocal_language: 'en',
        target_lufs: -16.0,
        anchor_take_ids: [],
        style_strength: 75,
      }),
      created_at: new Date(Date.now() - 86400000).toISOString(),
      updated_at: new Date(Date.now() - 3600000).toISOString(),
      archived: false,
      take_count: 4,
      approved_count: 2,
    },
  ] as SessionRecord[],
  takes: [
    {
      id: 'take_preview_1',
      session_id: 'sess_preview_1',
      parent_take_id: null,
      title_en: 'Silent Clockwork Piano',
      title_cs: 'Klavír němého filmu',
      prompt: '1920s silent film piano, subtle clockwork percussion, suspenseful build',
      lyrics: null,
      genre: 'cinematic',
      mood: 'suspense',
      tags: ['piano', 'vintage', 'reveal'],
      bpm: 100,
      duration_sec: 30,
      duration_bucket: 'short_30',
      vocal_mode: 'instrumental',
      vocal_language: 'en',
      voiceover_safe: true,
      seed: 482911,
      provider_id: 'prov_local_acestep',
      provider_origin: 'local:acestep-mps',
      model_revision: 'ace-step-1.5-xl-turbo',
      status: 'ready',
      progress_pct: 100,
      phase: 'ready',
      error_message: null,
      external_job_id: null,
      file_path: null,
      audio_format: 'wav',
      file_bytes: 5_760_000,
      sha256: 'a9f10b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a',
      peaks_hex: '1828406880a8c0e0d098786090b8e8ffcca080586090c8f0e0b08860405880b0d8f0c8987058486898c0d8e0b088604038587898b09070584030282018120e',
      qa_json: JSON.stringify({
        duration_sec: 30,
        duration_bucket: 'short_30',
        sample_rate_hz: 48000,
        channels: 2,
        peak_dbfs: -1.1,
        estimated_lufs: -16.0,
        intro_silence_sec: 0.1,
        total_silence_ratio: 0.02,
        has_ai_act_marker: true,
        clipping_detected: false,
        passed: true,
        issues: [],
      }),
      style_match_json: JSON.stringify({
        score_pct: 96,
        status: 'locked',
        estimated_key: 'A minor',
        target_key: 'A minor',
        bpm_delta: 0,
        loudness_delta: 0.0,
        brightness_delta: 0.03,
        warnings: [],
      }),
      take_role: 'hero',
      approved: true,
      published_track_id: null,
      review_status: null,
      created_at: new Date(Date.now() - 120000).toISOString(),
      updated_at: new Date(Date.now() - 120000).toISOString(),
    },
    {
      id: 'take_preview_2',
      session_id: 'sess_preview_1',
      parent_take_id: 'take_preview_1',
      title_en: 'Clockwork Reveal Extended',
      title_cs: 'Gradace ozubených kol (delší verze)',
      prompt: '1920s silent film piano, stronger build at 12s, full orchestral lift, decisive final chord',
      lyrics: null,
      genre: 'cinematic',
      mood: 'epic',
      tags: ['piano', 'reveal', 'full'],
      bpm: 108,
      duration_sec: 90,
      duration_bucket: 'full',
      vocal_mode: 'instrumental',
      vocal_language: 'en',
      voiceover_safe: true,
      seed: 912344,
      provider_id: 'prov_local_acestep',
      provider_origin: 'local:acestep-mps',
      model_revision: 'ace-step-1.5-xl-turbo',
      status: 'ready',
      progress_pct: 100,
      phase: 'ready',
      error_message: null,
      external_job_id: null,
      file_path: null,
      audio_format: 'wav',
      file_bytes: 17_280_000,
      sha256: 'b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2',
      peaks_hex: '1422385068788898b0c8d0c0a08870607898b8d0e8f8fff0d8c0a8908098b8d8f0f8e8c8a8907860586880a0b8c8d8b09878605040383028201814100c0a08',
      qa_json: JSON.stringify({
        duration_sec: 90,
        duration_bucket: 'full',
        sample_rate_hz: 48000,
        channels: 2,
        peak_dbfs: -1.0,
        estimated_lufs: -15.8,
        intro_silence_sec: 0.2,
        total_silence_ratio: 0.03,
        has_ai_act_marker: true,
        clipping_detected: false,
        passed: true,
        issues: [],
      }),
      style_match_json: JSON.stringify({
        score_pct: 91,
        status: 'locked',
        estimated_key: 'A minor',
        target_key: 'A minor',
        bpm_delta: 0,
        loudness_delta: 0.2,
        brightness_delta: 0.08,
        warnings: [],
      }),
      take_role: 'outro',
      approved: false,
      published_track_id: null,
      review_status: null,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ] as TakeRecord[],
  cuts: [] as TakeCutRecord[],
  providers: [
    {
      id: 'prov_localiosound_cloud',
      kind: 'localiosound_cloud',
      name: 'LocalioSound Cloud',
      enabled: true,
      is_default: true,
      base_url: 'https://localiosound.com',
      model_id: 'ace-step-1.5-xl-turbo',
      endpoint_id: null,
      distribution_rights: 'eligible_for_public_library',
      allowed_host: 'localiosound.com',
      config_json: '{}',
      secret_status: { configured: false, masked_tail: null },
      capabilities: {
        billing_mode: 'localiosound_credits',
        execution_mode: 'async_poll',
        duration_mode: 'fixed_list',
        allowed_durations_sec: [15, 30],
        min_duration_sec: 15,
        max_duration_sec: 30,
        supports_vocals: true,
        supports_lyrics: true,
        supported_vocal_languages: ['en'],
        supports_bpm: true,
        supports_seed: true,
        supports_negative_prompt: false,
        supports_reference_audio: false,
        supports_continuation: false,
        supports_cancel: true,
        max_batch_size: 2,
        output_formats: ['wav'],
      },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    {
      id: 'prov_local_acestep',
      kind: 'local_acestep',
      name: 'Lokální ACE-Step (Mac MPS/MLX)',
      enabled: true,
      is_default: false,
      base_url: 'http://127.0.0.1:8000',
      model_id: 'ace-step-1.5-xl-turbo',
      endpoint_id: null,
      distribution_rights: 'eligible_for_public_library',
      allowed_host: '127.0.0.1',
      config_json: '{}',
      secret_status: { configured: false, masked_tail: null },
      capabilities: {
        billing_mode: 'local_free',
        execution_mode: 'sync_binary',
        duration_mode: 'range',
        allowed_durations_sec: null,
        min_duration_sec: 5,
        max_duration_sec: 240,
        supports_vocals: true,
        supports_lyrics: true,
        supported_vocal_languages: ['en', 'cs', 'sk', 'de', 'es', 'fr', 'other'],
        supports_bpm: true,
        supports_seed: true,
        supports_negative_prompt: false,
        supports_reference_audio: false,
        supports_continuation: true,
        supports_cancel: false,
        max_batch_size: 4,
        output_formats: ['wav', 'flac'],
      },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    {
      id: 'prov_runpod',
      kind: 'runpod_serverless',
      name: 'RunPod Serverless (ACE-Step)',
      enabled: true,
      is_default: false,
      base_url: 'https://api.runpod.ai',
      model_id: 'ace-step-1.5-xl-turbo',
      endpoint_id: 'ep-acestep-demo',
      distribution_rights: 'eligible_for_public_library',
      allowed_host: 'api.runpod.ai',
      config_json: '{}',
      secret_status: { configured: true, masked_tail: '9f3a' },
      capabilities: {
        billing_mode: 'byok_cloud',
        execution_mode: 'async_poll',
        duration_mode: 'range',
        allowed_durations_sec: null,
        min_duration_sec: 5,
        max_duration_sec: 240,
        supports_vocals: true,
        supports_lyrics: true,
        supported_vocal_languages: ['en', 'cs', 'sk', 'de', 'es', 'fr', 'other'],
        supports_bpm: true,
        supports_seed: true,
        supports_negative_prompt: true,
        supports_reference_audio: true,
        supports_continuation: true,
        supports_cancel: true,
        max_batch_size: 4,
        output_formats: ['wav', 'flac'],
      },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    {
      id: 'prov_comfyui',
      kind: 'comfyui_local',
      name: 'Local ComfyUI (WebSocket)',
      enabled: true,
      is_default: false,
      base_url: 'http://127.0.0.1:8188',
      model_id: 'comfyui-workflow',
      endpoint_id: null,
      distribution_rights: 'eligible_for_public_library',
      allowed_host: '127.0.0.1',
      config_json: '{}',
      secret_status: { configured: false, masked_tail: null },
      capabilities: {
        billing_mode: 'local_free',
        execution_mode: 'websocket',
        duration_mode: 'range',
        allowed_durations_sec: null,
        min_duration_sec: 5,
        max_duration_sec: 240,
        supports_vocals: true,
        supports_lyrics: true,
        supported_vocal_languages: ['en', 'cs', 'other'],
        supports_bpm: true,
        supports_seed: true,
        supports_negative_prompt: true,
        supports_reference_audio: true,
        supports_continuation: true,
        supports_cancel: false,
        max_batch_size: 4,
        output_formats: ['wav', 'flac'],
      },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ] as ProviderView[],
  llms: [
    {
      id: 'llm_ollama_local',
      kind: 'ollama',
      name: 'Ollama (Lokální)',
      enabled: true,
      is_default: true,
      base_url: 'http://127.0.0.1:11434',
      model_id: 'qwen2.5:7b',
      allowed_host: '127.0.0.1',
      secret_status: { configured: false, masked_tail: null },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    {
      id: 'llm_openai',
      kind: 'openai',
      name: 'OpenAI Co-pilot',
      enabled: true,
      is_default: false,
      base_url: 'https://api.openai.com',
      model_id: 'gpt-4.1-mini',
      allowed_host: 'api.openai.com',
      secret_status: { configured: true, masked_tail: 'k82d' },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ] as LlmView[],
  queue: [] as UploadQueueRecord[],
};

export const desktopApi = {
  listSessions: () => call<SessionRecord[]>('list_sessions', undefined, () => [...previewState.sessions]),
  createSession: (title: string, description = '', provider_id: string | null = null) =>
    call<SessionRecord>('create_session', { title, description, provider_id }, () => {
      const s: SessionRecord = {
        id: `sess_${crypto.randomUUID()}`,
        title,
        description,
        active_provider_id: provider_id,
        pinned_video_path: null,
        pinned_video_duration_sec: null,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
        archived: false,
        take_count: 0,
        approved_count: 0,
      };
      previewState.sessions.unshift(s);
      return s;
    }),
  updateSession: (args: {
    id: string;
    title?: string;
    description?: string;
    active_provider_id?: string | null;
    pinned_video_path?: string | null;
    pinned_video_duration_sec?: number | null;
  }) =>
    call<void>('update_session', args, () => {
      const target = previewState.sessions.find((s) => s.id === args.id);
      if (target) {
        if (args.title !== undefined) target.title = args.title;
        if (args.active_provider_id !== undefined) target.active_provider_id = args.active_provider_id;
        if (args.pinned_video_duration_sec !== undefined) target.pinned_video_duration_sec = args.pinned_video_duration_sec;
      }
    }),
  deleteSession: (id: string) =>
    call<void>('delete_session', { id }, () => {
      previewState.sessions = previewState.sessions.filter((s) => s.id !== id);
    }),

  listTakes: (session_id?: string) =>
    call<TakeRecord[]>('list_takes', { session_id }, () =>
      session_id ? previewState.takes.filter((t) => t.session_id === session_id) : [...previewState.takes],
    ),
  generateTrack: (input: {
    session_id: string;
    parent_take_id: string | null;
    provider_id: string;
    title_en?: string;
    title_cs?: string;
    prompt: string;
    lyrics: string | null;
    negative_prompt?: string | null;
    genre: string;
    mood: string;
    bpm: number;
    duration_sec: number;
    voice: string;
    vocal_language: string;
    voiceover_safe: boolean;
    seed?: number | null;
    demo_fallback?: boolean;
    musical_key?: string | null;
    sections_prompt?: string | null;
    generation_mode?: 'generate' | 'inpaint' | 'extend' | 'loop';
    energy_level?: number | null;
    role_hint?: string | null;
    seamless_loop?: boolean;
  }) =>
    call<TakeRecord>('generate_track', { input }, async () => {
      const id = `take_${crypto.randomUUID().slice(0, 8)}`;
      const bucket =
        input.duration_sec <= 20 ? 'short_15' : input.duration_sec <= 40 ? 'short_30' : input.duration_sec <= 75 ? 'medium_60' : 'full';
      const take: TakeRecord = {
        id,
        session_id: input.session_id,
        parent_take_id: input.parent_take_id,
        title_en: input.title_en || input.prompt.split(/\s+/).slice(0, 4).join(' '),
        title_cs: input.title_cs || input.prompt.split(/\s+/).slice(0, 4).join(' '),
        prompt: input.prompt,
        lyrics: input.lyrics,
        genre: input.genre,
        mood: input.mood,
        tags: ['desktop', input.genre],
        bpm: input.bpm,
        duration_sec: input.duration_sec,
        duration_bucket: bucket,
        vocal_mode: input.voice === 'instrumental' ? 'instrumental' : 'vocals',
        vocal_language: input.vocal_language,
        voiceover_safe: input.voiceover_safe,
        seed: input.seed ?? Math.floor(100000 + Math.random() * 899999),
        provider_id: input.provider_id,
        provider_origin: 'local:acestep-mps',
        model_revision: 'ace-step-1.5-xl-turbo-preview',
        status: 'ready',
        progress_pct: 100,
        phase: 'ready',
        error_message: null,
        external_job_id: null,
        file_path: null,
        audio_format: 'wav',
        file_bytes: input.duration_sec * 192000,
        sha256: 'preview'.padEnd(64, '0'),
        peaks_hex: '22446688aaccddffeeddccbbaa886644557799bbddeeffeeddccbb997755446688aacceeffeeddccbbaa886655443322446688aabbccaa886644332211223344',
        qa_json: JSON.stringify({
          duration_sec: input.duration_sec,
          duration_bucket: bucket,
          sample_rate_hz: 48000,
          channels: 2,
          peak_dbfs: -1.1,
          estimated_lufs: -16.0,
          intro_silence_sec: 0.1,
          total_silence_ratio: 0.02,
          has_ai_act_marker: true,
          clipping_detected: false,
          passed: true,
          issues: [],
        }),
        approved: false,
        published_track_id: null,
        review_status: null,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      };
      previewState.takes.push(take);
      return take;
    }),
  updateTake: (args: {
    id: string;
    title_en: string;
    title_cs: string;
    genre: string;
    mood: string;
    tags: string[];
    voiceover_safe: boolean;
  }) =>
    call<void>('update_take', args, () => {
      const t = previewState.takes.find((x) => x.id === args.id);
      if (t) Object.assign(t, args);
    }),
  approveTake: (id: string, approved: boolean) =>
    call<void>('approve_take', { id, approved }, () => {
      const t = previewState.takes.find((x) => x.id === id);
      if (t) t.approved = approved;
    }),
  deleteTake: (id: string) =>
    call<void>('delete_take', { id }, () => {
      previewState.takes = previewState.takes.filter((x) => x.id !== id);
    }),

  listCuts: (parent_take_id: string) =>
    call<TakeCutRecord[]>('list_cuts', { parent_take_id }, () =>
      previewState.cuts.filter((c) => c.parent_take_id === parent_take_id),
    ),
  createSocialCut: (input: {
    parent_take_id: string;
    label: string;
    start_sec: number;
    duration_sec: number;
    fade_in_sec?: number;
    fade_out_sec?: number;
  }) =>
    call<TakeCutRecord>('create_social_cut', { input }, () => {
      const cut: TakeCutRecord = {
        id: `cut_${crypto.randomUUID().slice(0, 8)}`,
        parent_take_id: input.parent_take_id,
        label: input.label,
        start_sec: input.start_sec,
        duration_sec: input.duration_sec,
        duration_bucket: input.duration_sec <= 20 ? 'short_15' : input.duration_sec <= 40 ? 'short_30' : 'medium_60',
        fade_in_sec: input.fade_in_sec ?? 0.25,
        fade_out_sec: input.fade_out_sec ?? 1.2,
        file_path: '',
        file_bytes: input.duration_sec * 192000,
        sha256: 'cut'.padEnd(64, '0'),
        peaks_hex: '446688aacceeffeeccaa886644557799bbddeeffddbb997755446688aacceeff',
        published_track_id: null,
        review_status: null,
        created_at: new Date().toISOString(),
      };
      previewState.cuts.unshift(cut);
      return cut;
    }),

  listProviders: () => call<ProviderView[]>('list_providers', undefined, () => [...previewState.providers]),
  saveProvider: (input: {
    id?: string;
    kind: ProviderKind;
    name: string;
    enabled?: boolean;
    is_default?: boolean;
    base_url?: string | null;
    model_id?: string | null;
    endpoint_id?: string | null;
    distribution_rights?: string;
    config_json?: string;
    api_key?: string;
  }) =>
    call<ProviderView>('save_provider', { input }, () => {
      const existing = previewState.providers.find((p) => p.id === input.id);
      if (existing) {
        Object.assign(existing, input);
        if (input.api_key) existing.secret_status = { configured: true, masked_tail: `••••${input.api_key.slice(-4)}` };
        return existing;
      }
      const created: ProviderView = {
        ...previewState.providers[1],
        id: `prov_${crypto.randomUUID().slice(0, 8)}`,
        kind: input.kind,
        name: input.name,
        base_url: input.base_url ?? null,
        model_id: input.model_id ?? null,
        endpoint_id: input.endpoint_id ?? null,
        distribution_rights: input.distribution_rights ?? 'private_library_only',
        config_json: input.config_json ?? '{}',
        secret_status: input.api_key
          ? { configured: true, masked_tail: `••••${input.api_key.slice(-4)}` }
          : { configured: false, masked_tail: null },
      };
      previewState.providers.push(created);
      return created;
    }),
  deleteProvider: (id: string) =>
    call<void>('delete_provider', { id }, () => {
      previewState.providers = previewState.providers.filter((p) => p.id !== id);
    }),
  testProvider: (id: string) =>
    call<ConnectionTestResult>('test_provider', { id }, () => ({
      ok: true,
      latency_ms: 42,
      status_code: 200,
      message: 'Preview režim: simulovaný test OK.',
    })),
  getProviderCredits: (provider_id: string) =>
    call<ProviderCreditsInfo>('get_provider_credits', { provider_id }, () => {
      const localTakes = previewState.takes.filter((t) => t.provider_id === provider_id);
      const localSec = localTakes.reduce((sum, t) => sum + t.duration_sec, 0);
      const prov = previewState.providers.find((p) => p.id === provider_id);
      const now = new Date().toISOString();
      if (prov?.kind === 'localiosound_cloud') {
        return {
          provider_id,
          supported: true,
          status: 'ok',
          badge_text: '42 kr.',
          remaining: 42,
          limit: null,
          unit: 'credits',
          billing_url: 'https://localiosound.com/cs/ucet/',
          local_take_count: localTakes.length,
          local_total_sec: localSec,
          checked_at: now,
          message: 'Pro · 42 kreditů k dispozici (preview)',
        };
      }
      if (prov?.kind === 'runpod_serverless') {
        return {
          provider_id,
          supported: true,
          status: 'ok',
          badge_text: '$12.40',
          remaining: 12.4,
          limit: null,
          unit: 'USD',
          billing_url: 'https://www.runpod.io/console/user/billing',
          local_take_count: localTakes.length,
          local_total_sec: localSec,
          checked_at: now,
          message: 'Zůstatek RunPod: $12.40 (preview)',
        };
      }
      return {
        provider_id,
        supported: false,
        status: 'ok',
        badge_text: null,
        remaining: null,
        limit: null,
        unit: null,
        billing_url: null,
        local_take_count: localTakes.length,
        local_total_sec: localSec,
        checked_at: now,
        message: 'Lokální běh zdarma — bez kreditů.',
      };
    }),
  setProviderSecret: (id: string, secret: string) =>
    call<SecretStatus>('set_provider_secret', { id, secret }, () => ({
      configured: true,
      masked_tail: `••••${secret.slice(-4)}`,
    })),
  deleteProviderSecret: (id: string) =>
    call<SecretStatus>('delete_provider_secret', { id }, () => ({ configured: false, masked_tail: null })),
  exportBlueprint: (id: string) =>
    call<string>('export_provider_blueprint', { id }, () =>
      JSON.stringify(previewState.providers.find((p) => p.id === id) ?? {}, null, 2),
    ),
  importBlueprint: (blueprint_json: string) => call<ProviderView>('import_provider_blueprint', { blueprint_json }),

  listLlms: () => call<LlmView[]>('list_llms', undefined, () => [...previewState.llms]),
  saveLlm: (input: {
    id?: string;
    kind: string;
    name: string;
    enabled?: boolean;
    is_default?: boolean;
    base_url?: string | null;
    model_id?: string | null;
    api_key?: string;
  }) =>
    call<LlmView>('save_llm', { input }, () => {
      const created: LlmView = {
        id: input.id || `llm_${crypto.randomUUID().slice(0, 8)}`,
        kind: input.kind,
        name: input.name,
        enabled: true,
        is_default: input.is_default ?? false,
        base_url: input.base_url ?? null,
        model_id: input.model_id ?? null,
        allowed_host: null,
        secret_status: input.api_key
          ? { configured: true, masked_tail: `••••${input.api_key.slice(-4)}` }
          : { configured: false, masked_tail: null },
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      };
      previewState.llms.push(created);
      return created;
    }),
  deleteLlm: (id: string) =>
    call<void>('delete_llm', { id }, () => {
      previewState.llms = previewState.llms.filter((l) => l.id !== id);
    }),
  testLlm: (id: string) =>
    call<ConnectionTestResult>('test_llm', { id }, () => ({
      ok: true,
      latency_ms: 28,
      status_code: 200,
      message: 'Preview režim: LLM připraven.',
    })),

  copilotEnhancePrompt: (args: {
    session_id?: string | null;
    prompt: string;
    genre: string;
    mood: string;
    bpm: number;
    duration_sec: number;
  }) =>
    call<string>('copilot_enhance_prompt', args, () =>
      `${args.prompt}, ${args.genre} production, ${args.mood} atmosphere, ${args.bpm} BPM, ${args.duration_sec}s arc with clean intro and decisive ending`,
    ),
  copilotDraftLyrics: (args: {
    session_id?: string | null;
    prompt: string;
    duration_sec: number;
    language: string;
  }) =>
    call<string>('copilot_draft_lyrics', args, () =>
      `[Intro]\nCity lights begin to glow\n[Chorus]\nMoving forward through the night\nChasing echoes in the light\n[Outro]\nFade into the morning sky`,
    ),
  copilotSuggestMetadata: (args: {
    session_id?: string | null;
    prompt: string;
    genre: string;
    mood: string;
  }) =>
    call<SuggestedMetadata>('copilot_suggest_metadata', args, () => ({
      title_en: 'Midnight Reveal Theme',
      title_cs: 'Půlnoční odhalení',
      genre: args.genre,
      mood: args.mood,
      tags: [args.genre, args.mood, 'social'],
    })),

  authBeginPkce: (lang?: string) => call<PkceStartInfo>('auth_begin_pkce', { lang: lang ?? 'cs' }),
  getCloudUrl: () => call<string>('get_cloud_url', undefined, () => 'https://localiosound.com'),
  onDesktopAuthComplete: async (
    handler: (payload: { ok: boolean; error?: string | null }) => void,
  ): Promise<() => void> => {
    if (!isTauriRuntime()) return () => {};
    return listen<{ ok: boolean; error?: string | null }>('desktop-auth-complete', (ev) => {
      handler(ev.payload);
    });
  },
  authExchangeCode: (args: {
    code: string;
    code_verifier: string;
    redirect_uri: string;
    device_name?: string;
  }) => call<{ connected: boolean; device_id: string }>('auth_exchange_code', args),
  authLogout: () => call<void>('auth_logout'),
  accountMe: () => call<AccountOverview>('account_me'),

  publishTrack: (args: {
    take_id: string;
    cut_id?: string | null;
    target_visibility: 'project_private' | 'social_library';
    attestations: {
      attest_ai_generated: boolean;
      attest_no_third_party_copyright: boolean;
      attest_license_grant: boolean;
    };
  }) =>
    call<{ track_id: string; review_status: string; visibility: string }>('publish_track', args),
  listUploadQueue: () => call<UploadQueueRecord[]>('list_upload_queue', undefined, () => [...previewState.queue]),
  fetchCloudLibrary: (args: { genre?: string; vocal?: string; duration_bucket?: string; q?: string }) =>
    call<{ items: CloudLibraryTrack[]; total: number }>('fetch_cloud_library_cmd', args, () => ({
      items: [],
      total: 0,
    })),

  curatorListQueue: () => call<{ items: CuratorQueueItem[]; total: number }>('curator_list_queue'),
  curatorReviewTrack: (track_id: string, payload: Record<string, unknown>) =>
    call<Record<string, unknown>>('curator_review_track', { track_id, payload }),
  curatorRevokeTrack: (track_id: string, payload: Record<string, unknown>) =>
    call<Record<string, unknown>>('curator_revoke_track', { track_id, payload }),

  getStorageStats: () =>
    call<StorageStats>('get_storage_stats', undefined, () => ({
      total_bytes: previewState.takes.reduce((a, b) => a + b.file_bytes, 0),
      take_count: previewState.takes.length,
      approved_count: previewState.takes.filter((t) => t.approved).length,
      unapproved_bytes: previewState.takes.filter((t) => !t.approved).reduce((a, b) => a + b.file_bytes, 0),
      unapproved_count: previewState.takes.filter((t) => !t.approved).length,
    })),
  cleanupUnapprovedTakes: () =>
    call<number>('cleanup_unapproved_takes', undefined, () => {
      const before = previewState.takes.length;
      previewState.takes = previewState.takes.filter((t) => t.approved || t.published_track_id);
      return before - previewState.takes.length;
    }),

  checkMediaTools: () =>
    call<MediaToolsStatus>('check_media_tools', undefined, () => ({
      ffmpeg_found: false,
      ffprobe_found: false,
      ffmpeg_path: null,
      ffprobe_path: null,
      version: null,
      recommended_video_encoder: 'h264_videotoolbox',
      platform: 'macos',
    })),
  probeLocalVideo: (video_path: string) => call<VideoProbeResult>('probe_local_video', { video_path }),
  pickLocalVideo: () => call<string | null>('pick_local_video', undefined, () => null),
  renderOfflineVideoMix: (input: {
    video_path: string;
    take_id: string;
    music_offset_sec?: number;
    fade_in_sec?: number;
    fade_out_sec?: number;
    short_music_mode?: 'once_fade' | 'seamless_loop';
    ducking_mode?: 'adaptive_sidechain' | 'constant' | 'none';
    ducking_db?: number;
    loudness_preset?: 'social' | 'youtube';
    video_mode?: 'copy' | 'hw_h264' | 'audio_only_wav';
  }) => call<VideoMixResult>('render_offline_video_mix', { input }),
  revealInFinder: (path: string) => call<void>('reveal_in_finder', { path }),
  exportTakeCopy: (take_id: string) => call<string>('export_take_copy', { take_id }),
  deleteCut: (id: string) =>
    call<void>('delete_cut', { id }, () => {
      previewState.cuts = previewState.cuts.filter((c) => c.id !== id);
    }),
  downloadAuthedAudio: (cache_id: string, audio_path: string) =>
    call<string>('download_authed_audio', { cache_id, audio_path }),
  listDesktopDevices: () =>
    call<{ devices: DesktopDeviceInfo[] }>('list_desktop_devices', undefined, () => ({ devices: [] })),
  revokeDesktopDevice: (device_id: string) =>
    call<{ revoked: boolean }>('revoke_desktop_device_cmd', { device_id }),
  fetchMyDesktopTracks: () =>
    call<{ items: MyDesktopTrack[]; total: number }>('fetch_my_desktop_tracks_cmd', undefined, () => ({
      items: [],
      total: 0,
    })),
  retryUploadItem: (id: string) =>
    call<{ track_id: string; review_status: string; visibility: string }>('retry_upload_item', { id }),
  openExternalUrl: (url: string) => call<void>('open_external_url', { url }),

  // Project Style DNA, Studio DSP & Sound Pack
  getSessionStyleDna: (session_id: string) =>
    call<SessionStyleDna>('get_session_style_dna', { session_id }, () => {
      const sess = previewState.sessions.find((s) => s.id === session_id);
      if (sess?.style_dna_json) {
        try {
          return JSON.parse(sess.style_dna_json) as SessionStyleDna;
        } catch {
          /* fall through */
        }
      }
      return {
        enabled: false,
        genre: 'cinematic',
        subgenre: '',
        mood: 'warm',
        musical_key: 'A minor',
        bpm_min: 92,
        bpm_max: 118,
        instruments: [],
        negative_elements: [],
        production_notes: '',
        vocal_persona: 'instrumental',
        vocal_language: 'en',
        target_lufs: -16.0,
        anchor_take_ids: [],
        style_strength: 75,
      };
    }),
  saveSessionStyleDna: (session_id: string, dna: SessionStyleDna) =>
    call<SessionStyleDna>('save_session_style_dna', { session_id, dna }, () => dna),
  extractStyleDnaFromTake: (take_id: string) =>
    call<SessionStyleDna>('extract_style_dna_from_take', { take_id }),
  pinStyleAnchor: (session_id: string, take_id: string, pinned: boolean) =>
    call<SessionStyleDna>('pin_style_anchor', { session_id, take_id, pinned }),
  inpaintTake: (args: { take_id: string; start_sec: number; end_sec: number; prompt: string }) =>
    call<TakeRecord>('inpaint_take', args),
  extendTake: (args: { take_id: string; add_sec: number; outro_mode: boolean; prompt: string }) =>
    call<TakeRecord>('extend_take', args),
  createSeamlessLoop: (take_id: string, crossfade_sec?: number) =>
    call<TakeRecord>('create_seamless_loop', { take_id, crossfade_sec }),
  applyMasteringChain: (args: {
    take_id: string;
    target_lufs: number;
    voiceover_pocket: boolean;
    warmth_eq: boolean;
    fade_in_sec?: number;
    fade_out_sec?: number;
  }) => call<TakeRecord>('apply_mastering_chain', args),
  separateTakeStems: (take_id: string) =>
    call<StemFileOutput[]>('separate_take_stems', { take_id }),
  exportProjectSoundPack: (args: {
    session_id: string;
    only_kept: boolean;
    normalize_lufs?: number | null;
    voiceover_pocket: boolean;
  }) => call<ProjectPackResult>('export_project_sound_pack', args),

  // App Settings & Persistence
  getAppSetting: (key: string) =>
    call<string | null>('get_app_setting', { key }, () => {
      try {
        return localStorage.getItem(`ls.setting.${key}`);
      } catch {
        return null;
      }
    }),
  setAppSetting: (key: string, value_json: string) =>
    call<void>('set_app_setting', { key, value_json }, () => {
      try {
        localStorage.setItem(`ls.setting.${key}`, value_json);
      } catch {
        /* ignore */
      }
    }),

  // App Auto-Updater (Bunny.net Storage / CDN)
  getAppUpdateInfo: () =>
    call<AppUpdateCheckResult>('get_app_update_info', undefined, () => ({
      current_version: '1.0.0',
      configured: false,
      endpoint: null,
      available: false,
      version: null,
      pub_date: null,
      notes: null,
      message: 'Browser preview mode — auto-updates run in the native desktop app.',
    })),
  checkAppUpdate: () =>
    call<AppUpdateCheckResult>('check_app_update', undefined, () => ({
      current_version: '1.0.0',
      configured: false,
      endpoint: null,
      available: false,
      version: null,
      pub_date: null,
      notes: null,
      message: 'Browser preview mode — auto-updates run in the native desktop app.',
    })),
  installAppUpdate: () => call<string>('install_app_update'),
  onAppUpdateProgress: async (
    handler: (payload: AppUpdateProgressEvent) => void,
  ): Promise<() => void> => {
    if (!isTauriRuntime()) return () => {};
    return listen<AppUpdateProgressEvent>('app-update-progress', (ev) => {
      handler(ev.payload);
    });
  },
};
