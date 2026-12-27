import React, { useEffect, useRef, useState } from 'react';
import { Layers, Loader2, Repeat, Send, Sparkles, Wand2 } from 'lucide-react';
import { LIBRARY_GENRES, maxLyricWordsForDuration } from '../lib/catalog';
import type {
  PromptTemplateRecord,
  ProviderView,
  SectionBlock,
  SessionStyleDna,
  TakeRecord,
} from '../types';
import { STRINGS, type Lang } from '../i18n/strings';

export interface ComposerPayload {
  prompt: string;
  lyrics: string | null;
  genre: string;
  mood: string;
  bpm: number;
  durationSec: number;
  voice: string;
  vocalLanguage: string;
  voiceoverSafe: boolean;
  variants: number;
  matrixMode: 'seed' | 'energy';
  roleHint: string;
  sectionsPrompt: string | null;
  seamlessLoop: boolean;
  demoFallback: boolean;
}

interface ComposerDraft {
  genre: string;
  mood: string;
  bpm: number;
  durationSec: number;
  voice: string;
  vocalLanguage: string;
  lyrics: string;
  voiceoverSafe: boolean;
  variants: number;
  matrixMode: 'seed' | 'energy';
  roleHint: string;
  seamlessLoop: boolean;
  showSections: boolean;
  sections: SectionBlock[];
  demoFallback: boolean;
}

const DEFAULT_DRAFT: ComposerDraft = {
  genre: 'cinematic',
  mood: 'suspense',
  bpm: 110,
  durationSec: 30,
  voice: 'instrumental',
  vocalLanguage: 'en',
  lyrics: '',
  voiceoverSafe: true,
  variants: 1,
  matrixMode: 'seed',
  roleHint: 'main',
  seamlessLoop: false,
  showSections: false,
  sections: [],
  demoFallback: false,
};

interface ComposerBarProps {
  lang: Lang;
  sessionId?: string | null;
  provider: ProviderView | undefined;
  styleDna?: SessionStyleDna | null;
  pinnedVideoDuration: number | null;
  forkLabel: string | null;
  forkSeed?: TakeRecord | null;
  onClearFork: () => void;
  revisionOfTrackId?: string | null;
  revisionLabel?: string | null;
  onClearRevision?: () => void;
  templateSeed?: PromptTemplateRecord | null;
  onClearTemplateSeed?: () => void;
  onOpenTemplates?: () => void;
  prompt: string;
  onPromptChange: (val: string) => void;
  isGenerating: boolean;
  onGenerate: (payload: ComposerPayload) => void;
  onEnhancePrompt: (args: { prompt: string; genre: string; mood: string; bpm: number; duration_sec: number }) => Promise<void>;
  onDraftLyrics: (args: { prompt: string; duration_sec: number; language: string }) => Promise<string>;
}

const DURATION_PRESETS = [15, 30, 60, 120, 180, 240, 300, 480, 600];
const MOODS = ['upbeat', 'warm', 'calm', 'energetic', 'suspense', 'melancholic', 'dreamy', 'epic', 'romantic'];
const ROLE_OPTIONS = [
  { id: 'main', cs: 'Main', en: 'Main' },
  { id: 'underscore', cs: 'Underscore', en: 'Underscore' },
  { id: 'tension', cs: 'Tension', en: 'Tension' },
  { id: 'outro', cs: 'Outro', en: 'Outro' },
  { id: 'bumper', cs: 'Bumper', en: 'Bumper' },
  { id: 'sting', cs: 'Sting', en: 'Sting' },
];
const SECTION_CHOICES = ['Intro', 'Verse', 'Build', 'Chorus', 'Drop', 'Bridge', 'Outro'];

export const ComposerBar: React.FC<ComposerBarProps> = ({
  lang,
  sessionId = null,
  provider,
  styleDna,
  pinnedVideoDuration,
  forkLabel,
  forkSeed,
  onClearFork,
  revisionOfTrackId = null,
  revisionLabel = null,
  onClearRevision,
  templateSeed = null,
  onClearTemplateSeed,
  onOpenTemplates,
  prompt,
  onPromptChange,
  isGenerating,
  onGenerate,
  onEnhancePrompt,
  onDraftLyrics,
}) => {
  const t = STRINGS[lang];
  const caps = provider?.capabilities;
  const [genre, setGenre] = useState('cinematic');
  const [mood, setMood] = useState('suspense');
  const [bpm, setBpm] = useState(110);
  const [durationSec, setDurationSec] = useState(30);
  const [voice, setVoice] = useState('instrumental');
  const [vocalLanguage, setVocalLanguage] = useState('en');
  const [lyrics, setLyrics] = useState('');
  const [voiceoverSafe, setVoiceoverSafe] = useState(true);
  const [variants, setVariants] = useState(1);
  const [matrixMode, setMatrixMode] = useState<'seed' | 'energy'>('seed');
  const [roleHint, setRoleHint] = useState('main');
  const [seamlessLoop, setSeamlessLoop] = useState(false);
  const [showSections, setShowSections] = useState(false);
  const [sections, setSections] = useState<SectionBlock[]>([]);
  const [demoFallback, setDemoFallback] = useState(false);
  const [copilotBusy, setCopilotBusy] = useState(false);
  const [maxBatchCredits, setMaxBatchCredits] = useState<string>(() => {
    try {
      return localStorage.getItem('ls_max_batch_credits') ?? '';
    } catch {
      return '';
    }
  });
  const draftsBySessionRef = useRef<Record<string, ComposerDraft>>({});
  const prevSessionRef = useRef<string | null>(sessionId);
  const sessionIdRef = useRef<string | null>(sessionId);
  sessionIdRef.current = sessionId;
  const lyricsRef = useRef(lyrics);
  lyricsRef.current = lyrics;
  const copilotReqIdRef = useRef(0);

  // R1: Keep full composer form state (lyrics, voice, sections, demo toggle, etc.) isolated per session.
  useEffect(() => {
    const prev = prevSessionRef.current;
    if (prev === sessionId) return;
    copilotReqIdRef.current += 1;
    setCopilotBusy(false);
    if (prev) {
      draftsBySessionRef.current[prev] = {
        genre,
        mood,
        bpm,
        durationSec,
        voice,
        vocalLanguage,
        lyrics,
        voiceoverSafe,
        variants,
        matrixMode,
        roleHint,
        seamlessLoop,
        showSections,
        sections,
        demoFallback,
      };
    }
    prevSessionRef.current = sessionId;
    const next = (sessionId && draftsBySessionRef.current[sessionId]) || DEFAULT_DRAFT;
    setGenre(next.genre);
    setMood(next.mood);
    setBpm(next.bpm);
    setDurationSec(next.durationSec);
    setVoice(next.voice);
    setVocalLanguage(next.vocalLanguage);
    setLyrics(next.lyrics);
    setVoiceoverSafe(next.voiceoverSafe);
    setVariants(next.variants);
    setMatrixMode(next.matrixMode);
    setRoleHint(next.roleHint);
    setSeamlessLoop(next.seamlessLoop);
    setShowSections(next.showSections);
    setSections(next.sections);
    setDemoFallback(next.demoFallback);
  }, [sessionId]);

  // Sync all musical parameters when forking from a parent take
  useEffect(() => {
    if (!forkSeed) return;
    setGenre(forkSeed.genre);
    setMood(forkSeed.mood);
    setBpm(forkSeed.bpm);
    setDurationSec(forkSeed.duration_sec);
    setVoice(forkSeed.vocal_mode === 'vocals' ? 'female' : 'instrumental');
    setVocalLanguage(forkSeed.vocal_language || 'en');
    setLyrics(forkSeed.lyrics || '');
    setVoiceoverSafe(forkSeed.voiceover_safe);
  }, [forkSeed?.id]);

  // Apply full prompt template parameters (not just prompt text)
  useEffect(() => {
    if (!templateSeed) return;
    if (templateSeed.genre) setGenre(templateSeed.genre);
    if (templateSeed.mood) setMood(templateSeed.mood);
    if (Number.isFinite(templateSeed.bpm) && templateSeed.bpm >= 40) {
      setBpm(Math.min(240, Math.round(templateSeed.bpm)));
    }
    if (Number.isFinite(templateSeed.duration_sec) && templateSeed.duration_sec >= 5) {
      setDurationSec(Math.min(1800, Math.round(templateSeed.duration_sec)));
    }
    if (templateSeed.voice) setVoice(templateSeed.voice);
    if (templateSeed.vocal_language) setVocalLanguage(templateSeed.vocal_language);
    setVoiceoverSafe(Boolean(templateSeed.voiceover_safe));
    onClearTemplateSeed?.();
  }, [templateSeed?.id]);

  // Clamp displayed BPM into project Style DNA range when active
  useEffect(() => {
    if (!styleDna?.enabled) return;
    const minB = Math.max(40, Math.min(240, styleDna.bpm_min));
    const maxB = Math.max(minB, Math.min(240, styleDna.bpm_max));
    setBpm((cur) => Math.max(minB, Math.min(maxB, cur)));
  }, [styleDna?.enabled, styleDna?.bpm_min, styleDna?.bpm_max]);

  const minSec = caps?.min_duration_sec ?? 5;
  const maxSec = caps?.max_duration_sec ?? 600;
  const fixedList = caps?.duration_mode === 'fixed_list' ? caps.allowed_durations_sec : null;
  const wordLimit = maxLyricWordsForDuration(durationSec);
  const wordCount = lyrics.trim() ? lyrics.trim().split(/\s+/).length : 0;
  const isCloud = provider?.kind === 'localiosound_cloud';
  const billingMode = caps?.billing_mode ?? 'byok_cloud';
  const estimatedCredits = billingMode === 'localiosound_credits' ? variants : null;
  const parsedCreditLimit = maxBatchCredits.trim() ? Number(maxBatchCredits) : null;
  const exceedsBatchLimit =
    estimatedCredits !== null &&
    parsedCreditLimit !== null &&
    Number.isFinite(parsedCreditLimit) &&
    parsedCreditLimit >= 0 &&
    estimatedCredits > parsedCreditLimit;
  const cloudLyricsMissing = isCloud && voice !== 'instrumental' && !lyrics.trim();
  const cloudPromptTooLong = isCloud && prompt.trim().length > 400;

  // Snap duration into the active provider's supported durations when switching providers.
  useEffect(() => {
    if (fixedList && fixedList.length > 0) {
      if (!fixedList.includes(durationSec)) {
        const nearest = fixedList.reduce((prev, cur) =>
          Math.abs(cur - durationSec) < Math.abs(prev - durationSec) ? cur : prev,
        );
        setDurationSec(nearest);
      }
    } else if (durationSec < minSec || durationSec > maxSec) {
      setDurationSec(Math.max(minSec, Math.min(maxSec, durationSec)));
    }
  }, [provider?.id, minSec, maxSec, fixedList?.join(',')]);

  const strategyHint = fixedList
    ? `${lang === 'cs' ? 'Pevná délka' : 'Fixed'}: ${fixedList.join('/')}s`
    : `${minSec}–${maxSec}s`;

  const submit = () => {
    if (!prompt.trim() || isGenerating || cloudLyricsMissing || cloudPromptTooLong || exceedsBatchLimit) return;
    const sectionsPrompt =
      sections.length > 0
        ? sections.map((s) => `${s.label} (${s.duration_sec}s)`).join(' -> ')
        : null;
    onGenerate({
      prompt: prompt.trim(),
      lyrics: voice !== 'instrumental' && lyrics.trim() ? lyrics.trim() : null,
      genre,
      mood,
      bpm,
      durationSec,
      voice,
      vocalLanguage,
      voiceoverSafe,
      variants,
      matrixMode,
      roleHint,
      sectionsPrompt,
      seamlessLoop,
      demoFallback,
    });
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
      e.preventDefault();
      submit();
    }
  };

  const runEnhance = async () => {
    if (!prompt.trim() || copilotBusy) return;
    const targetSessionId = sessionIdRef.current;
    const reqId = ++copilotReqIdRef.current;
    setCopilotBusy(true);
    try {
      await onEnhancePrompt({ prompt, genre, mood, bpm, duration_sec: durationSec });
    } finally {
      if (sessionIdRef.current === targetSessionId && copilotReqIdRef.current === reqId) {
        setCopilotBusy(false);
      }
    }
  };

  const runLyrics = async () => {
    if (!prompt.trim() || copilotBusy) return;
    const targetSessionId = sessionIdRef.current;
    const origLyrics = lyricsRef.current;
    const reqId = ++copilotReqIdRef.current;
    setCopilotBusy(true);
    try {
      const drafted = await onDraftLyrics({ prompt, duration_sec: durationSec, language: vocalLanguage });
      if (
        sessionIdRef.current === targetSessionId &&
        copilotReqIdRef.current === reqId &&
        lyricsRef.current === origLyrics
      ) {
        setLyrics(drafted);
      } else if (
        targetSessionId &&
        draftsBySessionRef.current[targetSessionId] &&
        draftsBySessionRef.current[targetSessionId].lyrics === origLyrics
      ) {
        draftsBySessionRef.current[targetSessionId].lyrics = drafted;
      }
    } finally {
      if (sessionIdRef.current === targetSessionId && copilotReqIdRef.current === reqId) {
        setCopilotBusy(false);
      }
    }
  };

  return (
    <div className="shrink-0 p-3 pt-2 bg-[#090A0D] border-t border-white/[0.07]">
      <div className="bg-[#111318] border border-white/[0.1] rounded-xl p-3 shadow-[0_8px_32px_rgba(0,0,0,0.45)]">
        {forkLabel && (
          <div className="mb-2 flex items-center justify-between px-2.5 py-1 rounded-md bg-amber-500/12 border border-amber-500/25 text-[11px] text-amber-300">
            <span>
              ↻ {lang === 'cs' ? 'Vytváříte variantu z' : 'Forking from'}: <b>{forkLabel}</b>
            </span>
            <button type="button" onClick={onClearFork} className="hover:text-white">
              ✕
            </button>
          </div>
        )}

        <textarea
          value={prompt}
          onChange={(e) => onPromptChange(e.target.value)}
          onKeyDown={handleKeyDown}
          rows={2}
          placeholder={t.promptPlaceholder}
          className="w-full bg-transparent text-[13.5px] text-white placeholder-[#687283] resize-none focus:outline-none"
        />

        {voice !== 'instrumental' && caps?.supports_lyrics !== false && (
          <div className="mt-2 p-2.5 rounded-lg bg-[#090A0D] border border-white/[0.07]">
            <div className="flex items-center justify-between mb-1.5">
              <div className="flex items-center gap-2">
                <span className="text-[11px] font-medium text-[#9AA3B2]">Lyrics</span>
                <select
                  value={vocalLanguage}
                  onChange={(e) => setVocalLanguage(e.target.value)}
                  className="bg-[#111318] border border-white/[0.08] rounded px-1.5 py-0.5 text-[11px] text-white"
                >
                  {(caps?.supported_vocal_languages?.length ? caps.supported_vocal_languages : ['en', 'cs']).map((l) => (
                    <option key={l} value={l}>
                      {l.toUpperCase()}
                    </option>
                  ))}
                </select>
                <span className={`text-[10.5px] font-mono ${wordCount > wordLimit ? 'text-rose-400' : 'text-[#687283]'}`}>
                  {wordCount} / {wordLimit} {lang === 'cs' ? 'slov' : 'words'}
                </span>
              </div>
              <button
                type="button"
                onClick={runLyrics}
                disabled={copilotBusy || !prompt.trim()}
                className="flex items-center gap-1 text-[11px] text-[#FF8A3D] hover:text-white disabled:opacity-40"
              >
                <Sparkles className="w-3 h-3" /> {t.draftLyrics}
              </button>
            </div>
            <textarea
              value={lyrics}
              onChange={(e) => setLyrics(e.target.value)}
              rows={3}
              placeholder="[Verse 1] / [Chorus] ..."
              className="w-full bg-transparent text-[12px] font-mono text-[#D1D6E0] placeholder-[#4F5868] resize-none focus:outline-none"
            />
          </div>
        )}

        {showSections && (
          <div className="mt-2 p-2.5 rounded-lg bg-[#090A0D] border border-white/[0.07] space-y-2">
            <div className="flex items-center justify-between flex-wrap gap-1.5">
              <span className="text-[11px] font-medium text-[#9AA3B2]">
                {lang === 'cs' ? 'Struktura skladby (Section Markers)' : 'Song Structure (Section Markers)'}
              </span>
              <div className="flex gap-1 flex-wrap">
                {SECTION_CHOICES.map((label) => (
                  <button
                    key={label}
                    type="button"
                    onClick={() => setSections((cur) => [...cur, { label, duration_sec: 10 }])}
                    className="px-1.5 py-0.5 rounded bg-white/[0.05] hover:bg-white/[0.1] text-[10.5px] text-[#C4CBD6]"
                  >
                    + {label}
                  </button>
                ))}
                {sections.length > 0 && (
                  <button
                    type="button"
                    onClick={() => setSections([])}
                    className="px-1.5 py-0.5 rounded bg-rose-500/15 text-[10.5px] text-rose-300"
                  >
                    {lang === 'cs' ? 'Vyčistit' : 'Clear'}
                  </button>
                )}
              </div>
            </div>
            {sections.length > 0 ? (
              <div className="flex items-center gap-1.5 flex-wrap">
                {sections.map((s, idx) => (
                  <span
                    key={`${s.label}-${idx}`}
                    className="flex items-center gap-1 px-2 py-0.5 rounded bg-[#111318] border border-white/[0.08] text-[11px] text-white"
                  >
                    <span>{s.label}</span>
                    <input
                      type="number"
                      min={3}
                      max={90}
                      value={s.duration_sec}
                      onChange={(e) =>
                        setSections((cur) =>
                          cur.map((it, i) =>
                            i === idx ? { ...it, duration_sec: Math.max(3, Math.min(90, Number(e.target.value) || 8)) } : it,
                          ),
                        )
                      }
                      className="w-9 bg-transparent text-center font-mono text-[#FF8A3D] focus:outline-none"
                    />
                    <span className="text-[10px] text-[#687283]">s</span>
                    <button
                      type="button"
                      onClick={() => setSections((cur) => cur.filter((_, i) => i !== idx))}
                      className="text-[#687283] hover:text-rose-300"
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
            ) : (
              <div className="text-[11px] text-[#687283]">
                {lang === 'cs' ? 'Přidejte bloky nad sebou (např. Intro → Build → Chorus → Outro).' : 'Add blocks in order (e.g. Intro → Build → Chorus → Outro).'}
              </div>
            )}
          </div>
        )}

        {/* Adaptive parameter pills */}
        <div className="mt-2.5 pt-2.5 border-t border-white/[0.06] flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-1.5 flex-wrap">
            {/* Duration presets + custom seconds */}
            <div className="flex items-center bg-[#090A0D] border border-white/[0.07] rounded-md p-0.5">
              {(fixedList && fixedList.length > 0
                ? fixedList
                : DURATION_PRESETS.filter((d) => d >= minSec && d <= maxSec)
              ).map((d) => {
                const disabledDur = !fixedList && (d < minSec || d > maxSec);
                return (
                  <button
                    key={d}
                    type="button"
                    disabled={disabledDur}
                    onClick={() => setDurationSec(d)}
                    className={`px-1.5 py-0.5 rounded text-[11px] font-mono transition disabled:opacity-30 ${
                      durationSec === d ? 'bg-[#FF5A36] text-white' : 'text-[#9AA3B2] hover:text-white'
                    }`}
                  >
                    {d >= 60 ? `${d / 60}m` : `${d}s`}
                  </button>
                );
              })}
              {!fixedList && (
                <input
                  type="number"
                  min={minSec}
                  max={maxSec}
                  value={durationSec}
                  onChange={(e) => setDurationSec(Math.max(minSec, Math.min(maxSec, Number(e.target.value) || minSec)))}
                  className="w-14 bg-transparent text-center text-[11px] font-mono text-white focus:outline-none"
                  title={`${minSec}–${maxSec}s`}
                />
              )}
            </div>

            {pinnedVideoDuration && (
              <button
                type="button"
                onClick={() => {
                  const raw = Math.ceil(pinnedVideoDuration);
                  if (fixedList && fixedList.length > 0) {
                    const snapped = fixedList.reduce((prev, cur) =>
                      Math.abs(cur - raw) < Math.abs(prev - raw) ? cur : prev,
                    );
                    setDurationSec(snapped);
                  } else {
                    setDurationSec(Math.max(minSec, Math.min(maxSec, raw)));
                  }
                }}
                className="px-2 py-1 rounded-md bg-white/[0.06] hover:bg-white/[0.1] text-[11px] text-white transition"
              >
                {t.matchVideo} ({Math.ceil(pinnedVideoDuration)}s)
              </button>
            )}

            <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.05] text-[#9AA3B2]">
              {strategyHint}
            </span>

            {caps?.supports_bpm !== false && (
              <label className="flex items-center gap-1 bg-[#090A0D] border border-white/[0.07] rounded-md px-2 py-1 text-[11px] font-mono text-[#9AA3B2]">
                BPM
                <input
                  type="number"
                  min={40}
                  max={240}
                  value={bpm}
                  onChange={(e) => setBpm(Math.max(40, Math.min(240, Number(e.target.value) || 110)))}
                  className="w-10 bg-transparent text-white text-right focus:outline-none"
                />
              </label>
            )}

            <select
              value={genre}
              onChange={(e) => setGenre(e.target.value)}
              className="bg-[#090A0D] border border-white/[0.07] rounded-md px-2 py-1 text-[11px] text-white focus:outline-none"
            >
              {LIBRARY_GENRES.map((g) => (
                <option key={g.id} value={g.id} className="bg-[#111318]">
                  {g.label[lang]}
                </option>
              ))}
            </select>

            <select
              value={mood}
              onChange={(e) => setMood(e.target.value)}
              className="bg-[#090A0D] border border-white/[0.07] rounded-md px-2 py-1 text-[11px] text-white focus:outline-none"
            >
              {MOODS.map((m) => (
                <option key={m} value={m} className="bg-[#111318]">
                  {m}
                </option>
              ))}
            </select>

            {caps?.supports_vocals !== false && (
              <select
                value={voice}
                onChange={(e) => setVoice(e.target.value)}
                className="bg-[#090A0D] border border-white/[0.07] rounded-md px-2 py-1 text-[11px] text-white focus:outline-none"
              >
                <option value="instrumental">{t.instrumental}</option>
                <option value="female">{t.female}</option>
                <option value="male">{t.male}</option>
                <option value="duet">{t.duet}</option>
                <option value="choir">{t.choir}</option>
              </select>
            )}

            <select
              value={roleHint}
              onChange={(e) => setRoleHint(e.target.value)}
              className="bg-[#090A0D] border border-white/[0.07] rounded-md px-2 py-1 text-[11px] text-white focus:outline-none"
              title="Motif Role"
            >
              {ROLE_OPTIONS.map((r) => (
                <option key={r.id} value={r.id} className="bg-[#111318]">
                  {lang === 'cs' ? r.cs : r.en}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={() => setShowSections((v) => !v)}
              className={`flex items-center gap-1 px-2 py-1 rounded-md border text-[11px] transition ${
                showSections || sections.length > 0
                  ? 'bg-[#FF5A36]/15 border-[#FF5A36]/40 text-[#FF8A3D]'
                  : 'bg-[#090A0D] border-white/[0.07] text-[#9AA3B2] hover:text-white'
              }`}
              title="Song Structure"
            >
              <Layers className="w-3 h-3" /> {sections.length > 0 ? sections.length : 'Str.'}
            </button>

            <label className="flex items-center gap-1 text-[11px] text-[#9AA3B2] px-1 cursor-pointer" title="Seamless Loop">
              <input
                type="checkbox"
                checked={seamlessLoop}
                onChange={(e) => setSeamlessLoop(e.target.checked)}
                className="accent-[#FF5A36]"
              />
              <Repeat className="w-3 h-3" /> Loop
            </label>

            <label className="flex items-center gap-1.5 text-[11px] text-[#9AA3B2] px-1.5 cursor-pointer">
              <input
                type="checkbox"
                checked={voiceoverSafe}
                onChange={(e) => setVoiceoverSafe(e.target.checked)}
                className="accent-[#FF5A36]"
              />
              {t.voiceoverSafe}
            </label>

            <select
              value={variants}
              onChange={(e) => setVariants(Number(e.target.value))}
              className="bg-[#090A0D] border border-white/[0.07] rounded-md px-1.5 py-1 text-[11px] font-mono text-white focus:outline-none"
              title={t.variants}
            >
              {[1, 2, 3, 4].slice(0, caps?.max_batch_size ?? 4).map((n) => (
                <option key={n} value={n}>
                  ×{n}
                </option>
              ))}
            </select>

            {variants > 1 && (
              <select
                value={matrixMode}
                onChange={(e) => setMatrixMode(e.target.value as 'seed' | 'energy')}
                className="bg-[#090A0D] border border-white/[0.07] rounded-md px-1.5 py-1 text-[11px] text-[#FF8A3D] focus:outline-none"
                title="Matrix Mode"
              >
                <option value="seed">Seed Matrix</option>
                <option value="energy">Energy Matrix (1–5)</option>
              </select>
            )}
          </div>

          <div className="flex items-center gap-2 ml-auto flex-wrap">
            {/* Honest cost / unit estimate */}
            <span
              className={`text-[10.5px] font-mono px-2 py-0.5 rounded border ${
                billingMode === 'local_free'
                  ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-300'
                  : billingMode === 'localiosound_credits'
                    ? exceedsBatchLimit
                      ? 'bg-rose-500/15 border-rose-500/40 text-rose-300'
                      : 'bg-sky-500/12 border-sky-500/30 text-sky-300'
                    : 'bg-amber-500/10 border-amber-500/30 text-amber-300'
              }`}
              title={
                billingMode === 'local_free'
                  ? (lang === 'cs' ? 'Lokální běh bez účtování kreditů' : 'Local runtime — no credits charged')
                  : billingMode === 'localiosound_credits'
                    ? (lang === 'cs' ? 'Odhad kreditů LocalioSound (1 kredit / varianta)' : 'LocalioSound credit estimate (1 credit / variant)')
                    : (lang === 'cs' ? 'Externí poskytovatel — cena závisí na vašem účtu, není odhadována' : 'External BYOK provider — price unknown, billed by provider')
              }
            >
              {billingMode === 'local_free'
                ? (lang === 'cs' ? '0 kreditů · lokální' : '0 credits · local')
                : billingMode === 'localiosound_credits'
                  ? `≈ ${estimatedCredits} ${lang === 'cs' ? 'kr.' : 'cr.'}`
                  : (lang === 'cs' ? 'cena neznámá (BYOK)' : 'price unknown (BYOK)')}
            </span>
            {billingMode === 'localiosound_credits' && (
              <label className="flex items-center gap-1 text-[10.5px] text-[#9AA3B2]">
                <span>{lang === 'cs' ? 'Limit:' : 'Cap:'}</span>
                <input
                  type="number"
                  min={0}
                  max={100}
                  value={maxBatchCredits}
                  onChange={(e) => {
                    const val = e.target.value;
                    setMaxBatchCredits(val);
                    try {
                      if (val.trim()) localStorage.setItem('ls_max_batch_credits', val.trim());
                      else localStorage.removeItem('ls_max_batch_credits');
                    } catch {
                      // ignore storage errors
                    }
                  }}
                  placeholder="∞"
                  className="w-12 bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-0.5 text-[10.5px] font-mono text-white"
                />
              </label>
            )}
            {revisionOfTrackId && (
              <span className="flex items-center gap-1 text-[10.5px] font-medium px-2 py-0.5 rounded bg-amber-500/15 border border-amber-500/35 text-amber-300">
                {lang === 'cs' ? `Revize: ${revisionLabel || revisionOfTrackId.slice(0, 10)}` : `Revision: ${revisionLabel || revisionOfTrackId.slice(0, 10)}`}
                {onClearRevision && (
                  <button type="button" onClick={onClearRevision} className="hover:text-white ml-0.5">×</button>
                )}
              </span>
            )}
            {isCloud && prompt.trim().length > 320 && (
              <span className={`text-[10.5px] font-mono ${cloudPromptTooLong ? 'text-rose-400' : 'text-amber-300'}`}>
                {prompt.trim().length}/400
              </span>
            )}
            {cloudLyricsMissing && (
              <span className="text-[10.5px] text-rose-400">
                {lang === 'cs' ? 'Přidejte anglický text' : 'Add English lyrics'}
              </span>
            )}
            {provider?.kind === 'local_acestep' && (
              <label className="flex items-center gap-1 text-[10.5px] text-amber-300 cursor-pointer" title="Local procedural synth fallback when server is offline (cannot be submitted to public library)">
                <input
                  type="checkbox"
                  checked={demoFallback}
                  onChange={(e) => setDemoFallback(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                {lang === 'cs' ? 'Offline Demo Synth' : 'Offline Demo Synth'}
              </label>
            )}

            {onOpenTemplates && (
              <button
                type="button"
                onClick={onOpenTemplates}
                className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] text-[12px] text-[#C4CBD6] hover:text-white transition"
                title={lang === 'cs' ? 'Knihovna šablon & porovnání textu' : 'Template library & stanza diff'}
              >
                {lang === 'cs' ? 'Šablony' : 'Templates'}
              </button>
            )}

            <button
              type="button"
              onClick={runEnhance}
              disabled={copilotBusy || !prompt.trim()}
              className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] text-[12px] text-[#FF8A3D] disabled:opacity-40 transition"
              title={t.enhancePrompt}
            >
              <Wand2 className="w-3.5 h-3.5" /> {t.copilot}
            </button>

            <button
              type="button"
              onClick={submit}
              disabled={isGenerating || !prompt.trim() || cloudLyricsMissing || cloudPromptTooLong || exceedsBatchLimit}
              className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] hover:opacity-95 disabled:opacity-40 text-[12.5px] font-semibold text-white transition"
            >
              {isGenerating ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Send className="w-3.5 h-3.5" />}
              {isGenerating ? t.generating : `${t.generate}${variants > 1 ? ` (×${variants})` : ''}`}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
