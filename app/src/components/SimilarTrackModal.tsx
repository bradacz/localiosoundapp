import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  AudioWaveform,
  Loader2,
  Music2,
  Sparkles,
  Wand2,
  X,
} from 'lucide-react';
import type { CostEstimate, ProviderView, TakeRecord } from '../types';
import { desktopApi, type SimilarStyleSeed } from '../lib/ipc';
import { LIBRARY_GENRES } from '../lib/catalog';
import type { Lang } from '../i18n/strings';

export interface SimilarGeneratePayload {
  referenceTakeId: string;
  providerId: string;
  prompt: string;
  genre: string;
  mood: string;
  bpm: number;
  allowCustomTempo: boolean;
  durationSec: number;
  musicalKey: string | null;
  styleStrength: number | null;
  voice: 'instrumental' | 'female' | 'male';
  vocalLanguage: string;
  voiceoverSafe: boolean;
  seamlessLoop: boolean;
  variants: number;
  saveAsProjectDna: boolean;
  referenceTitle: string;
  isImported: boolean;
}

interface SimilarTrackModalProps {
  open: boolean;
  lang: Lang;
  sessionId: string;
  take: TakeRecord | null;
  providers: ProviderView[];
  defaultProviderId: string;
  onClose: () => void;
  onGenerate: (payload: SimilarGeneratePayload) => Promise<void>;
}

const MUSICAL_KEYS = [
  'C major',
  'C minor',
  'C# minor',
  'D major',
  'D minor',
  'Eb major',
  'E major',
  'E minor',
  'F major',
  'F minor',
  'F# minor',
  'G major',
  'G minor',
  'Ab major',
  'A major',
  'A minor',
  'Bb major',
  'B minor',
];

const RANGE_DURATION_PRESETS = [15, 30, 60, 90, 120, 180, 240, 300, 480, 600];
const QUICK_TEMPO_PRESETS = [90, 110, 128, 140];

function clamp(n: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, n));
}

function snapToAllowedDuration(value: number, allowed: number[]): number {
  if (!allowed.length) return value;
  let best = allowed[0];
  let bestDiff = Math.abs(value - best);
  for (const cand of allowed) {
    const d = Math.abs(value - cand);
    if (d < bestDiff) {
      best = cand;
      bestDiff = d;
    }
  }
  return best;
}

function formatDuration(sec: number): string {
  const s = Math.max(0, Math.round(sec));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${m}:${String(rem).padStart(2, '0')}`;
}

export const SimilarTrackModal: React.FC<SimilarTrackModalProps> = ({
  open,
  lang,
  sessionId,
  take,
  providers,
  defaultProviderId,
  onClose,
  onGenerate,
}) => {
  const cs = lang === 'cs';
  const enabledProviders = useMemo(() => providers.filter((p) => p.enabled), [providers]);

  const [seed, setSeed] = useState<SimilarStyleSeed | null>(null);
  const [loadingSeed, setLoadingSeed] = useState(false);
  const [seedError, setSeedError] = useState<string | null>(null);

  const [providerId, setProviderId] = useState(defaultProviderId);
  const [styleStrength, setStyleStrength] = useState(65);
  const [durationSec, setDurationSec] = useState(30);
  const [tempoMode, setTempoMode] = useState<'custom' | 'match'>('custom');
  const [bpm, setBpm] = useState(120);
  const [lockKey, setLockKey] = useState(false);
  const [musicalKey, setMusicalKey] = useState('A minor');
  const [prompt, setPrompt] = useState('');
  const [genre, setGenre] = useState('cinematic');
  const [mood, setMood] = useState('warm');
  const [voice, setVoice] = useState<'instrumental' | 'female' | 'male'>('instrumental');
  const [variants, setVariants] = useState(1);
  const [seamlessLoop, setSeamlessLoop] = useState(false);
  const [voiceoverSafe, setVoiceoverSafe] = useState(false);
  const [saveAsProjectDna, setSaveAsProjectDna] = useState(false);
  const [costEstimate, setCostEstimate] = useState<CostEstimate | null>(null);
  const [enhancing, setEnhancing] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const prevFocusRef = useRef<HTMLElement | null>(null);
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const seedReqIdRef = useRef(0);
  const enhanceReqIdRef = useRef(0);
  const activeTakeIdRef = useRef<string | null>(null);

  const selectedProvider = useMemo(() => {
    return (
      enabledProviders.find((p) => p.id === providerId) ??
      enabledProviders.find((p) => p.id === defaultProviderId) ??
      enabledProviders[0] ??
      null
    );
  }, [enabledProviders, providerId, defaultProviderId]);

  const minDur = selectedProvider?.capabilities.min_duration_sec ?? 5;
  const maxDur = selectedProvider?.capabilities.max_duration_sec ?? 600;
  const isFixedList =
    selectedProvider?.capabilities.duration_mode === 'fixed_list' &&
    Boolean(selectedProvider?.capabilities.allowed_durations_sec?.length);
  const allowedDurations = selectedProvider?.capabilities.allowed_durations_sec ?? [];
  const maxVariants = Math.max(1, Math.min(4, selectedProvider?.capabilities.max_batch_size ?? 4));
  const supportsRefAudio = Boolean(selectedProvider?.capabilities.supports_reference_audio);
  const supportsBpm = selectedProvider?.capabilities.supports_bpm ?? true;

  // Focus management & Escape handling
  useEffect(() => {
    if (!open) return;
    prevFocusRef.current = document.activeElement as HTMLElement | null;
    const t = window.setTimeout(() => {
      dialogRef.current?.focus();
    }, 0);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !submitting) {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.clearTimeout(t);
      window.removeEventListener('keydown', onKey, true);
      prevFocusRef.current?.focus?.();
    };
  }, [open, onClose, submitting]);

  // Load seed when opening or switching take
  useEffect(() => {
    if (!open || !take) {
      activeTakeIdRef.current = null;
      return;
    }
    const targetTakeId = take.id;
    activeTakeIdRef.current = targetTakeId;
    const reqId = ++seedReqIdRef.current;
    enhanceReqIdRef.current += 1;

    setSeed(null);
    setSeedError(null);
    setActionError(null);
    setLoadingSeed(true);
    setEnhancing(false);
    setSubmitting(false);
    setSaveAsProjectDna(false);
    setSeamlessLoop(false);
    setVoiceoverSafe(take.voiceover_safe);
    setVoice(take.vocal_mode === 'vocals' ? 'female' : 'instrumental');
    setStyleStrength(65);
    setVariants(1);

    const initialProvider =
      enabledProviders.find((p) => p.id === defaultProviderId) ?? enabledProviders[0] ?? null;
    setProviderId(initialProvider?.id ?? defaultProviderId);

    let cancelled = false;
    void desktopApi
      .buildSimilarStyleSeed(targetTakeId)
      .then((res) => {
        if (cancelled || seedReqIdRef.current !== reqId || activeTakeIdRef.current !== targetTakeId) {
          return;
        }
        setSeed(res);
        setPrompt(res.suggested_prompt);
        setGenre(res.suggested_genre);
        setMood(res.suggested_mood);
        setBpm(clamp(res.detected_bpm, 40, 240));
        setTempoMode('custom');

        if (res.detected_key) {
          setLockKey(true);
          setMusicalKey(res.detected_key);
        } else {
          setLockKey(false);
        }

        const pMin = initialProvider?.capabilities.min_duration_sec ?? 5;
        const pMax = initialProvider?.capabilities.max_duration_sec ?? 600;
        const pFixed =
          initialProvider?.capabilities.duration_mode === 'fixed_list' &&
          Boolean(initialProvider?.capabilities.allowed_durations_sec?.length);
        const rawDur = res.source_duration_sec > 0 ? res.source_duration_sec : 30;
        setDurationSec(
          pFixed
            ? snapToAllowedDuration(rawDur, initialProvider!.capabilities.allowed_durations_sec!)
            : clamp(rawDur, pMin, pMax),
        );
      })
      .catch((err) => {
        if (cancelled || seedReqIdRef.current !== reqId || activeTakeIdRef.current !== targetTakeId) {
          return;
        }
        setSeedError(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        if (!cancelled && seedReqIdRef.current === reqId) {
          setLoadingSeed(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [open, take, defaultProviderId, enabledProviders]);

  // Snap duration & variants when switching provider
  useEffect(() => {
    if (!open || !selectedProvider) return;
    if (isFixedList && allowedDurations.length > 0) {
      setDurationSec((cur) => (allowedDurations.includes(cur) ? cur : snapToAllowedDuration(cur, allowedDurations)));
    } else {
      setDurationSec((cur) => clamp(cur, minDur, maxDur));
    }
    setVariants((cur) => clamp(cur, 1, maxVariants));
  }, [open, selectedProvider, isFixedList, allowedDurations, minDur, maxDur, maxVariants]);

  // Fetch live cost estimate
  useEffect(() => {
    if (!open || !selectedProvider) {
      setCostEstimate(null);
      return;
    }
    let cancelled = false;
    void desktopApi
      .estimateGenerationCost(selectedProvider.id, variants, durationSec)
      .then((est) => {
        if (!cancelled) setCostEstimate(est);
      })
      .catch(() => {
        if (!cancelled) setCostEstimate(null);
      });
    return () => {
      cancelled = true;
    };
  }, [open, selectedProvider, variants, durationSec]);

  if (!open || !take) return null;

  const isImported =
    seed?.is_imported ??
    (take.source_origin_kind === 'imported' || take.provider_origin.startsWith('import:'));
  const displayTitle = cs ? take.title_cs : take.title_en;

  const costBadge = (() => {
    if (!costEstimate) return null;
    if (costEstimate.unit === 'local_free') {
      return cs ? 'Zdarma (lokální běh)' : 'Free (local run)';
    }
    if (costEstimate.unit === 'credits' && costEstimate.total_amount !== null) {
      return cs
        ? `Odhad: ${costEstimate.total_amount.toFixed(0)} kreditů`
        : `Est.: ${costEstimate.total_amount.toFixed(0)} credits`;
    }
    return cs ? 'Účtováno externím API' : 'Billed by external API';
  })();

  const handleEnhance = async () => {
    if (!prompt.trim() || enhancing) return;
    const reqId = ++enhanceReqIdRef.current;
    const targetTakeId = take.id;
    setEnhancing(true);
    setActionError(null);
    try {
      const enhanced = await desktopApi.copilotEnhancePrompt({
        session_id: sessionId,
        prompt: prompt.trim(),
        genre,
        mood,
        bpm,
        duration_sec: durationSec,
      });
      if (enhanceReqIdRef.current === reqId && activeTakeIdRef.current === targetTakeId) {
        setPrompt(enhanced);
      }
    } catch (err) {
      if (enhanceReqIdRef.current === reqId && activeTakeIdRef.current === targetTakeId) {
        setActionError(err instanceof Error ? err.message : String(err));
      }
    } finally {
      if (enhanceReqIdRef.current === reqId) setEnhancing(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedProvider || !prompt.trim() || submitting) return;
    setSubmitting(true);
    setActionError(null);
    try {
      const targetBpm =
        tempoMode === 'match' && seed ? clamp(seed.detected_bpm, 40, 240) : clamp(bpm, 40, 240);
      await onGenerate({
        referenceTakeId: take.id,
        providerId: selectedProvider.id,
        prompt: prompt.trim(),
        genre,
        mood: mood.trim() || 'warm',
        bpm: targetBpm,
        allowCustomTempo: tempoMode === 'custom',
        durationSec,
        musicalKey: lockKey && musicalKey.trim() ? musicalKey.trim() : null,
        styleStrength: supportsRefAudio ? styleStrength : null,
        voice,
        vocalLanguage: take.vocal_language || 'en',
        voiceoverSafe,
        seamlessLoop,
        variants,
        saveAsProjectDna,
        referenceTitle: displayTitle,
        isImported,
      });
      onClose();
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={() => {
        if (!submitting) onClose();
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={cs ? 'Vygenerovat v podobném stylu' : 'Generate similar style'}
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-2xl max-h-[90vh] flex flex-col bg-[#0D0F14] border border-white/[0.1] rounded-2xl shadow-2xl overflow-hidden focus:outline-none"
      >
        {/* Header */}
        <header className="px-5 py-3.5 border-b border-white/[0.08] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-8 h-8 rounded-lg bg-[#FF5A36]/15 border border-[#FF5A36]/35 flex items-center justify-center shrink-0">
              <Sparkles className="w-4 h-4 text-[#FF8A3D]" />
            </div>
            <div className="min-w-0">
              <h2 className="text-[14.5px] font-semibold text-white truncate">
                {cs ? 'Vygenerovat v podobném stylu' : 'Generate in a similar style'}
              </h2>
              <p className="text-[11.5px] text-[#8E98A8] truncate">
                {cs ? 'Reference:' : 'Reference:'} {displayTitle}
              </p>
            </div>
          </div>
          <button
            type="button"
            disabled={submitting}
            onClick={onClose}
            aria-label={cs ? 'Zavřít' : 'Close'}
            className="p-1.5 rounded-lg text-[#9AA3B2] hover:text-white hover:bg-white/[0.08] transition disabled:opacity-40"
          >
            <X className="w-4 h-4" />
          </button>
        </header>

        {/* Body */}
        <form id="similar-track-form" onSubmit={handleSubmit} className="flex-1 overflow-y-auto p-5 space-y-4">
          {/* Section 1: Analyzed Reference Profile */}
          <section className="rounded-xl bg-[#111318] border border-white/[0.07] p-3.5 space-y-2.5">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 min-w-0">
                <AudioWaveform className="w-3.5 h-3.5 text-[#FF8A3D] shrink-0" />
                <span className="text-[11.5px] font-semibold uppercase tracking-wider text-[#9AA3B2]">
                  {cs ? 'Analyzovaný profil reference' : 'Analyzed Reference Profile'}
                </span>
              </div>
              <span
                className={`text-[10px] font-mono px-1.5 py-0.5 rounded border shrink-0 ${
                  isImported
                    ? 'bg-sky-500/15 border-sky-500/35 text-sky-300'
                    : 'bg-purple-500/15 border-purple-500/35 text-purple-300'
                }`}
              >
                {isImported ? 'Import' : 'AI'}
              </span>
            </div>

            {loadingSeed && (
              <div className="flex items-center gap-2 text-[12px] text-[#9AA3B2] py-2">
                <Loader2 className="w-3.5 h-3.5 animate-spin text-[#FF8A3D]" />
                {cs ? 'Měřím BPM, tóninu a spektrální charakter…' : 'Measuring BPM, key and tonal balance…'}
              </div>
            )}

            {seedError && (
              <div className="text-[12px] text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-lg px-3 py-2">
                {seedError}
              </div>
            )}

            {seed && !loadingSeed && (
              <>
                <div className="grid grid-cols-2 sm:grid-cols-5 gap-2 text-[11.5px]">
                  <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] px-2.5 py-1.5">
                    <div className="text-[10px] text-[#687283]">BPM</div>
                    <div className="font-mono text-white font-medium">
                      {seed.detected_bpm}
                      {seed.bpm_confidence > 0 && (
                        <span className="text-[10px] text-[#8E98A8] ml-1">
                          {Math.round(seed.bpm_confidence * 100)}%
                        </span>
                      )}
                    </div>
                  </div>
                  <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] px-2.5 py-1.5">
                    <div className="text-[10px] text-[#687283]">{cs ? 'Tónina' : 'Key'}</div>
                    <div className="font-mono text-white font-medium truncate">
                      {seed.detected_key || (cs ? 'Neurčena' : 'Unknown')}
                      {seed.detected_key && seed.key_confidence > 0 && (
                        <span className="text-[10px] text-[#8E98A8] ml-1">
                          {Math.round(seed.key_confidence * 100)}%
                        </span>
                      )}
                    </div>
                  </div>
                  <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] px-2.5 py-1.5">
                    <div className="text-[10px] text-[#687283]">{cs ? 'Původní délka' : 'Source len.'}</div>
                    <div className="font-mono text-white font-medium">
                      {formatDuration(seed.source_duration_sec)}
                    </div>
                  </div>
                  <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] px-2.5 py-1.5">
                    <div className="text-[10px] text-[#687283]">{cs ? 'Hlasitost' : 'Loudness'}</div>
                    <div className="font-mono text-white font-medium">
                      {seed.estimated_lufs.toFixed(1)} LUFS
                    </div>
                  </div>
                  <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] px-2.5 py-1.5">
                    <div className="text-[10px] text-[#687283]">{cs ? 'Dynamika' : 'Dynamics'}</div>
                    <div className="font-mono text-white font-medium">
                      {seed.dynamic_range_db.toFixed(1)} dB
                    </div>
                  </div>
                </div>
                <p className="text-[11.5px] text-[#A8B1C0]">
                  {cs ? seed.tonal_summary_cs : seed.tonal_summary_en}
                </p>
              </>
            )}
          </section>

          {/* Section 2: Provider & Reference Capability */}
          <section className="rounded-xl bg-[#111318] border border-white/[0.07] p-3.5 space-y-2.5">
            <div className="flex items-center justify-between gap-2 flex-wrap">
              <label htmlFor="similar-provider-select" className="text-[11.5px] font-semibold uppercase tracking-wider text-[#9AA3B2]">
                {cs ? 'AI Poskytovatel' : 'AI Provider'}
              </label>
              {costBadge && (
                <span className="text-[11px] font-mono text-[#C4CBD6] bg-white/[0.05] px-2 py-0.5 rounded">
                  {costBadge}
                </span>
              )}
            </div>

            <select
              id="similar-provider-select"
              value={selectedProvider?.id ?? ''}
              onChange={(e) => setProviderId(e.target.value)}
              className="w-full bg-[#090A0D] border border-white/[0.1] rounded-lg px-3 py-2 text-[12.5px] text-white focus:outline-none focus:border-[#FF5A36]/60"
            >
              {enabledProviders.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.capabilities.supports_reference_audio ? (cs ? 'audio reference' : 'audio ref') : (cs ? 'text + BPM' : 'text + BPM')})
                </option>
              ))}
            </select>

            {supportsRefAudio ? (
              <div className="rounded-lg bg-emerald-500/10 border border-emerald-500/30 p-2.5 space-y-2">
                <p className="text-[11.5px] text-emerald-300">
                  {cs
                    ? 'Skutečná audio reference (audio-to-audio): model dostane přímo referenční nahrávku + sílu podobnosti.'
                    : 'Direct audio reference (audio-to-audio): sends the reference audio + similarity strength.'}
                </p>
                <label className="block space-y-1">
                  <div className="flex justify-between text-[11px] text-emerald-200 font-mono">
                    <span>{cs ? 'Síla podobnosti' : 'Style similarity'}</span>
                    <span>{styleStrength}%</span>
                  </div>
                  <input
                    type="range"
                    min={20}
                    max={95}
                    step={1}
                    value={styleStrength}
                    onChange={(e) => setStyleStrength(Number(e.target.value))}
                    className="w-full accent-emerald-400"
                  />
                </label>
              </div>
            ) : (
              <div className="rounded-lg bg-amber-500/10 border border-amber-500/30 p-2.5">
                <p className="text-[11.5px] text-amber-200">
                  {cs
                    ? 'Stylový profil (text + tónina + BPM): tento poskytovatel nepřijímá audio soubor jako referenci — styl se přenese přes naměřený profil a zadání.'
                    : 'Style profile (text + key + BPM): this provider does not accept reference audio — style is guided via measured profile and prompt.'}
                </p>
              </div>
            )}
          </section>

          {/* Section 3: Target Duration, Tempo & Key */}
          <section className="rounded-xl bg-[#111318] border border-white/[0.07] p-3.5 space-y-3.5">
            <div className="flex items-center gap-2">
              <Music2 className="w-3.5 h-3.5 text-[#FF8A3D]" />
              <span className="text-[11.5px] font-semibold uppercase tracking-wider text-[#9AA3B2]">
                {cs ? 'Cílová délka, tempo a tónina' : 'Target Duration, Tempo & Key'}
              </span>
            </div>

            {/* Duration */}
            <div className="space-y-2">
              <div className="flex items-center justify-between text-[12px]">
                <span className="text-[#C4CBD6]">{cs ? 'Délka nové skladby' : 'New track length'}</span>
                <span className="font-mono text-white font-medium">
                  {durationSec}s ({formatDuration(durationSec)})
                </span>
              </div>

              {isFixedList ? (
                <div className="space-y-1.5">
                  <div className="flex flex-wrap gap-1.5">
                    {allowedDurations.map((d) => (
                      <button
                        key={d}
                        type="button"
                        onClick={() => setDurationSec(d)}
                        className={`px-3 py-1.5 rounded-lg text-[12px] font-mono border transition ${
                          durationSec === d
                            ? 'bg-[#FF5A36]/20 border-[#FF5A36] text-[#FF8A3D]'
                            : 'bg-[#090A0D] border-white/[0.08] text-[#C4CBD6] hover:border-white/[0.2]'
                        }`}
                      >
                        {d}s
                      </button>
                    ))}
                  </div>
                  <p className="text-[11px] text-[#8E98A8]">
                    {cs
                      ? `${selectedProvider?.name} podporuje pevné délky (${allowedDurations.map((d) => `${d}s`).join(', ')}). Pro libovolnou délku přepněte na lokální ACE-Step, RunPod, Google Lyria 4 nebo ElevenLabs.`
                      : `${selectedProvider?.name} supports fixed lengths (${allowedDurations.map((d) => `${d}s`).join(', ')}). Switch to local ACE-Step, RunPod, Google Lyria 4 or ElevenLabs for custom lengths.`}
                  </p>
                </div>
              ) : (
                <div className="space-y-2">
                  <div className="flex flex-wrap gap-1.5">
                    {RANGE_DURATION_PRESETS.filter((d) => d >= minDur && d <= maxDur).map((d) => (
                      <button
                        key={d}
                        type="button"
                        onClick={() => setDurationSec(d)}
                        className={`px-2.5 py-1 rounded-md text-[11.5px] font-mono border transition ${
                          durationSec === d
                            ? 'bg-[#FF5A36]/20 border-[#FF5A36] text-[#FF8A3D]'
                            : 'bg-[#090A0D] border-white/[0.08] text-[#C4CBD6] hover:border-white/[0.2]'
                        }`}
                      >
                        {d >= 60 && d % 60 === 0 ? `${d / 60}m` : `${d}s`}
                      </button>
                    ))}
                    {seed && (
                      <button
                        type="button"
                        onClick={() => setDurationSec(clamp(seed.source_duration_sec, minDur, maxDur))}
                        className="px-2.5 py-1 rounded-md text-[11.5px] font-mono border bg-[#090A0D] border-white/[0.08] text-[#9AA3B2] hover:text-white hover:border-white/[0.2] transition"
                      >
                        {cs ? 'Originál' : 'Original'} ({clamp(seed.source_duration_sec, minDur, maxDur)}s)
                      </button>
                    )}
                  </div>
                  <div className="flex items-center gap-3">
                    <input
                      type="range"
                      min={minDur}
                      max={maxDur}
                      step={1}
                      value={clamp(durationSec, minDur, maxDur)}
                      onChange={(e) => setDurationSec(Number(e.target.value))}
                      className="flex-1 accent-[#FF5A36]"
                    />
                    <input
                      type="number"
                      min={minDur}
                      max={maxDur}
                      value={durationSec}
                      onChange={(e) => {
                        const n = Number(e.target.value);
                        if (Number.isFinite(n)) setDurationSec(clamp(Math.round(n), minDur, maxDur));
                      }}
                      className="w-20 bg-[#090A0D] border border-white/[0.1] rounded-lg px-2 py-1 text-[12px] font-mono text-white text-right"
                    />
                  </div>
                </div>
              )}
            </div>

            {/* Tempo (BPM) */}
            <div className="pt-2 border-t border-white/[0.06] space-y-2">
              <div className="flex items-center justify-between gap-2 flex-wrap">
                <span className="text-[12px] text-[#C4CBD6]">{cs ? 'Tempo (BPM)' : 'Tempo (BPM)'}</span>
                <div className="inline-flex rounded-lg bg-[#090A0D] border border-white/[0.08] p-0.5 text-[11px]">
                  <button
                    type="button"
                    onClick={() => setTempoMode('custom')}
                    className={`px-2.5 py-1 rounded-md transition ${
                      tempoMode === 'custom'
                        ? 'bg-[#FF5A36] text-white font-medium'
                        : 'text-[#9AA3B2] hover:text-white'
                    }`}
                  >
                    {cs ? 'Vlastní tempo' : 'Custom tempo'}
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setTempoMode('match');
                      if (seed) setBpm(clamp(seed.detected_bpm, 40, 240));
                    }}
                    className={`px-2.5 py-1 rounded-md transition ${
                      tempoMode === 'match'
                        ? 'bg-[#FF5A36] text-white font-medium'
                        : 'text-[#9AA3B2] hover:text-white'
                    }`}
                  >
                    {cs ? 'Držet původní (±8)' : 'Match original (±8)'}
                  </button>
                </div>
              </div>

              <div className="flex flex-wrap gap-1.5">
                {seed && (
                  <>
                    <button
                      type="button"
                      onClick={() => {
                        setTempoMode('match');
                        setBpm(clamp(seed.detected_bpm, 40, 240));
                      }}
                      className={`px-2.5 py-1 rounded-md text-[11.5px] font-mono border transition ${
                        bpm === seed.detected_bpm && tempoMode === 'match'
                          ? 'bg-emerald-500/20 border-emerald-500/45 text-emerald-300'
                          : 'bg-[#090A0D] border-white/[0.08] text-[#C4CBD6] hover:border-white/[0.2]'
                      }`}
                    >
                      {cs ? `Původní (${seed.detected_bpm})` : `Original (${seed.detected_bpm})`}
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setTempoMode('custom');
                        setBpm(clamp(Math.round(seed.detected_bpm * 0.85), 40, 240));
                      }}
                      className="px-2 py-1 rounded-md text-[11.5px] font-mono border bg-[#090A0D] border-white/[0.08] text-[#9AA3B2] hover:text-white hover:border-white/[0.2]"
                    >
                      -15%
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setTempoMode('custom');
                        setBpm(clamp(Math.round(seed.detected_bpm * 1.15), 40, 240));
                      }}
                      className="px-2 py-1 rounded-md text-[11.5px] font-mono border bg-[#090A0D] border-white/[0.08] text-[#9AA3B2] hover:text-white hover:border-white/[0.2]"
                    >
                      +15%
                    </button>
                  </>
                )}
                {QUICK_TEMPO_PRESETS.map((t) => (
                  <button
                    key={t}
                    type="button"
                    onClick={() => {
                      setTempoMode('custom');
                      setBpm(t);
                    }}
                    className={`px-2.5 py-1 rounded-md text-[11.5px] font-mono border transition ${
                      bpm === t && tempoMode === 'custom'
                        ? 'bg-[#FF5A36]/20 border-[#FF5A36] text-[#FF8A3D]'
                        : 'bg-[#090A0D] border-white/[0.08] text-[#C4CBD6] hover:border-white/[0.2]'
                    }`}
                  >
                    {t}
                  </button>
                ))}
              </div>

              <div className="flex items-center gap-3">
                <input
                  type="range"
                  min={40}
                  max={240}
                  step={1}
                  value={bpm}
                  onChange={(e) => {
                    setTempoMode('custom');
                    setBpm(Number(e.target.value));
                  }}
                  className="flex-1 accent-[#FF5A36]"
                />
                <input
                  type="number"
                  min={40}
                  max={240}
                  value={bpm}
                  onChange={(e) => {
                    const n = Number(e.target.value);
                    if (Number.isFinite(n)) {
                      setTempoMode('custom');
                      setBpm(clamp(Math.round(n), 40, 240));
                    }
                  }}
                  className="w-20 bg-[#090A0D] border border-white/[0.1] rounded-lg px-2 py-1 text-[12px] font-mono text-white text-right"
                />
              </div>

              {!supportsBpm && (
                <p className="text-[11px] text-[#8E98A8]">
                  {cs
                    ? 'Tento poskytovatel nemá samostatný BPM parametr — tempo se předá v textovém zadání.'
                    : 'This provider has no native BPM parameter — tempo is passed inside the text prompt.'}
                </p>
              )}
            </div>

            {/* Key Lock */}
            <div className="pt-2 border-t border-white/[0.06] flex items-center justify-between gap-3 flex-wrap">
              <label className="flex items-center gap-2 text-[12px] text-[#C4CBD6] cursor-pointer">
                <input
                  type="checkbox"
                  checked={lockKey}
                  onChange={(e) => setLockKey(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                {seed?.detected_key
                  ? cs
                    ? `Držet tóninu (${seed.detected_key})`
                    : `Keep key (${seed.detected_key})`
                  : cs
                    ? 'Zadat vlastní tóninu'
                    : 'Lock musical key'}
              </label>
              {lockKey && (
                <select
                  value={MUSICAL_KEYS.includes(musicalKey) ? musicalKey : 'A minor'}
                  onChange={(e) => setMusicalKey(e.target.value)}
                  className="bg-[#090A0D] border border-white/[0.1] rounded-lg px-2.5 py-1 text-[12px] font-mono text-white"
                >
                  {MUSICAL_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {k}
                    </option>
                  ))}
                </select>
              )}
            </div>
          </section>

          {/* Section 4: Style Description & Options */}
          <section className="rounded-xl bg-[#111318] border border-white/[0.07] p-3.5 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <label htmlFor="similar-prompt-input" className="text-[11.5px] font-semibold uppercase tracking-wider text-[#9AA3B2]">
                {cs ? 'Popis stylu a zadání' : 'Style Description & Prompt'}
              </label>
              <button
                type="button"
                disabled={enhancing || !prompt.trim()}
                onClick={() => void handleEnhance()}
                className="flex items-center gap-1.5 text-[11.5px] text-[#FF8A3D] hover:text-white disabled:opacity-40 transition"
              >
                {enhancing ? (
                  <Loader2 className="w-3 h-3 animate-spin" />
                ) : (
                  <Wand2 className="w-3 h-3" />
                )}
                {cs ? 'Vylepšit přes AI Co-pilot' : 'Enhance via AI Co-pilot'}
              </button>
            </div>

            <textarea
              id="similar-prompt-input"
              rows={3}
              value={prompt}
              onChange={(e) => setPrompt(e.target.value)}
              placeholder={cs ? 'Popište hudební styl, nástroje a atmosféru…' : 'Describe musical style, instruments and mood…'}
              className="w-full bg-[#090A0D] border border-white/[0.1] rounded-lg px-3 py-2 text-[12.5px] text-white placeholder-[#687283] focus:outline-none focus:border-[#FF5A36]/60 resize-y"
            />

            <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
              <label className="space-y-1">
                <span className="text-[11px] text-[#8E98A8]">{cs ? 'Žánr' : 'Genre'}</span>
                <select
                  value={LIBRARY_GENRES.some((g) => g.id === genre) ? genre : 'cinematic'}
                  onChange={(e) => setGenre(e.target.value)}
                  className="w-full bg-[#090A0D] border border-white/[0.1] rounded-lg px-2 py-1.5 text-[12px] text-white"
                >
                  {LIBRARY_GENRES.map((g) => (
                    <option key={g.id} value={g.id}>
                      {g.label[lang]}
                    </option>
                  ))}
                </select>
              </label>

              <label className="space-y-1">
                <span className="text-[11px] text-[#8E98A8]">{cs ? 'Nálada' : 'Mood'}</span>
                <input
                  value={mood}
                  onChange={(e) => setMood(e.target.value)}
                  className="w-full bg-[#090A0D] border border-white/[0.1] rounded-lg px-2.5 py-1.5 text-[12px] text-white"
                />
              </label>

              <label className="space-y-1">
                <span className="text-[11px] text-[#8E98A8]">{cs ? 'Vokály' : 'Vocals'}</span>
                <select
                  value={voice}
                  onChange={(e) => setVoice(e.target.value as 'instrumental' | 'female' | 'male')}
                  className="w-full bg-[#090A0D] border border-white/[0.1] rounded-lg px-2 py-1.5 text-[12px] text-white"
                >
                  <option value="instrumental">{cs ? 'Instrumentální' : 'Instrumental'}</option>
                  <option value="female">{cs ? 'Ženský vokál' : 'Female vocal'}</option>
                  <option value="male">{cs ? 'Mužský vokál' : 'Male vocal'}</option>
                </select>
              </label>

              <label className="space-y-1">
                <span className="text-[11px] text-[#8E98A8]">{cs ? 'Varianty' : 'Variants'}</span>
                <select
                  value={variants}
                  onChange={(e) => setVariants(Number(e.target.value))}
                  className="w-full bg-[#090A0D] border border-white/[0.1] rounded-lg px-2 py-1.5 text-[12px] font-mono text-white"
                >
                  {Array.from({ length: maxVariants }, (_, i) => i + 1).map((v) => (
                    <option key={v} value={v}>
                      {v}×
                    </option>
                  ))}
                </select>
              </label>
            </div>

            <div className="flex flex-wrap gap-x-5 gap-y-2 pt-1 text-[12px] text-[#C4CBD6]">
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={seamlessLoop}
                  onChange={(e) => setSeamlessLoop(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                {cs ? 'Seamless Loop' : 'Seamless Loop'}
              </label>
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={voiceoverSafe}
                  onChange={(e) => setVoiceoverSafe(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                {cs ? 'Vhodné pod mluvené slovo' : 'Voiceover-safe'}
              </label>
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={saveAsProjectDna}
                  onChange={(e) => setSaveAsProjectDna(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                {cs ? 'Uložit profil i jako Style DNA projektu' : 'Save profile as project Style DNA'}
              </label>
            </div>
          </section>

          {/* Section 5: Copyright reminder for imported tracks */}
          {isImported && (
            <div className="flex items-start gap-2.5 rounded-xl bg-amber-500/10 border border-amber-500/30 px-3.5 py-2.5 text-[11.5px] text-amber-200">
              <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5 text-amber-300" />
              <p>
                {cs
                  ? 'Nová skladba bude nově vygenerovaná zvoleným AI modelem. Pokud jako referenci používáte cizí chráněnou nahrávku, před případnou veřejnou publikací ověřte autorská práva.'
                  : 'The new track will be freshly generated by the selected AI model. If using a third-party copyrighted recording as reference, verify rights before public publication.'}
              </p>
            </div>
          )}

          {actionError && (
            <div className="text-[12px] text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-lg px-3 py-2">
              {actionError}
            </div>
          )}
        </form>

        {/* Footer */}
        <footer className="px-5 py-3.5 border-t border-white/[0.08] flex items-center justify-end gap-2.5 shrink-0">
          <button
            type="button"
            disabled={submitting}
            onClick={onClose}
            className="px-4 py-2 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12.5px] text-[#C4CBD6] transition disabled:opacity-40"
          >
            {cs ? 'Zrušit' : 'Cancel'}
          </button>
          <button
            type="submit"
            form="similar-track-form"
            disabled={submitting || loadingSeed || !selectedProvider || !prompt.trim()}
            className="flex items-center gap-2 px-4 py-2 rounded-lg bg-[#FF5A36] hover:bg-[#FF6E4E] text-white text-[12.5px] font-medium transition disabled:opacity-40"
          >
            {submitting ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Sparkles className="w-3.5 h-3.5" />
            )}
            {cs ? 'Vygenerovat podobnou skladbu' : 'Generate similar track'}
          </button>
        </footer>
      </div>
    </div>
  );
};
