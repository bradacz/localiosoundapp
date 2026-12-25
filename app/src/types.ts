export type ProviderKind =
  | 'localiosound_cloud'
  | 'runpod_serverless'
  | 'fal_ai'
  | 'replicate'
  | 'google_lyria'
  | 'elevenlabs_music'
  | 'suno_gateway'
  | 'local_acestep'
  | 'comfyui_local'
  | 'local_cli'
  | 'custom_http';

export type NavSection = 'studio' | 'library' | 'providers' | 'queue' | 'account';
export type ThemeMode = 'dark' | 'light' | 'system';
export type SlotId = 'A' | 'B' | 'C' | 'D';

export interface SessionStyleDna {
  enabled: boolean;
  genre: string;
  subgenre: string;
  mood: string;
  musical_key: string;
  bpm_min: number;
  bpm_max: number;
  instruments: string[];
  negative_elements: string[];
  production_notes: string;
  vocal_persona: string;
  vocal_language: string;
  target_lufs: number;
  anchor_take_ids: string[];
  style_strength: number;
}

export interface StyleMatchReport {
  score_pct: number;
  status: 'locked' | 'drift' | 'mismatch' | string;
  estimated_key: string;
  target_key: string;
  bpm_delta: number;
  loudness_delta: number;
  brightness_delta: number;
  warnings: string[];
}

export interface StemFileOutput {
  stem_kind: string;
  label: string;
  file_path: string;
  file_bytes: number;
  duration_sec: number;
  engine: string;
}

export interface ProjectPackResult {
  output_dir: string;
  track_count: number;
  manifest_path: string;
}

export interface SectionBlock {
  label: string;
  duration_sec: number;
}

export interface SecretStatus {
  configured: boolean;
  masked_tail: string | null;
}

export interface ProviderCapabilities {
  billing_mode: 'localiosound_credits' | 'byok_cloud' | 'local_free' | string;
  execution_mode: 'sync_binary' | 'sync_json_url' | 'async_poll' | 'websocket' | string;
  duration_mode: 'fixed_list' | 'range' | string;
  allowed_durations_sec: number[] | null;
  min_duration_sec: number;
  max_duration_sec: number;
  supports_vocals: boolean;
  supports_lyrics: boolean;
  supported_vocal_languages: string[];
  supports_bpm: boolean;
  supports_seed: boolean;
  supports_negative_prompt: boolean;
  supports_reference_audio: boolean;
  supports_continuation: boolean;
  supports_cancel: boolean;
  max_batch_size: number;
  output_formats: string[];
}

export interface ProviderView {
  id: string;
  kind: ProviderKind;
  name: string;
  enabled: boolean;
  is_default: boolean;
  base_url: string | null;
  model_id: string | null;
  endpoint_id: string | null;
  distribution_rights: 'eligible_for_public_library' | 'private_library_only' | string;
  allowed_host: string | null;
  config_json: string;
  capabilities: ProviderCapabilities;
  secret_status: SecretStatus;
  created_at: string;
  updated_at: string;
}

export interface ProviderCreditsInfo {
  provider_id: string;
  supported: boolean;
  status: 'ok' | 'not_configured' | 'unsupported' | 'error' | string;
  badge_text: string | null;
  remaining: number | null;
  limit: number | null;
  unit: string | null;
  billing_url: string | null;
  local_take_count: number;
  local_total_sec: number;
  checked_at: string;
  message: string;
}

export interface LlmView {
  id: string;
  kind: 'ollama' | 'lm_studio' | 'openai' | 'anthropic' | 'google_gemini' | 'openai_compatible' | string;
  name: string;
  enabled: boolean;
  is_default: boolean;
  base_url: string | null;
  model_id: string | null;
  allowed_host: string | null;
  secret_status: SecretStatus;
  created_at: string;
  updated_at: string;
}

export interface SessionRecord {
  id: string;
  title: string;
  description: string;
  active_provider_id: string | null;
  pinned_video_path: string | null;
  pinned_video_duration_sec: number | null;
  style_dna_json?: string | null;
  created_at: string;
  updated_at: string;
  archived: boolean;
  take_count: number;
  approved_count: number;
}

export interface AudioQaReport {
  duration_sec: number;
  duration_bucket: string;
  sample_rate_hz: number;
  channels: number;
  peak_dbfs: number;
  estimated_lufs: number;
  intro_silence_sec: number;
  total_silence_ratio: number;
  has_ai_act_marker: boolean;
  clipping_detected: boolean;
  passed: boolean;
  issues: string[];
}

export interface TakeRecord {
  id: string;
  session_id: string;
  parent_take_id: string | null;
  title_en: string;
  title_cs: string;
  prompt: string;
  lyrics: string | null;
  genre: string;
  mood: string;
  tags: string[];
  bpm: number;
  duration_sec: number;
  duration_bucket: 'short_15' | 'short_30' | 'medium_60' | 'full' | string;
  vocal_mode: 'instrumental' | 'vocals' | string;
  vocal_language: string;
  voiceover_safe: boolean;
  seed: number;
  provider_id: string;
  provider_origin: string;
  model_revision: string;
  status: string;
  progress_pct: number;
  phase: string;
  error_message: string | null;
  external_job_id: string | null;
  file_path: string | null;
  audio_format: string;
  file_bytes: number;
  sha256: string | null;
  peaks_hex: string | null;
  qa_json: string | null;
  approved: boolean;
  published_track_id: string | null;
  review_status: string | null;
  style_match_json?: string | null;
  take_role?: string;
  created_at: string;
  updated_at: string;
}

export interface TakeCutRecord {
  id: string;
  parent_take_id: string;
  label: string;
  start_sec: number;
  duration_sec: number;
  duration_bucket: string;
  fade_in_sec: number;
  fade_out_sec: number;
  file_path: string;
  file_bytes: number;
  sha256: string;
  peaks_hex: string;
  published_track_id: string | null;
  review_status: string | null;
  created_at: string;
}

export interface UploadQueueRecord {
  id: string;
  take_id: string;
  cut_id: string | null;
  target_visibility: string;
  idempotency_key: string;
  status: string;
  error_message: string | null;
  upload_id: string | null;
  track_id: string | null;
  attempts: number;
  created_at: string;
  updated_at: string;
}

export interface ConnectionTestResult {
  ok: boolean;
  latency_ms: number;
  status_code: number | null;
  message: string;
}

export interface StorageStats {
  total_bytes: number;
  take_count: number;
  approved_count: number;
  unapproved_bytes: number;
  unapproved_count: number;
}

export interface AccountOverview {
  user: {
    id: string;
    email: string;
    name: string | null;
    workspaceId: string;
    role: 'user' | 'curator' | 'superadmin';
    mfaVerified: boolean;
  };
  plan: {
    id: string;
    name: string;
    active: boolean;
  };
  creditsBalance: number;
  contributorTrust: {
    approvedCount: number;
    requiredCount: number;
    canDirectPublish: boolean;
    suspended: boolean;
    suspendedReason: string | null;
  };
  privateStorage: {
    trackCount: number;
    maxTracks: number;
    usedBytes: number;
    maxBytes: number;
  };
  device: {
    id: string;
    name: string;
  };
}

export interface CuratorQueueItem {
  id: string;
  slug: string;
  title_en: string;
  title_cs: string;
  genre: string;
  mood: string;
  tags: string[];
  vocal_mode: string;
  vocal_language: string;
  bpm: number;
  duration_sec: number;
  duration_bucket: string;
  parent_track_id: string | null;
  voiceover_safe: boolean;
  audio_format: string;
  has_preview: boolean;
  provider_origin: string | null;
  model_revision: string;
  peaks_hex: string | null;
  created_at: string;
  submitted_by_user_id: string | null;
  submitter_email: string | null;
  submitter_approved_count: number;
  recent_submitter_tracks: { id: string; title_en: string; genre: string; duration_sec: number }[];
  audio_url: string;
  preview_url: string;
}

export interface CloudLibraryTrack {
  id: string;
  slug: string;
  title: { en: string; cs: string };
  genre: string;
  mood: string;
  tags: string[];
  vocal_mode: string;
  vocal_language?: string;
  bpm: number;
  duration_sec: number;
  duration_bucket?: string;
  voiceover_safe: boolean;
  audio_url?: string;
  preview_url?: string;
}

export interface PkceStartInfo {
  auth_url: string;
  redirect_uri: string;
  code_verifier: string;
  code_challenge: string;
  state: string;
  loopback_active?: boolean;
}

export interface DesktopDeviceInfo {
  id: string;
  device_name: string;
  mfa_verified: boolean;
  last_used_at: string | null;
  created_at: string;
  revoked_at: string | null;
  current?: boolean;
}

export interface MyDesktopTrack {
  id: string;
  title_en: string;
  title_cs: string;
  genre: string;
  duration_sec: number;
  duration_bucket: string;
  visibility: string;
  review_status: string;
  review_note: string | null;
  created_at: string;
  audio_url: string;
  preview_url: string;
}

export interface SuggestedMetadata {
  title_en: string;
  title_cs: string;
  genre: string;
  mood: string;
  tags: string[];
}

export interface MediaToolsStatus {
  ffmpeg_found: boolean;
  ffprobe_found: boolean;
  ffmpeg_path: string | null;
  ffprobe_path: string | null;
  version: string | null;
  recommended_video_encoder: string;
  platform: string;
}

export interface VideoProbeResult {
  file_path: string;
  duration_sec: number;
  size_bytes: number;
  width: number | null;
  height: number | null;
  fps: number | null;
  video_codec: string | null;
  has_audio: boolean;
  audio_codec: string | null;
}

export interface VideoMixResult {
  output_path: string;
  output_bytes: number;
  duration_sec: number;
  encoder_used: string;
  elapsed_ms: number;
}

export interface AppUpdateCheckResult {
  current_version: string;
  configured: boolean;
  endpoint: string | null;
  available: boolean;
  version: string | null;
  pub_date: string | null;
  notes: string | null;
  message: string;
}

export interface AppUpdateProgressEvent {
  phase: 'downloading' | 'installing' | 'restarting' | string;
  downloaded_bytes: number;
  total_bytes: number | null;
  progress_pct: number | null;
}
