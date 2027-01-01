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

export type NavSection = 'studio' | 'voice' | 'library' | 'providers' | 'queue' | 'account';
export type VoiceSubTab = 'voices' | 'audiobooks' | 'dubbing';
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
  stem_role?: string;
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
  requested_duration_sec?: number | null;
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
  published_visibility?: string | null;
  review_note?: string | null;
  reviewed_at?: string | null;
  verified_at?: string | null;
  verified_account_id?: string | null;
  deleted_at?: string | null;
  style_match_json?: string | null;
  take_role?: string;
  branch_name?: string | null;
  user_notes?: string | null;
  rating?: number | null;
  color_label?: string | null;
  revision_of_track_id?: string | null;
  original_file_path?: string | null;
  source_origin_kind?: 'generated' | 'imported' | string;
  mix_sources?: { take_id: string | null; provider_origin: string; sha256: string; public_eligible: boolean }[];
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
  published_visibility?: string | null;
  review_note?: string | null;
  reviewed_at?: string | null;
  verified_at?: string | null;
  verified_account_id?: string | null;
  deleted_at?: string | null;
  created_at: string;
}

export interface UploadQueueRecord {
  id: string;
  account_id: string | null;
  take_id: string;
  cut_id: string | null;
  target_visibility: string;
  idempotency_key: string;
  status: string;
  error_message: string | null;
  upload_id: string | null;
  track_id: string | null;
  attempts: number;
  attest_ai_generated?: boolean | null;
  attest_no_third_party_copyright?: boolean | null;
  attest_license_grant?: boolean | null;
  source_sha256?: string | null;
  original_source_sha256?: string | null;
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
  revision_of_track_id?: string | null;
  revision_of_title?: string | null;
  revision_of_review_note?: string | null;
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

export interface AppIdentity {
  product_name: string;
  publisher: string;
  version: string;
  build_number: string | null;
  build_date: string;
  git_sha: string | null;
  channel: string;
  os_family: string;
  desktop_env: 'macos' | 'windows' | 'gnome' | 'kde' | 'linux_other' | string;
  arch: string;
  install_type: string;
  auto_update_supported: boolean;
  license: string;
  copyright: string;
}

export interface DiagnosticsSnapshot {
  product_name: string;
  version: string;
  build_number: string | null;
  build_date: string;
  git_sha: string | null;
  channel: string;
  install_type: string;
  os_family: string;
  desktop_env: string;
  arch: string;
  lang: string;
  updater_status: string;
  ffmpeg_available: boolean;
  ffprobe_available: boolean;
  demucs_available: boolean;
  summary_text: string;
}

export type UpdateCheckStatus =
  | 'idle'
  | 'checking'
  | 'up_to_date'
  | 'available'
  | 'error'
  | 'managed_external'
  | 'unconfigured';

export interface StatusChangeEvent {
  track_id: string;
  kind: 'take' | 'cut' | string;
  item_id: string;
  title: string;
  old_status: string | null;
  new_status: string;
  visibility: string;
  review_note: string | null;
}

export interface StatusSyncReport {
  synced_track_ids: string[];
  failed_track_ids: string[];
  missing_on_server_ids: string[];
  changes: StatusChangeEvent[];
  verified_at: string;
  account_user_id: string | null;
}

export interface TrashOverview {
  sessions: SessionRecord[];
  takes: TakeRecord[];
  cuts: TakeCutRecord[];
  total_items: number;
  total_bytes: number;
}

export interface DeleteImpact {
  kind: string;
  id: string;
  take_count: number;
  cut_count: number;
  derived_take_count: number;
  active_queue_count: number;
  total_bytes: number;
}

export interface BackupPreview {
  session_id: string;
  session_title: string;
  include_voice_studio: boolean;
  voice_profiles: string[];
  speech_projects: string[];
  speech_segment_count: number;
  pronunciation_rule_count: number;
  excluded_reference_count: number;
  files: { archive_path: string; source_name: string | null; bytes: number }[];
  preview_id: string;
  take_count: number;
  cut_count: number;
  has_video: boolean;
  include_video: boolean;
  estimated_bytes: number;
  excluded_sensitive: string[];
  missing_files?: string[];
  original_file_count?: number;
  stem_file_count?: number;
  edit_state_count?: number;
  mixer_state_count?: number;
  has_video_timeline?: boolean;
}

export interface BackupExportResult {
  output_path: string;
  output_bytes: number;
  take_count: number;
  cut_count: number;
  included_video: boolean;
  manifest_sha256: string;
}

// ---------- Stage 1.2 Types ----------

export interface CostEstimate {
  provider_id: string;
  billing_mode: string;
  variants: number;
  duration_sec: number;
  amount_per_variant: number | null;
  total_amount: number | null;
  unit: 'local_free' | 'credits' | 'unknown' | string;
  source: string;
  estimated_at: string;
}

export interface GenerationJobRecord {
  id: string;
  batch_id: string;
  session_id: string;
  parent_take_id: string | null;
  revision_of_track_id: string | null;
  provider_id: string;
  provider_kind: string;
  billing_mode: string;
  model_revision: string | null;
  prompt: string;
  payload_json: string;
  seed: number;
  variant_index: number;
  variant_total: number;
  idempotency_key: string;
  estimated_cost_amount: number | null;
  estimated_cost_unit: string;
  estimated_cost_source: string;
  estimated_at: string;
  status: 'queued' | 'running' | 'completed' | 'failed' | 'unknown_outcome' | 'cancelled' | string;
  progress_pct: number;
  error_message: string | null;
  external_job_id: string | null;
  result_take_id: string | null;
  started_at: string | null;
  finished_at: string | null;
  duration_ms: number | null;
  created_at: string;
  updated_at: string;
}

export interface CollectionRecord {
  id: string;
  name: string;
  color: string;
  take_ids: string[];
  created_at: string;
}

export interface SavedFilterRecord {
  id: string;
  name: string;
  filter_json: string;
  created_at: string;
}

export interface DuplicateGroupRecord {
  sha256: string;
  take_ids: string[];
  total_bytes: number;
}

export interface ProviderAnalyticsItem {
  provider_id: string;
  provider_origin: string;
  takes_count: number;
  completed_jobs: number;
  failed_jobs: number;
  total_audio_sec: number;
}

export interface ProductionAnalytics {
  period_days: number | null;
  session_id: string | null;
  total_takes: number;
  total_audio_sec: number;
  kept_takes: number;
  kept_ratio_pct: number;
  rated_takes: number;
  avg_rating: number | null;
  median_generation_ms: number | null;
  disk_usage_bytes: number;
  curator_approved: number;
  curator_pending: number;
  curator_rejected: number;
  curator_revoked: number;
  by_provider: ProviderAnalyticsItem[];
  local_free_jobs: number;
  localiosound_credit_jobs: number;
  estimated_localiosound_credits: number;
  external_unknown_jobs: number;
}

export interface CuratorPublishedTrack {
  id: string;
  title_en: string;
  title_cs: string;
  genre: string;
  bpm: number;
  duration_sec: number;
  submitter_email: string | null;
  reviewed_at: string | null;
  provider_origin: string | null;
  revision_of_track_id: string | null;
  audio_url: string;
  preview_url: string;
}

export interface SmartLibraryFilter {
  bucket?: string;
  sessionId?: string;
  vocalMode?: string;
  voSafeOnly?: boolean;
  qaStatus?: 'all' | 'passed' | 'issues';
  reviewStatus?: string;
  minRating?: number;
  colorLabel?: string;
  bpmMin?: string;
  bpmMax?: string;
  collectionId?: string;
  query?: string;
}

// ---------- Stage 1.3 Audio Studio Types ----------

export interface WavSampleInfo {
  sample_rate: number;
  channels: number;
  total_samples: number;
  duration_sec: number;
  peaks_hex_hi: string;
}

export interface EditorClip {
  id: string;
  source_start_sample: number;
  source_end_sample: number;
  timeline_start_sample: number;
  fade_in_samples: number;
  fade_out_samples: number;
  crossfade_in_samples: number;
  gain_db: number;
  label?: string | null;
}

export interface EditorState {
  sample_rate: number;
  total_source_samples: number;
  bpm: number;
  bpm_source: string;
  beat_origin_sample: number;
  clips: EditorClip[];
}

export interface MixerChannel {
  id: string;
  label: string;
  file_path: string;
  stem_role: string;
  engine: string;
  gain_db: number;
  pan: number;
  mute: boolean;
  solo: boolean;
  eq_low_db: number;
  eq_mid_db: number;
  eq_high_db: number;
}

export interface MixerState {
  channels: MixerChannel[];
  master_gain_db: number;
  target_sample_rate: number;
}

export interface MixerRenderResult {
  output: {
    file_path: string;
    file_bytes: number;
    sha256: string;
    peaks_hex: string;
    duration_sec: number;
    duration_bucket: string;
  };
  channel_peaks_dbfs: [string, number][];
  master_peak_dbfs: number;
  any_imported: boolean;
}

export interface DawExportMarker {
  label: string;
  sample_offset: number;
  time_sec: number;
}

export interface DawExportPlanItem {
  channel_id: string;
  role: string;
  filename: string;
  full_path: string;
  collision: boolean;
}

export interface DawExportOptions {
  session_title: string;
  take_title: string;
  bpm: number;
  template: string;
  include_mix: boolean;
  output_dir: string;
  channels: MixerChannel[];
  markers: DawExportMarker[];
  master_gain_db: number;
  embed_ai_act: boolean;
  model_revision: string;
  job_id: string;
}

export interface DawExportResult {
  output_dir: string;
  exported_files: string[];
  manifest_path: string;
  markers_csv_path: string;
  sample_rate: number;
  total_samples: number;
}

// ---------- Stage 1.4 Optional AI Assistance Types ----------

export interface TimeRange {
  start_sec: number;
  end_sec: number;
}

export interface DetectedSection {
  id: string;
  label: string;
  start_sec: number;
  end_sec: number;
  confidence: number;
  avg_energy_db: number;
  source: 'detected_dsp' | 'manual' | string;
}

export interface AudioAnalysisReport {
  method: string;
  duration_sec: number;
  sample_rate: number;
  estimated_bpm: number;
  bpm_confidence: number;
  beats_sec: number[];
  estimated_key: string;
  key_confidence: number;
  energy_curve: number[];
  energy_hop_sec: number;
  silence_regions: TimeRange[];
  detected_sections: DetectedSection[];
}

export interface SmartCutCandidate {
  rank: number;
  start_sec: number;
  duration_sec: number;
  score: number;
  reason: string;
  beat_aligned: boolean;
  fade_in_sec: number;
  fade_out_sec: number;
}

export interface MasteringIssue {
  code: string;
  severity: 'info' | 'warn' | 'critical' | string;
  explanation_cs: string;
  explanation_en: string;
}

export interface MasteringAdvice {
  current_lufs: number;
  peak_dbfs: number;
  dynamic_range_db: number;
  low_ratio: number;
  mid_ratio: number;
  high_ratio: number;
  issues: MasteringIssue[];
  recommended_lufs: number;
  recommended_vo_pocket: boolean;
  recommended_warmth_eq: boolean;
  recommended_fade_in_sec: number;
  recommended_fade_out_sec: number;
}

export interface PromptTemplateRecord {
  id: string;
  name: string;
  category: string;
  prompt: string;
  negative_prompt: string | null;
  genre: string;
  mood: string;
  bpm: number;
  duration_sec: number;
  sections_json: string | null;
  voice: string;
  vocal_language: string;
  voiceover_safe: boolean;
  notes: string | null;
  created_at: string;
}

// ---------- Stage 1.5 Video Studio Types ----------

export interface AccuratePreviewOptions {
  video_path: string;
  music_path: string;
  preview_start_sec: number;
  preview_duration_sec: number;
  video_duration_sec: number;
  music_duration_sec: number;
  source_has_audio: boolean;
  music_offset_sec: number;
  fade_in_sec: number;
  fade_out_sec: number;
  short_music_mode: string;
  ducking_mode: string;
  ducking_db: number;
  loudness_preset: string;
}

export interface AccuratePreviewResult {
  wav_path: string;
  cache_key: string;
  start_sec: number;
  duration_sec: number;
  cached: boolean;
}

export interface VideoCutMarker {
  id: string;
  time_sec: number;
  label: string;
  kind: 'scene_cut' | 'logo' | 'manual' | string;
  confidence: number;
  confirmed: boolean;
}

export interface SpeechSegment {
  start_sec: number;
  end_sec: number;
  confidence: number;
  needs_confirmation: boolean;
  kind: 'speech' | 'ambient' | string;
}

export interface VideoAnalysisReport {
  video_path: string;
  duration_sec: number;
  fps: number | null;
  has_audio: boolean;
  scene_cuts: VideoCutMarker[];
  speech_segments: SpeechSegment[];
  method: string;
}

export interface VideoTimelineClip {
  id: string;
  take_id: string;
  label: string;
  file_path: string;
  video_start_sec: number;
  duration_sec: number;
  music_offset_sec: number;
  fade_in_sec: number;
  fade_out_sec: number;
  gain_db: number;
  ducking_db: number;
}

export interface VideoTimelineState {
  video_path: string;
  video_duration_sec: number;
  fps: number | null;
  has_audio: boolean;
  clips: VideoTimelineClip[];
  markers: VideoCutMarker[];
  ducking_mode: string;
  loudness_preset: String | string;
  video_mode: 'copy' | 'hw_h264' | 'audio_only_wav' | string;
}

export interface MusicCueSuggestion {
  id: string;
  start_sec: number;
  end_sec: number;
  role: string;
  mood: string;
  energy_hint: string;
  voiceover_safe_needed: boolean;
  reason: string;
  matched_local_take_id: string | null;
  matched_local_title: string | null;
  match_score: number | null;
}

// ---------- Stage 2.0 Feasibility Prototype Types ----------

export interface LocalHardwareReport {
  os: string;
  arch: string;
  cpu_cores: number;
  total_ram_mb: number | null;
  gpu_summary: string;
  recommended_tier: string;
  recommended_model: string;
  manual_override_allowed: boolean;
  notes: string;
}

export interface ArchiveDiffItem {
  take_title: string;
  status: 'unchanged' | 'only_in_archive' | 'only_local' | 'conflict_modified' | string;
  archive_sha256: string | null;
  local_sha256: string | null;
  delta_bytes: number;
}

export interface ArchiveSyncPreview {
  archive_path: string;
  session_id: string;
  unchanged_count: number;
  delta_file_count: number;
  delta_bytes: number;
  conflict_count: number;
  items: ArchiveDiffItem[];
  grants_public_rights: boolean;
}

export interface LocalioBuzzDraftPreview {
  take_id: string;
  title: string;
  description: string;
  tags: string[];
  bpm: number;
  duration_sec: number;
  audio_filename: string;
  output_dir: string;
  idempotency_key: string;
  auto_publish: boolean;
  provenance_note: string;
}

export interface LocalioBuzzDraftResult {
  output_dir: string;
  manifest_path: string;
  audio_path: string;
  auto_publish: boolean;
}

// ---------- Built-in MCP Server (Codex, Antigravity, Claude) ----------

export interface McpSettings {
  enabled: boolean;
  port: number;
  allow_writes: boolean;
  allow_paid_generation: boolean;
  max_variants_per_call: number;
}

export interface McpLogEntry {
  timestamp: string;
  tool: string;
  ok: boolean;
  duration_ms: number;
  summary: string;
}

export interface McpClientSnippet {
  id: 'codex' | 'antigravity' | 'claude' | string;
  name: string;
  config_path_hint: string;
  http_label: string;
  http_snippet: string;
  stdio_label: string;
  stdio_snippet: string;
}

export interface McpStatusSnapshot {
  running: boolean;
  endpoint_url: string;
  exe_path: string;
  settings: McpSettings;
  token_configured: boolean;
  masked_token: string | null;
  tool_count: number;
  clients: McpClientSnippet[];
  recent_logs: McpLogEntry[];
}

export interface McpChangedEvent {
  kind: 'refresh' | 'playback' | string;
  session_id?: string | null;
  action?: 'play' | 'pause' | 'stop' | string;
  take_id?: string | null;
  slot?: SlotId | string;
}

// ---------- Voice Lab, Audiobooks & Video Dubbing Types ----------

export interface VoiceEngineView {
  id: string;
  kind: 'local_voice_http' | 'openai_compatible_tts' | 'elevenlabs_voice' | 'local_whisper' | 'openai_whisper_api' | string;
  domain: 'voice_tts' | 'stt' | string;
  name: string;
  base_url: string | null;
  model_id: string | null;
  enabled: boolean;
  is_default: boolean;
  allowed_host: string | null;
  config_json: string;
  supported_languages: string[];
  supports_cloning: boolean;
  secret_status: SecretStatus;
  created_at: string;
  updated_at: string;
}

export interface VoiceSampleQaReport {
  duration_sec: number;
  sample_rate_hz: number;
  peak_dbfs: number;
  estimated_snr_db: number;
  noise_level: 'low' | 'medium' | 'high' | string;
  clipping_detected: boolean;
  recommended_ok: boolean;
  issues: string[];
}

export interface PreparedVoiceSample {
  wav_path: string;
  peaks_hex: string;
  qa: VoiceSampleQaReport;
}

export interface VoiceProfileRecord {
  id: string;
  name: string;
  language: string;
  kind: 'preset' | 'zero_shot_clone' | 'finetuned_lora' | 'cloud_cloned' | string;
  color: string;
  sample_paths_json: string;
  prepared_ref_wav_path: string | null;
  sample_duration_sec: number;
  default_engine_id: string | null;
  remote_voice_id: string | null;
  checkpoint_path: string | null;
  consent_confirmed: boolean;
  consent_at: string | null;
  consent_note: string | null;
  qa_json: string | null;
  peaks_hex: string | null;
  notes: string;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface VoiceSynthesizeClipResult {
  adapter_applied?: boolean;
  audio_path: string;
  duration_sec: number;
  peaks_hex: string;
  normalized_text: string;
  engine_name: string;
}

export interface PronunciationRuleRecord {
  id: string;
  project_id: string | null;
  language: string;
  pattern: string;
  replacement: string;
  is_regex: boolean;
  enabled: boolean;
  created_at: string;
}

export interface SpeechProjectRecord {
  id: string;
  session_id: string | null;
  kind: 'voiceover' | 'audiobook' | 'video_dub' | string;
  title: string;
  source_language: string;
  target_language: string;
  source_video_path: string | null;
  source_vocals_path: string | null;
  source_me_path: string | null;
  default_voice_profile_id: string | null;
  target_lufs: number;
  mastering_preset: 'acx' | 'podcast' | 'wav' | 'youtube' | string;
  metadata_json: string;
  segment_count: number;
  ready_count: number;
  issue_count: number;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface SpeechChapterRecord {
  id: string;
  project_id: string;
  order_index: number;
  title: string;
  pause_before_ms: number;
  pause_after_ms: number;
  created_at: string;
}

export interface SpeechTakeHistoryEntry {
  stale?: boolean;
  take_index: number;
  audio_path: string;
  duration_sec: number;
  peaks_hex: string;
  engine_name: string;
  created_at: string;
}

export interface SpeechSegmentRecord {
  id: string;
  project_id: string;
  chapter_id: string | null;
  order_index: number;
  speaker_label: string;
  voice_profile_id: string | null;
  source_text: string;
  target_text: string;
  normalized_text: string;
  emotion_hint: string;
  speed_ratio: number;
  pause_after_ms: number;
  source_start_sec: number | null;
  source_end_sec: number | null;
  target_start_sec: number | null;
  target_end_sec: number | null;
  audio_path: string | null;
  audio_duration_sec: number | null;
  peaks_hex: string | null;
  take_count: number;
  active_take_index: number;
  take_history_json: string;
  status: 'draft' | 'queued' | 'ready' | 'qa_warning' | 'approved' | 'failed' | string;
  qa_wer: number | null;
  qa_notes: string | null;
  spoken_transcript: string | null;
  created_at: string;
  updated_at: string;
}

export interface SpeechProjectDetail {
  project: SpeechProjectRecord;
  chapters: SpeechChapterRecord[];
  segments: SpeechSegmentRecord[];
}

export interface AudiobookExportResult {
  output_path: string;
  format: string;
  duration_sec: number;
  chapter_count: number;
  segment_count: number;
  target_lufs: number;
  bytes: number;
}

export interface VideoDubStemsResult {
  vocals_isolated: boolean;
  vocals_path: string;
  me_background_path: string;
  engine: string;
  duration_sec: number;
}

export interface VideoDubRenderResult {
  output_path: string;
  duration_sec: number;
  bytes: number;
  cue_count: number;
  overflow_cues: number;
}

export interface VoiceTrainingJobRecord {
  id: string;
  voice_profile_id: string;
  dataset_dir: string;
  clip_count: number;
  total_audio_sec: number;
  status: 'dataset_ready' | 'queued' | 'running' | 'completed' | 'failed' | string;
  progress_pct: number;
  steps_total: number;
  output_checkpoint_path: string | null;
  metrics_json: string;
  error_message: string | null;
  created_at: string;
  updated_at: string;
}

// ---------- CLI Subscription Agents, Google Colab & Producer Agent ----------

export interface DetectedCliAgent {
  kind: 'cli_antigravity' | 'cli_gemini' | 'cli_claude' | 'cli_codex' | string;
  label: string;
  binary_name: string;
  found: boolean;
  resolved_path: string | null;
  version: string | null;
  recommended_model: string;
  subscription_hint_en: string;
  subscription_hint_cs: string;
  install_hint: string;
}

export interface ColabExportResult {
  export_dir: string;
  notebook_path: string;
  bundle_zip_path: string;
  item_count: number;
  estimated_gpu_minutes: number;
  colab_url: string;
}

export interface ColabCheckpointImportResult {
  voice_profile_id: string;
  checkpoint_path: string;
  training_job_id: string;
}

export interface ColabAudiobookImportResult {
  project_id: string;
  imported_count: number;
  skipped_count: number;
  warnings: string[];
}

export interface ProducerChatTurn {
  role: 'user' | 'assistant';
  content: string;
}

export interface ProducerActionProposal {
  id: string;
  action: string;
  label: string;
  description: string;
  payload: Record<string, unknown>;
  requires_confirmation: boolean;
}

export interface ProducerChatResponse {
  reply: string;
  llm_name: string;
  llm_kind: string;
  proposed_actions: ProducerActionProposal[];
}

export interface ProducerActionExecutionResult {
  ok: boolean;
  message: string;
  created_id: string | null;
  navigate_to: string | null;
  fill_composer: Record<string, unknown> | null;
  colab_export: ColabExportResult | null;
}
