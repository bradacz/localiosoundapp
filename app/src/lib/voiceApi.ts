import { invoke } from '@tauri-apps/api/core';
import { isTauriRuntime } from './ipc';
import type {
  AudiobookExportResult,
  ConnectionTestResult,
  PreparedVoiceSample,
  PronunciationRuleRecord,
  SpeechProjectDetail,
  SpeechProjectRecord,
  SpeechSegmentRecord,
  TakeRecord,
  VideoDubRenderResult,
  VideoDubStemsResult,
  VoiceEngineView,
  VoiceProfileRecord,
  VoiceSynthesizeClipResult,
  VoiceTrainingJobRecord,
} from '../types';

async function vcall<T>(cmd: string, args?: Record<string, unknown>, fallback?: () => T | Promise<T>): Promise<T> {
  if (isTauriRuntime()) {
    return invoke<T>(cmd, args);
  }
  if (fallback) {
    return fallback();
  }
  throw new Error(`Tauri command '${cmd}' requires Desktop Studio runtime.`);
}

const DEMO_PEAKS =
  '22384c667890aa9876543c2a446888a4bc9e7c5840283a567898b2c4aa8260442e486c8aa69274563a243c5c7e9ab8a07c5a3e283654728ea89472543822304a6886a08c6e5034223a587a98b09674563a243852708ca4906e50342034506e88a28c6e52382238567492ac94725438243a54708aa28c6c4e322036526e88a08a6c';

const previewVoiceStore = {
  engines: [
    {
      id: 've_local_chatterbox',
      kind: 'local_voice_http',
      domain: 'voice_tts',
      name: 'Chatterbox Local (MLX / CUDA)',
      base_url: 'http://127.0.0.1:8880',
      model_id: 'chatterbox',
      enabled: true,
      is_default: true,
      allowed_host: '127.0.0.1',
      config_json: '{}',
      supported_languages: ['en'],
      supports_cloning: true,
      secret_status: { configured: false, masked_tail: null },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    {
      id: 've_local_kokoro',
      kind: 'openai_compatible_tts',
      domain: 'voice_tts',
      name: 'Kokoro-82M Local (Fast EN)',
      base_url: 'http://127.0.0.1:8880',
      model_id: 'kokoro-82m',
      enabled: true,
      is_default: false,
      allowed_host: '127.0.0.1',
      config_json: '{}',
      supported_languages: ['en'],
      supports_cloning: false,
      secret_status: { configured: false, masked_tail: null },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    {
      id: 've_elevenlabs_voice',
      kind: 'elevenlabs_voice',
      domain: 'voice_tts',
      name: 'ElevenLabs Voice & Clone (BYOK)',
      base_url: 'https://api.elevenlabs.io',
      model_id: 'eleven_multilingual_v2',
      enabled: true,
      is_default: false,
      allowed_host: 'api.elevenlabs.io',
      config_json: '{}',
      supported_languages: ['en', 'cs', 'de', 'es', 'fr'],
      supports_cloning: true,
      secret_status: { configured: false, masked_tail: null },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    {
      id: 've_local_whisper',
      kind: 'local_whisper',
      domain: 'stt',
      name: 'Local Whisper STT (mlx / faster-whisper)',
      base_url: 'http://127.0.0.1:8880',
      model_id: 'large-v3-turbo',
      enabled: true,
      is_default: true,
      allowed_host: '127.0.0.1',
      config_json: '{}',
      supported_languages: ['en', 'cs', 'auto'],
      supports_cloning: false,
      secret_status: { configured: false, masked_tail: null },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ] as VoiceEngineView[],
  profiles: [
    {
      id: 'vp_preset_elena',
      name: 'Elena (Warm EN Narrator)',
      language: 'en',
      kind: 'preset',
      color: '#14B8A6',
      sample_paths_json: '[]',
      prepared_ref_wav_path: null,
      sample_duration_sec: 0,
      default_engine_id: 've_local_kokoro',
      remote_voice_id: 'af_bella',
      checkpoint_path: null,
      consent_confirmed: true,
      consent_at: new Date().toISOString(),
      consent_note: 'Built-in open preset',
      qa_json: null,
      peaks_hex: DEMO_PEAKS,
      notes: 'Warm, calm storytelling voice for English audiobooks and explainers.',
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      deleted_at: null,
    },
    {
      id: 'vp_preset_marcus',
      name: 'Marcus (Deep EN Host)',
      language: 'en',
      kind: 'preset',
      color: '#38BDF8',
      sample_paths_json: '[]',
      prepared_ref_wav_path: null,
      sample_duration_sec: 0,
      default_engine_id: 've_local_kokoro',
      remote_voice_id: 'am_michael',
      checkpoint_path: null,
      consent_confirmed: true,
      consent_at: new Date().toISOString(),
      consent_note: 'Built-in open preset',
      qa_json: null,
      peaks_hex: DEMO_PEAKS,
      notes: 'Resonant narrator voice for documentaries, dialogues, and dubs.',
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      deleted_at: null,
    },
  ] as VoiceProfileRecord[],
  rules: [] as PronunciationRuleRecord[],
  projects: [] as SpeechProjectRecord[],
  details: {} as Record<string, SpeechProjectDetail>,
};

export const voiceApi = {
  listEngines: () =>
    vcall<VoiceEngineView[]>('list_voice_engines_cmd', undefined, () => [...previewVoiceStore.engines]),

  saveEngine: (input: {
    id?: string;
    kind: string;
    domain: string;
    name: string;
    base_url?: string | null;
    model_id?: string | null;
    is_default?: boolean;
    supported_languages?: string[];
    supports_cloning?: boolean;
    config_json?: string;
    api_key?: string;
  }) =>
    vcall<VoiceEngineView>('save_voice_engine_cmd', { input }, () => {
      const now = new Date().toISOString();
      const id = input.id || `ve_${crypto.randomUUID().slice(0, 8)}`;
      const rec: VoiceEngineView = {
        id,
        kind: input.kind,
        domain: input.domain,
        name: input.name,
        base_url: input.base_url ?? null,
        model_id: input.model_id ?? null,
        enabled: true,
        is_default: input.is_default ?? false,
        allowed_host: null,
        config_json: input.config_json ?? '{}',
        supported_languages: input.supported_languages ?? ['en'],
        supports_cloning: input.supports_cloning ?? false,
        secret_status: input.api_key
          ? { configured: true, masked_tail: `••••${input.api_key.slice(-4)}` }
          : { configured: false, masked_tail: null },
        created_at: now,
        updated_at: now,
      };
      previewVoiceStore.engines = [
        ...previewVoiceStore.engines.filter((e) => e.id !== id),
        rec,
      ];
      return rec;
    }),

  deleteEngine: (id: string) =>
    vcall<void>('delete_voice_engine_cmd', { id }, () => {
      previewVoiceStore.engines = previewVoiceStore.engines.filter((e) => e.id !== id);
    }),

  testEngine: (id: string) =>
    vcall<ConnectionTestResult>('test_voice_engine_cmd', { id }, () => ({
      ok: true,
      latency_ms: 19,
      status_code: 200,
      message: 'Preview mode: Voice engine ready',
    })),

  listProfiles: () =>
    vcall<VoiceProfileRecord[]>('list_voice_profiles_cmd', undefined, () => [...previewVoiceStore.profiles]),

  prepareSample: (source_path: string) =>
    vcall<PreparedVoiceSample>('prepare_voice_sample_cmd', { source_path }, () => ({
      wav_path: source_path,
      peaks_hex: DEMO_PEAKS,
      qa: {
        duration_sec: 14.2,
        sample_rate_hz: 24000,
        peak_dbfs: -2.4,
        estimated_snr_db: 32.5,
        noise_level: 'low',
        clipping_detected: false,
        recommended_ok: true,
        issues: [],
      },
    })),

  saveRecordedSample: (audio_base64: string, file_ext = 'webm') =>
    vcall<PreparedVoiceSample>('save_recorded_voice_sample_cmd', { audio_base64, file_ext }, () => ({
      wav_path: 'preview://recorded_sample.wav',
      peaks_hex: DEMO_PEAKS,
      qa: {
        duration_sec: 12.0,
        sample_rate_hz: 24000,
        peak_dbfs: -3.1,
        estimated_snr_db: 31.0,
        noise_level: 'low',
        clipping_detected: false,
        recommended_ok: true,
        issues: [],
      },
    })),

  saveProfile: (input: {
    id?: string;
    name: string;
    language?: string;
    kind?: string;
    color?: string;
    prepared_ref_wav_path?: string | null;
    sample_duration_sec?: number;
    default_engine_id?: string | null;
    remote_voice_id?: string | null;
    consent_confirmed: boolean;
    consent_note?: string | null;
    qa_json?: string | null;
    peaks_hex?: string | null;
    notes?: string;
  }) =>
    vcall<VoiceProfileRecord>('save_voice_profile_cmd', { input }, () => {
      const now = new Date().toISOString();
      const id = input.id || `vp_${crypto.randomUUID().slice(0, 8)}`;
      const rec: VoiceProfileRecord = {
        id,
        name: input.name,
        language: input.language ?? 'en',
        kind: input.kind ?? 'zero_shot_clone',
        color: input.color ?? '#14B8A6',
        sample_paths_json: input.prepared_ref_wav_path ? JSON.stringify([input.prepared_ref_wav_path]) : '[]',
        prepared_ref_wav_path: input.prepared_ref_wav_path ?? null,
        sample_duration_sec: input.sample_duration_sec ?? 14.0,
        default_engine_id: input.default_engine_id ?? 've_local_chatterbox',
        remote_voice_id: input.remote_voice_id ?? null,
        checkpoint_path: null,
        consent_confirmed: input.consent_confirmed,
        consent_at: input.consent_confirmed ? now : null,
        consent_note: input.consent_note ?? null,
        qa_json: input.qa_json ?? null,
        peaks_hex: input.peaks_hex ?? DEMO_PEAKS,
        notes: input.notes ?? '',
        created_at: now,
        updated_at: now,
        deleted_at: null,
      };
      previewVoiceStore.profiles = [rec, ...previewVoiceStore.profiles.filter((p) => p.id !== id)];
      return rec;
    }),

  deleteProfile: (id: string) =>
    vcall<void>('delete_voice_profile_cmd', { id }, () => {
      previewVoiceStore.profiles = previewVoiceStore.profiles.filter((p) => p.id !== id);
    }),

  synthesizeClip: (args: {
    voice_profile_id: string;
    text: string;
    engine_id?: string | null;
    language?: string;
    speed?: number;
    expressiveness?: number;
    emotion_hint?: string;
  }) =>
    vcall<VoiceSynthesizeClipResult>('synthesize_voice_clip_cmd', args, () => ({
      audio_path: '',
      duration_sec: Math.max(2.0, Math.round((args.text.split(/\s+/).length / 2.6) * 10) / 10),
      peaks_hex: DEMO_PEAKS,
      normalized_text: args.text,
      engine_name: 'Preview Voice Engine',
    })),

  sendClipToSession: (args: {
    session_id: string;
    audio_path: string;
    title: string;
    prompt_text: string;
    language?: string;
  }) => vcall<TakeRecord>('send_voice_clip_to_session_cmd', args),

  listPronunciationRules: (project_id?: string | null) =>
    vcall<PronunciationRuleRecord[]>(
      'list_pronunciation_rules_cmd',
      { project_id: project_id ?? null },
      () => [...previewVoiceStore.rules],
    ),

  savePronunciationRule: (args: {
    project_id?: string | null;
    language?: string;
    pattern: string;
    replacement: string;
  }) =>
    vcall<PronunciationRuleRecord>('save_pronunciation_rule_cmd', args, () => {
      const r: PronunciationRuleRecord = {
        id: `pr_${crypto.randomUUID().slice(0, 8)}`,
        project_id: args.project_id ?? null,
        language: args.language ?? 'en',
        pattern: args.pattern,
        replacement: args.replacement,
        is_regex: false,
        enabled: true,
        created_at: new Date().toISOString(),
      };
      previewVoiceStore.rules = [r, ...previewVoiceStore.rules];
      return r;
    }),

  deletePronunciationRule: (id: string) =>
    vcall<void>('delete_pronunciation_rule_cmd', { id }, () => {
      previewVoiceStore.rules = previewVoiceStore.rules.filter((r) => r.id !== id);
    }),

  listProjects: () =>
    vcall<SpeechProjectRecord[]>('list_speech_projects_cmd', undefined, () => [...previewVoiceStore.projects]),

  createProject: (args: {
    kind: 'voiceover' | 'audiobook' | 'video_dub';
    title: string;
    source_language?: string;
    target_language?: string;
    source_video_path?: string | null;
    default_voice_profile_id?: string | null;
  }) =>
    vcall<SpeechProjectRecord>('create_speech_project_cmd', args, () => {
      const now = new Date().toISOString();
      const proj: SpeechProjectRecord = {
        id: `sp_${crypto.randomUUID().slice(0, 8)}`,
        session_id: null,
        kind: args.kind,
        title: args.title,
        source_language: args.source_language ?? 'en',
        target_language: args.target_language ?? 'en',
        source_video_path: args.source_video_path ?? null,
        source_vocals_path: null,
        source_me_path: null,
        default_voice_profile_id: args.default_voice_profile_id ?? previewVoiceStore.profiles[0]?.id ?? null,
        target_lufs: args.kind === 'audiobook' ? -20.0 : -16.0,
        mastering_preset: args.kind === 'audiobook' ? 'acx' : 'youtube',
        metadata_json: '{}',
        segment_count: 0,
        ready_count: 0,
        issue_count: 0,
        created_at: now,
        updated_at: now,
        deleted_at: null,
      };
      previewVoiceStore.projects = [proj, ...previewVoiceStore.projects];
      previewVoiceStore.details[proj.id] = { project: proj, chapters: [], segments: [] };
      return proj;
    }),

  deleteProject: (id: string) =>
    vcall<void>('delete_speech_project_cmd', { id }, () => {
      previewVoiceStore.projects = previewVoiceStore.projects.filter((p) => p.id !== id);
      delete previewVoiceStore.details[id];
    }),

  getProjectDetail: (project_id: string) =>
    vcall<SpeechProjectDetail>('get_speech_project_detail_cmd', { project_id }, () => {
      const found = previewVoiceStore.details[project_id];
      if (!found) throw new Error('Project not found in preview');
      return {
        project: { ...found.project },
        chapters: [...found.chapters],
        segments: found.segments.map((s) => ({ ...s })),
      };
    }),

  pickAudiobookFile: () => vcall<string | null>('pick_audiobook_file_cmd', undefined, () => null),

  importAudiobookSource: (args: {
    project_id: string;
    file_path?: string | null;
    raw_text?: string | null;
    replace_version?: string | null;
  }) =>
    vcall<SpeechProjectDetail>('import_audiobook_source_cmd', args, () => {
      const detail = previewVoiceStore.details[args.project_id];
      const now = new Date().toISOString();
      const chId = `ch_${crypto.randomUUID().slice(0, 6)}`;
      const chunks = (args.raw_text ?? '')
        .split(/\n\n+/)
        .map((s) => s.trim())
        .filter(Boolean);
      if (!chunks.length) throw new Error('No readable text.');
      if ((detail.chapters.length || detail.segments.length) && args.replace_version !== detail.project.updated_at) {
        throw new Error('Refresh the project and confirm replacement of its current contents.');
      }
      detail.chapters = [
        { id: chId, project_id: args.project_id, order_index: 0, title: 'Chapter 1', pause_before_ms: 500, pause_after_ms: 1500, created_at: now },
      ];
      detail.segments = chunks.map((text, idx) => ({
        id: `seg_${crypto.randomUUID().slice(0, 6)}`,
        project_id: args.project_id,
        chapter_id: chId,
        order_index: idx,
        speaker_label: 'Narrator',
        voice_profile_id: detail.project.default_voice_profile_id,
        source_text: text,
        target_text: text,
        normalized_text: text,
        emotion_hint: 'calm',
        speed_ratio: 1.0,
        pause_after_ms: 420,
        source_start_sec: null,
        source_end_sec: null,
        target_start_sec: null,
        target_end_sec: null,
        audio_path: null,
        audio_duration_sec: null,
        peaks_hex: null,
        take_count: 0,
        active_take_index: 0,
        take_history_json: '[]',
        status: 'draft',
        qa_wer: null,
        qa_notes: null,
        spoken_transcript: null,
        created_at: now,
        updated_at: now,
      }));
      detail.project.segment_count = detail.segments.length;
      detail.project.updated_at = now;
      return { ...detail };
    }),

  updateSegment: (input: {
    id: string;
    speaker_label?: string;
    voice_profile_id?: string;
    target_text?: string;
    emotion_hint?: string;
    speed_ratio?: number;
    pause_after_ms?: number;
    active_take_index?: number;
    status?: string;
  }) =>
    vcall<SpeechSegmentRecord>('update_speech_segment_cmd', { input }, () => {
      for (const detail of Object.values(previewVoiceStore.details)) {
        const seg = detail.segments.find((s) => s.id === input.id);
        if (seg) {
          const changed = (['target_text', 'emotion_hint', 'voice_profile_id', 'speed_ratio'] as const)
            .some((key) => input[key] !== undefined && input[key] !== seg[key]);
          Object.assign(seg, input);
          if (changed) {
            Object.assign(seg, {
              status: 'draft', audio_path: null, audio_duration_sec: null, peaks_hex: null,
              qa_notes: null, qa_wer: null, spoken_transcript: null, active_take_index: 0,
              normalized_text: seg.target_text,
              take_history_json: JSON.stringify(JSON.parse(seg.take_history_json).map((t: object) => ({ ...t, stale: true }))),
            });
          }
          seg.updated_at = detail.project.updated_at = new Date().toISOString();
          return { ...seg };
        }
      }
      throw new Error('Segment not found');
    }),

  generateSegment: (segment_id: string, engine_id?: string | null) =>
    vcall<SpeechSegmentRecord>('generate_speech_segment_cmd', { segment_id, engine_id: engine_id ?? null }, () => {
      for (const detail of Object.values(previewVoiceStore.details)) {
        const seg = detail.segments.find((s) => s.id === segment_id);
        if (seg) {
          seg.status = 'ready';
          seg.take_count += 1;
          seg.active_take_index = seg.take_count;
          seg.audio_duration_sec = Math.max(2.0, Math.round((seg.target_text.split(/\s+/).length / 2.6) * 10) / 10);
          seg.peaks_hex = DEMO_PEAKS;
          seg.qa_notes = 'DSP clean · -19.8 LUFS (preview)';
          seg.updated_at = detail.project.updated_at = new Date().toISOString();
          return { ...seg };
        }
      }
      throw new Error('Segment not found');
    }),

  verifySegmentQa: (segment_id: string, stt_engine_id?: string | null) =>
    vcall<SpeechSegmentRecord>('verify_speech_segment_qa_cmd', { segment_id, stt_engine_id: stt_engine_id ?? null }),

  autoCastAudiobookLlm: (project_id: string) =>
    vcall<SpeechProjectDetail>('auto_cast_audiobook_llm_cmd', { project_id }),

  exportAudiobook: (args: { project_id: string; preset: 'acx' | 'podcast' | 'wav'; author?: string }) =>
    vcall<AudiobookExportResult>('export_audiobook_cmd', args),

  prepareVideoDub: (project_id: string, video_path: string) =>
    vcall<VideoDubStemsResult>('prepare_video_dub_cmd', { project_id, video_path }),

  transcribeVideoDub: (project_id: string, stt_engine_id?: string | null, replace_version?: string | null) =>
    vcall<SpeechProjectDetail>('transcribe_video_dub_cmd', { project_id, stt_engine_id: stt_engine_id ?? null, replace_version }),

  fitDubCueIsochronyLlm: (segment_id: string) =>
    vcall<SpeechSegmentRecord>('fit_dub_cue_isochrony_llm_cmd', { segment_id }),

  extractSpeakerCloneFromDub: (project_id: string, start_sec: number, duration_sec: number) =>
    vcall<PreparedVoiceSample>('extract_speaker_clone_from_dub_cmd', { project_id, start_sec, duration_sec }),

  renderVideoDubMp4: (project_id: string, dub_gain_db = 0, me_duck_db = -6) =>
    vcall<VideoDubRenderResult>('render_video_dub_mp4_cmd', { project_id, dub_gain_db, me_duck_db }),

  addSegment: (args: {
    project_id: string;
    chapter_id?: string | null;
    speaker_label?: string;
    target_text: string;
  }) =>
    vcall<SpeechSegmentRecord>('add_speech_segment_cmd', args, () => {
      const detail = previewVoiceStore.details[args.project_id];
      const now = new Date().toISOString();
      const seg: SpeechSegmentRecord = {
        id: `seg_${crypto.randomUUID().slice(0, 6)}`,
        project_id: args.project_id,
        chapter_id: args.chapter_id ?? detail?.chapters[0]?.id ?? null,
        order_index: detail ? detail.segments.length : 0,
        speaker_label: args.speaker_label ?? 'Narrator',
        voice_profile_id: detail?.project.default_voice_profile_id ?? null,
        source_text: args.target_text,
        target_text: args.target_text,
        normalized_text: args.target_text,
        emotion_hint: 'calm',
        speed_ratio: 1.0,
        pause_after_ms: 420,
        source_start_sec: null,
        source_end_sec: null,
        target_start_sec: null,
        target_end_sec: null,
        audio_path: null,
        audio_duration_sec: null,
        peaks_hex: null,
        take_count: 0,
        active_take_index: 0,
        take_history_json: '[]',
        status: 'draft',
        qa_wer: null,
        qa_notes: null,
        spoken_transcript: null,
        created_at: now,
        updated_at: now,
      };
      if (detail) {
        detail.segments.push(seg);
        detail.project.segment_count = detail.segments.length;
      }
      return seg;
    }),

  deleteSegment: (segment_id: string) =>
    vcall<void>('delete_speech_segment_cmd', { segment_id }, () => {
      for (const detail of Object.values(previewVoiceStore.details)) {
        detail.segments = detail.segments.filter((s) => s.id !== segment_id);
        detail.project.segment_count = detail.segments.length;
      }
    }),

  renderDubPreviewAudio: (project_id: string, include_me: boolean, dub_gain_db = 0, me_duck_db = -6) =>
    vcall<string>('render_dub_preview_audio_cmd', { project_id, include_me, dub_gain_db, me_duck_db }),

  cloneVoiceToElevenlabs: (voice_profile_id: string) =>
    vcall<VoiceProfileRecord>('clone_voice_to_elevenlabs_cmd', { voice_profile_id }),

  listTrainingJobs: (voice_profile_id?: string | null) =>
    vcall<VoiceTrainingJobRecord[]>(
      'list_voice_training_jobs_cmd',
      { voice_profile_id: voice_profile_id ?? null },
      () => [],
    ),

  buildTrainingDataset: (voice_profile_id: string, source_paths: string[]) =>
    vcall<VoiceTrainingJobRecord>('build_voice_training_dataset_cmd', { voice_profile_id, source_paths }),

  previewNormalizedText: (text: string, language: string, project_id?: string | null) =>
    vcall<string>(
      'preview_normalized_text_cmd',
      { text, language, project_id: project_id ?? null },
      () => text,
    ),
};
