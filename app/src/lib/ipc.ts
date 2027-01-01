import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface SimilarStyleSeed {
  take_id: string;
  title_en: string;
  title_cs: string;
  is_imported: boolean;
  source_duration_sec: number;
  detected_bpm: number;
  bpm_confidence: number;
  detected_key: string;
  key_confidence: number;
  estimated_lufs: number;
  dynamic_range_db: number;
  spectral_brightness_hz: number;
  low_ratio: number;
  mid_ratio: number;
  high_ratio: number;
  suggested_genre: string;
  suggested_mood: string;
  suggested_prompt: string;
  tonal_summary_en: string;
  tonal_summary_cs: string;
  has_audio_file: boolean;
}
import type {
  AccountOverview,
  AccuratePreviewOptions,
  AccuratePreviewResult,
  AppIdentity,
  AppUpdateCheckResult,
  AppUpdateProgressEvent,
  ArchiveSyncPreview,
  AudioAnalysisReport,
  BackupExportResult,
  BackupPreview,
  CloudLibraryTrack,
  ColabAudiobookImportResult,
  ColabCheckpointImportResult,
  ColabExportResult,
  CollectionRecord,
  ConnectionTestResult,
  CostEstimate,
  CuratorPublishedTrack,
  CuratorQueueItem,
  DawExportOptions,
  DawExportPlanItem,
  DawExportResult,
  DeleteImpact,
  DesktopDeviceInfo,
  DetectedCliAgent,
  DiagnosticsSnapshot,
  DuplicateGroupRecord,
  EditorState,
  GenerationJobRecord,
  LlmView,
  LocalHardwareReport,
  LocalioBuzzDraftPreview,
  LocalioBuzzDraftResult,
  MasteringAdvice,
  McpChangedEvent,
  McpClientSnippet,
  McpSettings,
  McpStatusSnapshot,
  MediaToolsStatus,
  MixerRenderResult,
  MixerState,
  MusicCueSuggestion,
  MyDesktopTrack,
  PkceStartInfo,
  ProducerActionExecutionResult,
  ProducerChatResponse,
  ProducerChatTurn,
  ProductionAnalytics,
  ProjectPackResult,
  PromptTemplateRecord,
  ProviderCreditsInfo,
  ProviderKind,
  ProviderView,
  SavedFilterRecord,
  SecretStatus,
  SessionRecord,
  SessionStyleDna,
  SmartCutCandidate,
  StatusSyncReport,
  StemFileOutput,
  StorageStats,
  SuggestedMetadata,
  TakeCutRecord,
  TakeRecord,
  TrashOverview,
  UploadQueueRecord,
  VideoAnalysisReport,
  VideoMixResult,
  VideoProbeResult,
  VideoTimelineState,
  WavSampleInfo,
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
      take_count: 3,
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
      file_path: '/Users/studio/Music/silent-clockwork-piano.wav',
      audio_format: 'wav',
      file_bytes: 5_760_000,
      sha256: 'a9f10b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a',
      peaks_hex:
        '141a222a34404c56606c788492a0acb6c0c8d0d6dcded8ccbeb09e8e80746c748292a4b6c6d4e0ecf4fcf8eedecab49e8a7a7068707c8ca0b4c6d4e0e8e4d8c8b6a4928274685e56505866788aa0b2c2d0dce6eef4f6eee2d2beaa9684766c645e58524c4844403c3834302c2824201c1a1816141210100e0e0c0c0a0a080808',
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
      id: 'take_preview_3',
      session_id: 'sess_preview_1',
      parent_take_id: null,
      title_en: 'Acoustic Reference (FLAC Import)',
      title_cs: 'Akustická reference (FLAC import)',
      prompt: 'Imported local audio (FLAC)',
      lyrics: null,
      genre: 'import',
      mood: 'neutral',
      tags: ['import', 'flac'],
      bpm: 104,
      duration_sec: 72,
      duration_bucket: 'medium_60',
      vocal_mode: 'instrumental',
      vocal_language: 'en',
      voiceover_safe: true,
      seed: 0,
      provider_id: 'import_local',
      provider_origin: 'import:local-file',
      model_revision: 'import-flac',
      status: 'ready',
      progress_pct: 100,
      phase: 'ready',
      error_message: null,
      external_job_id: null,
      file_path: '/Users/studio/Music/acoustic-reference.flac',
      audio_format: 'flac',
      file_bytes: 14_220_000,
      sha256: 'c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5',
      peaks_hex:
        '18202a343c444e5a68768492a0aeb8c2cad2d8dedad0c4b6a89c90867e787478828e9caab8c6d2dce4eaf0f4f0e8dcd0c2b4a6988a7c70665e58545c6672808e9eacb8c4ced6dce2e8eee8e0d4c6b8a8988a7c70645a524a443e38322e2a2622201c1a1816141210100e0e0c0c0a0a0808080606060404040404040404040404',
      qa_json: JSON.stringify({
        duration_sec: 72,
        duration_bucket: 'medium_60',
        sample_rate_hz: 48000,
        channels: 2,
        peak_dbfs: -1.4,
        estimated_lufs: -15.6,
        intro_silence_sec: 0.08,
        total_silence_ratio: 0.01,
        has_ai_act_marker: false,
        clipping_detected: false,
        passed: true,
        issues: [],
      }),
      style_match_json: null,
      take_role: 'import',
      branch_name: 'Import',
      approved: false,
      published_track_id: null,
      review_status: null,
      source_origin_kind: 'imported',
      original_file_path: '/Users/studio/Music/acoustic-reference.flac',
      created_at: new Date(Date.now() - 60000).toISOString(),
      updated_at: new Date(Date.now() - 60000).toISOString(),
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
      file_path: '/Users/studio/Music/clockwork-reveal-extended.wav',
      audio_format: 'wav',
      file_bytes: 17_280_000,
      sha256: 'b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2',
      peaks_hex:
        '10161e263038424c566068727c848c949ca4aeb6bec6ced6dee4eaf0f4f8fcf6ece0d4c6b8aa9c8e8278706a646c788696a8b8c8d6e2ecf4fafefaf2e6d6c4b2a08e7e70665c544e5662708090a2b2c0ccd8e0e6eae4dad0c4b6a89a8c8074685e544c443e38322e2a26221e1a18161412100e0e0c0c0a0a0808060606040404',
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
      name: 'Local ACE-Step (MPS/MLX)',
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
        max_duration_sec: 600,
        supports_vocals: true,
        supports_lyrics: true,
        supported_vocal_languages: ['en', 'cs', 'sk', 'de', 'es', 'fr', 'other'],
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
        max_duration_sec: 600,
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
        max_duration_sec: 600,
        supports_vocals: true,
        supports_lyrics: true,
        supported_vocal_languages: ['en', 'cs', 'other'],
        supports_bpm: true,
        supports_seed: true,
        supports_negative_prompt: true,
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
      id: 'prov_google_lyria',
      kind: 'google_lyria',
      name: 'Google Lyria 4 (Gemini API)',
      enabled: true,
      is_default: false,
      base_url: 'https://generativelanguage.googleapis.com',
      model_id: 'lyria-4',
      endpoint_id: null,
      distribution_rights: 'eligible_for_public_library',
      allowed_host: 'generativelanguage.googleapis.com',
      config_json: '{}',
      secret_status: { configured: false, masked_tail: null },
      capabilities: {
        billing_mode: 'byok_cloud',
        execution_mode: 'sync_json_url',
        duration_mode: 'range',
        allowed_durations_sec: null,
        min_duration_sec: 45,
        max_duration_sec: 300,
        supports_vocals: true,
        supports_lyrics: true,
        supported_vocal_languages: ['en', 'cs', 'sk', 'de', 'es', 'fr', 'other'],
        supports_bpm: true,
        supports_seed: false,
        supports_negative_prompt: true,
        supports_reference_audio: true,
        supports_continuation: true,
        supports_cancel: false,
        max_batch_size: 2,
        output_formats: ['mp3', 'wav'],
      },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ] as ProviderView[],
  llms: [
    {
      id: 'llm_ollama_local',
      kind: 'ollama',
      name: 'Ollama (Local)',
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
    clear_pinned_video?: boolean;
  }) =>
    call<void>('update_session', args, () => {
      const target = previewState.sessions.find((s) => s.id === args.id);
      if (target) {
        if (args.title !== undefined) target.title = args.title;
        if (args.active_provider_id !== undefined) target.active_provider_id = args.active_provider_id;
        if (args.clear_pinned_video) {
          target.pinned_video_path = null;
          target.pinned_video_duration_sec = null;
        } else {
          if (args.pinned_video_path !== undefined) target.pinned_video_path = args.pinned_video_path;
          if (args.pinned_video_duration_sec !== undefined) target.pinned_video_duration_sec = args.pinned_video_duration_sec;
        }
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
    revision_of_track_id?: string | null;
    branch_name?: string | null;
    reference_take_id?: string | null;
    style_strength_override?: number | null;
    allow_custom_tempo?: boolean;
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
  listAllCuts: () =>
    call<TakeCutRecord[]>('list_all_cuts', undefined, () => [...previewState.cuts]),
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
      message: 'Preview mode: simulated connection test OK.',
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
          badge_text: '42 cr.',
          remaining: 42,
          limit: null,
          unit: 'credits',
          billing_url: 'https://localiosound.com/account/',
          local_take_count: localTakes.length,
          local_total_sec: localSec,
          checked_at: now,
          message: 'Pro · 42 credits available (preview)',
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
          message: 'RunPod balance: $12.40 (preview)',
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
        message: 'Local free run — no credits used.',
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
      message: 'Preview mode: LLM ready.',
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
    account_id: string;
    take_id: string;
    cut_id?: string | null;
    target_visibility: 'project_private' | 'social_library';
    attestations: {
      attest_ai_generated: boolean;
      attest_no_third_party_copyright: boolean;
      attest_license_grant: boolean;
    };

    expected_source_sha256?: string | null;
  }) =>
    call<{ track_id: string; review_status: string; visibility: string; status_verified?: boolean }>(
      'publish_track',
      args,
    ),
  listUploadQueue: () => call<UploadQueueRecord[]>('list_upload_queue', undefined, () => [...previewState.queue]),
  fetchCloudLibrary: (args: {
    genre?: string;
    vocal?: string;
    duration_bucket?: string;
    q?: string;
    cursor?: string;
  }) =>
    call<{ items: CloudLibraryTrack[]; total: number; next_cursor?: string | null }>(
      'fetch_cloud_library_cmd',
      args,
      () => ({
        items: [],
        total: 0,
        next_cursor: null,
      }),
    ),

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
    call<{ items: MyDesktopTrack[]; total: number; synced_track_ids?: string[] }>(
      'fetch_my_desktop_tracks_cmd',
      undefined,
      () => ({
        items: [],
        total: 0,
        synced_track_ids: [],
      }),
    ),
  retryUploadItem: (id: string) =>
    call<{ track_id: string; review_status: string; visibility: string; status_verified?: boolean }>(
      'retry_upload_item',
      { id },
    ),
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
      current_version: 'preview',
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
      current_version: 'preview',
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

  // App Identity, Safe Diagnostics & Native Menus (1.1 A)
  getAppIdentity: () =>
    call<AppIdentity>('get_app_identity', undefined, () => ({
      product_name: 'LocalioSound Studio',
      publisher: 'Localio Labs s.r.o.',
      version: 'preview',
      build_number: null,
      build_date: new Date().toISOString().slice(0, 10),
      git_sha: null,
      channel: 'preview',
      os_family: 'browser',
      desktop_env: 'linux_other',
      arch: 'web',
      install_type: 'browser_preview',
      auto_update_supported: false,
      license: 'MIT',
      copyright: '© 2026 Localio Labs s.r.o.',
    })),
  getSafeDiagnostics: (lang?: string) =>
    call<DiagnosticsSnapshot>('get_safe_diagnostics', { lang: lang ?? 'cs' }, () => ({
      product_name: 'LocalioSound Studio',
      version: 'preview',
      build_number: null,
      build_date: new Date().toISOString().slice(0, 10),
      git_sha: null,
      channel: 'preview',
      install_type: 'browser_preview',
      os_family: 'browser',
      desktop_env: 'linux_other',
      arch: 'web',
      lang: lang === 'en' ? 'en' : 'cs',
      updater_status: 'browser_preview',
      ffmpeg_available: false,
      ffprobe_available: false,
      demucs_available: false,
      summary_text:
        'Product: LocalioSound Studio\nMode: browser_preview\nNote: Use the native desktop app for real diagnostics.',
    })),
  setMenuLanguage: (lang: string) =>
    call<void>('set_menu_language', { lang }, () => {
      /* browser preview has no native menu bar */
    }),
  onStudioMenuAction: async (
    handler: (action: string) => void,
  ): Promise<() => void> => {
    if (!isTauriRuntime()) return () => {};

    return listen<{ action: string }>('studio-menu-action', (ev) => {
      if (ev.payload?.action) handler(ev.payload.action);
    });
  },
  // Stage 1.1 B: Separated History, Per-Batch Sync, Trash & Portable Backup
  fetchMyDesktopTracksPage: (args?: { limit?: number; cursor?: string | null }) =>
    call<{
      items: MyDesktopTrack[];
      total: number;
      has_more: boolean;
      next_offset: number | null;
      next_cursor: string | null;
    }>('fetch_my_desktop_tracks_page_cmd', args ?? {}, () => ({
      items: [],
      total: 0,
      has_more: false,
      next_offset: null,
      next_cursor: null,
    })),
  syncPublishedStatuses: (account_user_id?: string | null) =>
    call<StatusSyncReport>('sync_published_statuses_cmd', { account_user_id: account_user_id ?? null }, () => ({
      synced_track_ids: [],
      failed_track_ids: [],
      missing_on_server_ids: [],
      changes: [],
      verified_at: new Date().toISOString(),
      account_user_id: account_user_id ?? null,
    })),
  trashSession: (id: string) =>
    call<void>('trash_session_cmd', { id }, () => {
      previewState.sessions = previewState.sessions.filter((s) => s.id !== id);
    }),
  trashTake: (id: string) =>
    call<void>('trash_take_cmd', { id }, () => {
      previewState.takes = previewState.takes.filter((t) => t.id !== id);
    }),
  trashCut: (id: string) =>
    call<void>('trash_cut_cmd', { id }, () => {
      previewState.cuts = previewState.cuts.filter((c) => c.id !== id);
    }),
  restoreTrashItem: (kind: 'session' | 'take' | 'cut', id: string) =>
    call<void>('restore_trash_item_cmd', { kind, id }),
  listTrash: () =>
    call<TrashOverview>('list_trash_cmd', undefined, () => ({
      sessions: [],
      takes: [],
      cuts: [],
      total_items: 0,
      total_bytes: 0,
    })),
  previewDeleteImpact: (kind: 'session' | 'take' | 'cut', id: string) =>
    call<DeleteImpact>('preview_delete_impact_cmd', { kind, id }, () => ({
      kind,
      id,
      take_count: 1,
      cut_count: 0,
      derived_take_count: 0,
      active_queue_count: 0,
      total_bytes: 0,
    })),
  emptyTrash: () => call<number>('empty_trash_cmd', undefined, () => 0),
  previewProjectBackup: (session_id: string, include_video: boolean, include_voice_studio = false) =>
    call<BackupPreview>('preview_project_backup', { session_id, include_video, include_voice_studio }, () => ({
      session_id,
      session_title: 'Preview Session',
      include_voice_studio,
      voice_profiles: [],
      speech_projects: [],
      speech_segment_count: 0,
      pronunciation_rule_count: 0,
      excluded_reference_count: 0,
      files: [{ archive_path: 'manifest.json', source_name: null, bytes: 2048 }],
      preview_id: 'preview',
      take_count: 0,
      cut_count: 0,
      has_video: false,
      include_video,
      estimated_bytes: 4096,
      excluded_sensitive: ['API keys', 'Tokens', 'Local URLs'],
    })),
  exportProjectBackup: (
    session_id: string, include_video: boolean, output_path?: string | null,
    include_voice_studio = false, preview_id?: string,
  ) =>
    call<BackupExportResult>('export_project_backup', {
      session_id,
      include_video,
      include_voice_studio,
      preview_id,
      output_path: output_path ?? null,
    }),
  pickBackupArchive: () => call<string | null>('pick_backup_archive', undefined, () => null),
  restoreProjectBackup: (archive_path: string) =>
    call<SessionRecord>('restore_project_backup', { archive_path }),

  // ---------- Stage 1.2 IPC ----------
  estimateGenerationCost: (provider_id: string, variants: number, duration_sec: number) =>
    call<CostEstimate>('estimate_generation_cost_cmd', { provider_id, variants, duration_sec }, () => {
      const prov = previewState.providers.find((p) => p.id === provider_id);
      const billing = prov?.capabilities.billing_mode ?? 'byok_cloud';
      if (billing === 'local_free') {
        return {
          provider_id,
          billing_mode: billing,
          variants,
          duration_sec,
          amount_per_variant: 0,
          total_amount: 0,
          unit: 'local_free',
          source: 'local_runtime',
          estimated_at: new Date().toISOString(),
        };
      }
      if (billing === 'localiosound_credits') {
        return {
          provider_id,
          billing_mode: billing,
          variants,
          duration_sec,
          amount_per_variant: 1,
          total_amount: variants,
          unit: 'credits',
          source: 'localiosound_credit_table',
          estimated_at: new Date().toISOString(),
        };
      }
      return {
        provider_id,
        billing_mode: billing,
        variants,
        duration_sec,
        amount_per_variant: null,
        total_amount: null,
        unit: 'unknown',
        source: 'external_provider_unknown',
        estimated_at: new Date().toISOString(),
      };
    }),
  enqueueGenerationBatch: (input: {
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
    revision_of_track_id?: string | null;
    branch_name?: string | null;
    reference_take_id?: string | null;
    style_strength_override?: number | null;
    allow_custom_tempo?: boolean;
    variants: number;
    matrix_mode?: 'seed' | 'energy';
    max_batch_credits?: number | null;
  }) => call<GenerationJobRecord[]>('enqueue_generation_batch', { input }, () => []),
  runGenerationJob: (job_id: string, confirm_unknown_retry = false, only_if_queued = false) =>
    call<TakeRecord>('run_generation_job', { job_id, confirm_unknown_retry, only_if_queued }),
  listGenerationQueue: (limit = 200) =>
    call<GenerationJobRecord[]>('list_generation_queue', { limit }, () => []),
  cancelGenerationJob: (job_id: string) =>
    call<boolean>('cancel_generation_job', { job_id }, () => true),
  clearFinishedGenerationJobs: () =>
    call<number>('clear_finished_generation_jobs', undefined, () => 0),
  updateTakeAnnotations: (args: {
    id: string;
    branch_name?: string | null;
    user_notes?: string | null;
    rating?: number | null;
    color_label?: string | null;
  }) =>
    call<void>('update_take_annotations_cmd', args, () => {
      const target = previewState.takes.find((t) => t.id === args.id);
      if (target) {
        if (args.branch_name !== undefined) target.branch_name = args.branch_name;
        if (args.user_notes !== undefined) target.user_notes = args.user_notes;
        if (args.rating !== undefined) target.rating = args.rating;
        if (args.color_label !== undefined) target.color_label = args.color_label;
      }
    }),
  listCollections: () => call<CollectionRecord[]>('list_collections_cmd', undefined, () => []),
  createCollection: (name: string, color = '#FF5A36') =>
    call<CollectionRecord>('create_collection_cmd', { name, color }),
  deleteCollection: (id: string) => call<void>('delete_collection_cmd', { id }),
  toggleTakeCollection: (collection_id: string, take_id: string, included: boolean) =>
    call<void>('toggle_take_collection_cmd', { collection_id, take_id, included }),
  listSavedFilters: () => call<SavedFilterRecord[]>('list_saved_filters_cmd', undefined, () => []),
  saveFilter: (name: string, filter_json: string) =>
    call<SavedFilterRecord>('save_filter_cmd', { name, filter_json }),
  deleteSavedFilter: (id: string) => call<void>('delete_saved_filter_cmd', { id }),
  bulkUpdateTakeTags: (take_ids: string[], add_tags: string[], remove_tags: string[]) =>
    call<number>('bulk_update_take_tags_cmd', { take_ids, add_tags, remove_tags }, () => take_ids.length),
  findDuplicateTakes: () => call<DuplicateGroupRecord[]>('find_duplicate_takes_cmd', undefined, () => []),
  getProductionAnalytics: (period_days: number | null = 30, session_id: string | null = null) =>
    call<ProductionAnalytics>('get_production_analytics_cmd', { period_days, session_id }, () => ({
      period_days,
      session_id,
      total_takes: previewState.takes.length,
      total_audio_sec: previewState.takes.reduce((a, b) => a + b.duration_sec, 0),
      kept_takes: previewState.takes.filter((t) => t.approved).length,
      kept_ratio_pct: 0,
      rated_takes: 0,
      avg_rating: null,
      median_generation_ms: null,
      disk_usage_bytes: 0,
      curator_approved: 0,
      curator_pending: 0,
      curator_rejected: 0,
      curator_revoked: 0,
      by_provider: [],
      local_free_jobs: 0,
      localiosound_credit_jobs: 0,
      estimated_localiosound_credits: 0,
      external_unknown_jobs: 0,
    })),
  fetchCuratorRecentTracks: () =>
    call<{ items: CuratorPublishedTrack[] }>('fetch_curator_recent_tracks_cmd', undefined, () => ({ items: [] })),

  // ---------- Stage 1.3 Audio Studio IPC ----------
  pickLocalAudio: () => call<string | null>('pick_local_audio_cmd', undefined, () => null),
  importLocalAudio: (args: {
    session_id: string;
    file_path: string;
    title_cs?: string | null;
    title_en?: string | null;
    bpm?: number | null;
  }) => call<TakeRecord>('import_local_audio_cmd', args),
  buildSimilarStyleSeed: (take_id: string) =>
    call<SimilarStyleSeed>('build_similar_style_seed_cmd', { take_id }, () => {
      const target = previewState.takes.find((t) => t.id === take_id);
      const isImp =
        target?.source_origin_kind === 'imported' ||
        Boolean(target?.provider_origin?.startsWith('import:'));
      return {
        take_id,
        title_en: target?.title_en ?? 'Reference Track',
        title_cs: target?.title_cs ?? 'Referenční skladba',
        is_imported: isImp,
        source_duration_sec: target?.duration_sec ?? 30,
        detected_bpm: target?.bpm ?? 112,
        bpm_confidence: 0.72,
        detected_key: 'A minor',
        key_confidence: 0.68,
        estimated_lufs: -15.8,
        dynamic_range_db: 9.2,
        spectral_brightness_hz: 1240,
        low_ratio: 0.34,
        mid_ratio: 0.46,
        high_ratio: 0.2,
        suggested_genre: isImp ? 'cinematic' : target?.genre || 'cinematic',
        suggested_mood: isImp ? 'warm' : target?.mood || 'warm',
        suggested_prompt: isImp
          ? 'Original cinematic instrumental track with a warm atmosphere, balanced full-range studio mix, smooth controlled dynamics, harmonic feel inspired by A minor, cohesive arrangement with a clean intro and decisive ending'
          : target?.prompt ?? 'Balanced instrumental track with cohesive arrangement',
        tonal_summary_en: 'balanced full-range studio mix, smooth controlled dynamics (-15.8 LUFS, DR 9.2 dB)',
        tonal_summary_cs: 'vyvážený plnorozsahový studiový zvuk, plynulá vyrovnaná dynamika (-15.8 LUFS, DR 9.2 dB)',
        has_audio_file: Boolean(target?.file_path),
      };
    }),
  inspectWavSamples: (take_id: string) =>
    call<WavSampleInfo>('inspect_wav_samples_cmd', { take_id }, () => ({
      sample_rate: 48000,
      channels: 2,
      total_samples: 48000 * 30,
      duration_sec: 30,
      peaks_hex_hi: '446688aacc'.repeat(51),
    })),
  getTakeEditState: (take_id: string) =>
    call<string | null>('get_take_edit_state_cmd', { take_id }, () => null),
  saveTakeEditState: (take_id: string, state_json: string) =>
    call<void>('save_take_edit_state_cmd', { take_id, state_json }),
  renderEditedTake: (take_id: string, editor_state: EditorState, title_suffix?: string | null) =>
    call<TakeRecord>('render_edited_take_cmd', { take_id, editor_state, title_suffix: title_suffix ?? null }),
  getMixerState: (session_id: string, take_id?: string | null) =>
    call<string | null>('get_mixer_state_cmd', { session_id, take_id: take_id ?? null }, () => null),
  saveMixerState: (session_id: string, take_id: string | null, state_json: string) =>
    call<void>('save_mixer_state_cmd', { session_id, take_id, state_json }),
  renderMixerTake: (args: {
    session_id: string;
    parent_take_id?: string | null;
    mixer_state: MixerState;
    title_suffix?: string | null;
  }) =>
    call<[TakeRecord, MixerRenderResult]>('render_mixer_take_cmd', {
      session_id: args.session_id,
      parent_take_id: args.parent_take_id ?? null,
      mixer_state: args.mixer_state,
      title_suffix: args.title_suffix ?? null,
    }),
  previewDawExport: (opts: DawExportOptions) =>
    call<DawExportPlanItem[]>('preview_daw_export_cmd', { opts }, () => []),
  executeDawExport: (opts: DawExportOptions) =>
    call<DawExportResult>('execute_daw_export_cmd', { opts }),

  // ---------- Stage 1.4 Optional AI Assistance IPC ----------
  analyzeTakeAudio: (take_id: string, force_recompute = false) =>
    call<AudioAnalysisReport>('analyze_take_audio_cmd', { take_id, force_recompute }, () => {
      const target = previewState.takes.find((t) => t.id === take_id);
      const dur = target?.duration_sec ?? 72;
      const bpm = target?.bpm ?? 104;
      const curve = [
        0.18, 0.24, 0.31, 0.38, 0.46, 0.54, 0.62, 0.58, 0.69, 0.78, 0.84, 0.91,
        0.86, 0.79, 0.88, 0.94, 0.9, 0.82, 0.74, 0.66, 0.72, 0.85, 0.92, 0.96,
        0.88, 0.81, 0.72, 0.64, 0.58, 0.51, 0.44, 0.38, 0.31, 0.24, 0.19, 0.14,
      ];
      return {
        method: 'local_dsp_v1',
        duration_sec: dur,
        sample_rate: 48000,
        estimated_bpm: bpm,
        bpm_confidence: 0.78,
        beats_sec: Array.from({ length: 124 }, (_, i) => Number((0.45 + i * (60 / bpm)).toFixed(2))),
        estimated_key: 'A minor',
        key_confidence: 0.71,
        energy_curve: curve,
        energy_hop_sec: dur / curve.length,
        silence_regions: [],
        detected_sections: [
          {
            id: 'sec_1',
            label: 'Intro',
            start_sec: 0,
            end_sec: Math.round(dur * 0.2),
            confidence: 0.76,
            avg_energy_db: -21.4,
            source: 'detected_dsp',
          },
          {
            id: 'sec_2',
            label: 'Main Theme',
            start_sec: Math.round(dur * 0.2),
            end_sec: Math.round(dur * 0.65),
            confidence: 0.82,
            avg_energy_db: -14.8,
            source: 'detected_dsp',
          },
          {
            id: 'sec_3',
            label: 'Peak / Lift',
            start_sec: Math.round(dur * 0.65),
            end_sec: Math.round(dur * 0.85),
            confidence: 0.74,
            avg_energy_db: -13.2,
            source: 'detected_dsp',
          },
          {
            id: 'sec_4',
            label: 'Outro',
            start_sec: Math.round(dur * 0.85),
            end_sec: dur,
            confidence: 0.79,
            avg_energy_db: -23.1,
            source: 'detected_dsp',
          },
        ],
      };
    }),
  saveTakeAnalysis: (take_id: string, analysis: AudioAnalysisReport) =>
    call<void>('save_take_analysis_cmd', { take_id, analysis }, () => {}),
  proposeSmartCuts: (take_id: string, target_sec: number) =>
    call<SmartCutCandidate[]>('propose_smart_cuts_cmd', { take_id, target_sec }, () => [
      {
        rank: 1,
        start_sec: 16.0,
        duration_sec: target_sec,
        score: 0.92,
        reason: 'Strongest energy peak aligned to beat grid',
        beat_aligned: true,
        fade_in_sec: 0.2,
        fade_out_sec: 0.6,
      },
      {
        rank: 2,
        start_sec: 34.5,
        duration_sec: target_sec,
        score: 0.84,
        reason: 'Smooth dynamic arc ideal for voiceover beds',
        beat_aligned: true,
        fade_in_sec: 0.15,
        fade_out_sec: 0.5,
      },
    ]),
  analyzeMasteringAdvice: (take_id: string, target_lufs = -16) =>
    call<MasteringAdvice>('analyze_mastering_advice_cmd', { take_id, target_lufs }, () => ({
      current_lufs: -15.6,
      peak_dbfs: -1.4,
      dynamic_range_db: 9.2,
      low_ratio: 0.34,
      mid_ratio: 0.46,
      high_ratio: 0.2,
      issues: [
        {
          code: 'vo_mid_density',
          severity: 'info',
          explanation_cs: 'Středové pásmo lze jemně uvolnit pro lepší srozumitelnost mluveného slova.',
          explanation_en: 'Midrange can be gently sculpted for clearer voiceover intelligibility.',
        },
      ],
      recommended_lufs: target_lufs,
      recommended_vo_pocket: true,
      recommended_warmth_eq: false,
      recommended_fade_in_sec: 0.1,
      recommended_fade_out_sec: 0.5,
    })),
  discardMasteringPreview: (path: string) =>
    call<void>('discard_mastering_preview_cmd', { path }, () => undefined),
  renderMasteringPreview: (args: {
    take_id: string;
    target_lufs: number;
    voiceover_pocket: boolean;
    warmth_eq: boolean;
    fade_in_sec: number;
    fade_out_sec: number;
  }) => call<string>('render_mastering_preview_cmd', args),
  listPromptTemplates: () =>
    call<PromptTemplateRecord[]>('list_prompt_templates_cmd', undefined, () => []),
  savePromptTemplate: (template: PromptTemplateRecord) =>
    call<PromptTemplateRecord>('save_prompt_template_cmd', { template }),
  deletePromptTemplate: (id: string) =>
    call<void>('delete_prompt_template_cmd', { id }),
  exportPromptTemplatesJson: () =>
    call<string>('export_prompt_templates_json_cmd', undefined, () => '{"templates":[]}'),
  importPromptTemplatesJson: (json_str: string) =>
    call<number>('import_prompt_templates_json_cmd', { json_str }, () => 0),

  // ---------- Stage 1.5 Video Studio IPC ----------
  renderAccurateVideoPreview: (opts: AccuratePreviewOptions) =>
    call<AccuratePreviewResult>('render_accurate_video_preview_cmd', { opts }),
  analyzeVideoLocal: (video_path: string, detect_scenes = true, detect_speech = true) =>
    call<VideoAnalysisReport>('analyze_video_local_cmd', { video_path, detect_scenes, detect_speech }),
  buildVideoMusicPlan: (session_id: string, analysis: VideoAnalysisReport) =>
    call<MusicCueSuggestion[]>('build_video_music_plan_cmd', { session_id, analysis }, () => []),
  getVideoTimeline: (session_id: string) =>
    call<string | null>('get_video_timeline_cmd', { session_id }, () => null),
  saveVideoTimeline: (session_id: string, state_json: string) =>
    call<void>('save_video_timeline_cmd', { session_id, state_json }),
  renderMulticlipVideoTimeline: (
    timeline: VideoTimelineState,
    output_path?: string | null,
    session_id?: string | null,
  ) =>
    call<VideoMixResult>('render_multiclip_video_timeline_cmd', {
      timeline,
      output_path: output_path ?? null,
      session_id: session_id ?? null,
    }),

  // ---------- Stage 2.0 Feasibility Prototypes IPC ----------
  inspectLocalHardware: () =>
    call<LocalHardwareReport>('inspect_local_hardware_cmd', undefined, () => ({
      os: 'browser',
      arch: 'wasm',
      cpu_cores: 4,
      total_ram_mb: null,
      gpu_summary: 'Unknown in browser preview',
      recommended_tier: 'cloud_recommended',
      recommended_model: 'Cloud / BYOK endpoint',
      manual_override_allowed: true,
      notes: 'Browser preview mode.',
    })),
  compareBackupWithSession: (session_id: string, archive_path: string) =>
    call<ArchiveSyncPreview>('compare_backup_with_session_cmd', { session_id, archive_path }),
  previewLocalioBuzzDraft: (args: {
    take_id: string;
    description: string;
    tags: string[];
    output_dir?: string | null;
  }) => call<LocalioBuzzDraftPreview>('preview_localiobuzz_draft_cmd', args),
  exportLocalioBuzzDraft: (args: {
    take_id: string;
    description: string;
    tags: string[];
    output_dir?: string | null;
  }) => call<LocalioBuzzDraftResult>('export_localiobuzz_draft_cmd', args),

  // ---------- Built-in MCP Server IPC (Codex, Antigravity, Claude) ----------
  getMcpStatus: () =>
    call<McpStatusSnapshot>('get_mcp_status', undefined, () => ({
      running: false,
      endpoint_url: 'http://127.0.0.1:43118/mcp',
      exe_path: '/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop',
      settings: {
        enabled: false,
        port: 43118,
        allow_writes: true,
        allow_paid_generation: false,
        max_variants_per_call: 2,
      },
      token_configured: false,
      masked_token: null,
      tool_count: 24,
      clients: [
        {
          id: 'codex',
          name: 'Codex',
          config_path_hint: '~/.codex/config.toml',
          http_label: 'Codex CLI / ~/.codex/config.toml (HTTP)',
          http_snippet:
            '[mcp_servers.localiosound_studio]\nurl = "http://127.0.0.1:43118/mcp"\nhttp_headers = { Authorization = "Bearer <YOUR_MCP_TOKEN>" }\n',
          stdio_label: 'Codex CLI / ~/.codex/config.toml (stdio --mcp)',
          stdio_snippet:
            '[mcp_servers.localiosound_studio]\ncommand = "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop"\nargs = ["--mcp"]\n',
        },
        {
          id: 'antigravity',
          name: 'Antigravity',
          config_path_hint: '~/.gemini/antigravity/mcp_config.json',
          http_label: 'Antigravity mcp_config.json (HTTP)',
          http_snippet:
            '{\n  "mcpServers": {\n    "localiosound-studio": {\n      "serverUrl": "http://127.0.0.1:43118/mcp",\n      "headers": {\n        "Authorization": "Bearer <YOUR_MCP_TOKEN>"\n      }\n    }\n  }\n}',
          stdio_label: 'Antigravity mcp_config.json (stdio --mcp)',
          stdio_snippet:
            '{\n  "mcpServers": {\n    "localiosound-studio": {\n      "command": "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop",\n      "args": ["--mcp"]\n    }\n  }\n}',
        },
        {
          id: 'claude',
          name: 'Claude',
          config_path_hint: 'Claude Code CLI / claude_desktop_config.json',
          http_label: 'Claude Code CLI (HTTP)',
          http_snippet:
            'claude mcp add --transport http localiosound-studio http://127.0.0.1:43118/mcp --header "Authorization: Bearer <YOUR_MCP_TOKEN>"',
          stdio_label: 'Claude Desktop JSON (stdio --mcp)',
          stdio_snippet:
            '{\n  "mcpServers": {\n    "localiosound-studio": {\n      "command": "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop",\n      "args": ["--mcp"]\n    }\n  }\n}',
        },
      ],
      recent_logs: [],
    })),
  updateMcpSettings: (settings: McpSettings) =>
    call<McpStatusSnapshot>('update_mcp_settings', { settings }),
  regenerateMcpToken: () =>
    call<McpStatusSnapshot>('regenerate_mcp_token'),
  getMcpClientConfig: (client_id: string) =>
    call<McpClientSnippet>('get_mcp_client_config', { client_id }),
  onMcpChanged: async (cb: (payload: McpChangedEvent) => void): Promise<() => void> => {
    if (!isTauriRuntime()) return () => {};
    return listen<McpChangedEvent>('studio://mcp-changed', (ev) => cb(ev.payload));
  },

  // ---------- CLI Subscription Agents, Google Colab & Producer Agent ----------
  detectCliAgents: () =>
    call<DetectedCliAgent[]>('detect_cli_agents_cmd', undefined, () => [
      {
        kind: 'cli_antigravity',
        label: 'Google Antigravity CLI (agy)',
        binary_name: 'agy',
        found: false,
        resolved_path: null,
        version: null,
        recommended_model: 'gemini-4-neon',
        subscription_hint_en: 'Included with Google AI Pro / Ultra (Neon, Carbon, Hydrogen)',
        subscription_hint_cs: 'Součást Google AI Pro / Ultra (Gemini 4 Neon, Carbon, Hydrogen)',
        install_hint: 'Install Antigravity CLI (`agy`) and sign in with your Google AI Pro account.',
      },
      {
        kind: 'cli_gemini',
        label: 'Google Gemini CLI (gemini)',
        binary_name: 'gemini',
        found: false,
        resolved_path: null,
        version: null,
        recommended_model: 'gemini-2.5-pro',
        subscription_hint_en: 'Included with Google AI Pro / Google Account quota',
        subscription_hint_cs: 'Součást Google AI Pro / Google účtu (vyšší limity)',
        install_hint: 'npm install -g @google/gemini-cli && gemini',
      },
      {
        kind: 'cli_claude',
        label: 'Claude Code CLI (claude)',
        binary_name: 'claude',
        found: true,
        resolved_path: '/opt/homebrew/bin/claude',
        version: 'Preview Mode',
        recommended_model: 'sonnet',
        subscription_hint_en: 'Uses your personal Claude Pro / Max CLI login locally',
        subscription_hint_cs: 'Využívá lokální přihlášení Claude Pro / Max bez extra API klíče',
        install_hint: 'brew install --cask claude-code && claude',
      },
      {
        kind: 'cli_codex',
        label: 'OpenAI Codex CLI (codex)',
        binary_name: 'codex',
        found: false,
        resolved_path: null,
        version: null,
        recommended_model: 'gpt-5.4',
        subscription_hint_en: 'Uses your personal ChatGPT Plus / Pro Codex CLI login locally',
        subscription_hint_cs: 'Využívá lokální přihlášení ChatGPT Plus / Pro bez extra API klíče',
        install_hint: 'npm install -g @openai/codex && codex',
      },
    ]),

  exportVoiceLoraColab: (voice_profile_id: string) =>
    call<ColabExportResult>('export_voice_lora_colab_cmd', { voice_profile_id }),

  pickColabFile: (mode: 'checkpoint' | 'audiobook_wavs') =>
    call<string | null>('pick_colab_file_cmd', { mode }, () => null),

  importVoiceColabCheckpoint: (voice_profile_id: string, file_path: string) =>
    call<ColabCheckpointImportResult>('import_voice_colab_checkpoint_cmd', {
      voice_profile_id,
      file_path,
    }),

  exportAudiobookColab: (project_id: string, engine_preset: 'chatterbox' | 'kokoro' = 'chatterbox') =>
    call<ColabExportResult>('export_audiobook_colab_cmd', { project_id, engine_preset }),

  importAudiobookColabWavs: (project_id: string, archive_path: string) =>
    call<ColabAudiobookImportResult>('import_audiobook_colab_wavs_cmd', {
      project_id,
      archive_path,
    }),

  producerAgentChat: (args: {
    message: string;
    history: ProducerChatTurn[];
    llm_id?: string | null;
    active_section: string;
    active_session_id?: string | null;
    active_speech_project_id?: string | null;
    lang: string;
  }) =>
    call<ProducerChatResponse>('producer_agent_chat_cmd', args, () => ({
      reply:
        args.lang === 'cs'
          ? 'Preview režim: v Desktop aplikaci zde běží váš připojený CLI Agent (Antigravity / Gemini / Claude Code / Codex) nebo LLM Co-pilot.'
          : 'Preview mode: in the Desktop app, this chats directly with your connected CLI Agent (Antigravity / Gemini / Claude Code / Codex) or Co-pilot LLM.',
      llm_name: 'Preview Agent',
      llm_kind: 'cli_claude',
      proposed_actions: [],
    })),

  executeProducerAction: (args: {
    action: string;
    payload: Record<string, unknown>;
    llm_id?: string | null;
  }) => call<ProducerActionExecutionResult>('execute_producer_action_cmd', args),
};
