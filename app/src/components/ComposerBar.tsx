import React, { useEffect, useRef, useState } from 'react';
import {
  ChevronDown,
  Layers,
  Loader2,
  Repeat,
  Send,
  SlidersHorizontal,
  Sparkles,
  Wand2,
} from 'lucide-react';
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

function fmtPresetLabel(sec: number): string {
  if (sec < 60) return `${sec}s`;
  if (sec % 60 === 0) return `${sec / 60}m`;
  return `${(sec / 60).toFixed(1)}m`;
}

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
  const cs = lang === 'cs';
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
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [durationOpen, setDurationOpen] = useState(false);
  const [copilotBusy, setCopilotBusy] = useState(false);
  const [maxBatchCredits, setMaxBatchCredits] = useState<string>(() => {
    try {
      return localStorage.getItem('ls_max_batch_credits') ?? '';
    } catch {
      return '';
    }
  });

  const durationRef = useRef<HTMLDivElement | null>(null);
  const draftsBySessionRef = useRef<Record<string, ComposerDraft>>({});
  const prevSessionRef = useRef<string | null>(sessionId);
  const sessionIdRef = useRef<string | null>(sessionId);
  sessionIdRef.current = sessionId;
  const lyricsRef = useRef(lyrics);
  lyricsRef.current = lyrics;
  const copilotReqIdRef = useRef(0);

  useEffect(() => {
    if (!durationOpen) return;
    const onOutside = (e: MouseEvent) => {
      if (!durationRef.current?.contains(e.target as Node)) setDurationOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setDurationOpen(false);
    };
    window.addEventListener('mousedown', onOutside);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onOutside);
      window.removeEventListener('keydown', onKey);
    };
  }, [durationOpen]);

  // Keep full composer form state isolated per session.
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

  const activeAdvancedCount =
    (seamlessLoop ? 1 : 0) +
    (sections.length > 0 ? 1 : 0) +
    (roleHint !== 'main' ? 1 : 0) +
    (variants > 1 ? 1 : 0) +
    (demoFallback ? 1 : 0);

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

  const presetList =
    fixedList && fixedList.length > 0
      ? fixedList
      : DURATION_PRESETS.filter((d) => d >= minSec && d <= maxSec);

  return (
    <div className="shrink-0 p-3 pt-2 bg-[#090A0D] border-t border-white/[0.07]">
      <div className="bg-[#111318] border border-white/[0.1] rounded-xl p-3 shadow-[0_8px_32px_rgba(0,0,0,0.45)] space-y-2.5">
        {/* Contextual Fork / Revision banners */}
        {(forkLabel || revisionOfTrackId) && (
          <div className="flex items-center gap-2 flex-wrap">
            {forkLabel && (
              <div className="flex-1 flex items-center justify-between px-2.5 py-1 rounded-md bg-amber-500/12 border border-amber-500/25 text-[11px] text-amber-300">
                <span>
                  ↻ {cs ? 'Vytváříte variantu z' : 'Forking from'}: <b>{forkLabel}</b>
                </span>
                <button type="button" onClick={onClearFork} className="hover:text-white ml-2">
                  ✕
                </button>
              </div>
            )}
            {revisionOfTrackId && (
              <span className="flex items-center gap-1.5 text-[11px] font-medium px-2.5 py-1 rounded-md bg-amber-500/15 border border-amber-500/35 text-amber-300">
                {cs
                  ? `Revize: ${revisionLabel || revisionOfTrackId.slice(0, 10)}`
                  : `Revision: ${revisionLabel || revisionOfTrackId.slice(0, 10)}`}
                {onClearRevision && (
                  <button type="button" onClick={onClearRevision} className="hover:text-white">
                    ×
                  </button>
                )}
              </span>
            )}
          </div>
        )}

        {/* Row 1: Calm Prompt Input */}
        <textarea
          value={prompt}
          onChange={(e) => onPromptChange(e.target.value)}
          onKeyDown={handleKeyDown}
          rows={2}
          placeholder={t.promptPlaceholder}
          className="w-full bg-transparent text-[13.5px] text-white placeholder-[#687283] resize-none focus:outline-none leading-relaxed"
        />

        {/* Optional Lyrics Drawer (only when Vocals selected) */}
        {voice !== 'instrumental' && caps?.supports_lyrics !== false && (
          <div className="p-2.5 rounded-lg bg-[#090A0D] border border-white/[0.07]">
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
                <span className={`text-[11px] font-mono ${wordCount > wordLimit ? 'text-rose-400' : 'text-[#687283]'}`}>
                  {wordCount} / {wordLimit} {cs ? 'slov' : 'words'}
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

        {/* Progressive-Disclosure Advanced Options Panel */}
        {optionsOpen && (
          <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.08] space-y-2.5 text-[11.5px]">
            <div className="flex items-center gap-2 flex-wrap">
              {caps?.supports_bpm !== false && (
                <label className="flex items-center gap-1.5 bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1 font-mono text-[#9AA3B2]">
                  BPM
                  <input
                    type="number"
                    min={40}
                    max={240}
                    value={bpm}
                    onChange={(e) => setBpm(Math.max(40, Math.min(240, Number(e.target.value) || 110)))}
                    className="w-11 bg-transparent text-white text-right focus:outline-none"
                  />
                </label>
              )}

              <select
                value={roleHint}
                onChange={(e) => setRoleHint(e.target.value)}
                className="bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1 text-white focus:outline-none"
                title={cs ? 'Role motivu' : 'Motif Role'}
              >
                {ROLE_OPTIONS.map((r) => (
                  <option key={r.id} value={r.id} className="bg-[#111318]">
                    {cs ? `Role: ${r.cs}` : `Role: ${r.en}`}
                  </option>
                ))}
              </select>

              <button
                type="button"
                onClick={() => setShowSections((v) => !v)}
                className={`flex items-center gap-1 px-2 py-1 rounded-md border transition ${
                  showSections || sections.length > 0
                    ? 'bg-[#FF5A36]/15 border-[#FF5A36]/40 text-[#FF8A3D]'
                    : 'bg-[#111318] border-white/[0.08] text-[#9AA3B2] hover:text-white'
                }`}
              >
                <Layers className="w-3 h-3" />
                <span>{cs ? 'Struktura' : 'Structure'}{sections.length > 0 ? ` (${sections.length})` : ''}</span>
              </button>

              <label className="flex items-center gap-1.5 text-[#C4CBD6] px-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={seamlessLoop}
                  onChange={(e) => setSeamlessLoop(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                <Repeat className="w-3 h-3 text-[#9AA3B2]" />
                <span>{cs ? 'Plynulá smyčka' : 'Seamless Loop'}</span>
              </label>

              <label className="flex items-center gap-1.5 text-[#C4CBD6] px-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={voiceoverSafe}
                  onChange={(e) => setVoiceoverSafe(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                <span>{t.voiceoverSafe}</span>
              </label>

              <div className="flex items-center gap-1.5 ml-auto">
                <label className="flex items-center gap-1 text-[#9AA3B2]">
                  <span>{cs ? 'Varianty:' : 'Variants:'}</span>
                  <select
                    value={variants}
                    onChange={(e) => setVariants(Number(e.target.value))}
                    className="bg-[#111318] border border-white/[0.08] rounded-md px-1.5 py-1 font-mono text-white focus:outline-none"
                  >
                    {[1, 2, 3, 4].slice(0, caps?.max_batch_size ?? 4).map((n) => (
                      <option key={n} value={n}>
                        ×{n}
                      </option>
                    ))}
                  </select>
                </label>

                {variants > 1 && (
                  <select
                    value={matrixMode}
                    onChange={(e) => setMatrixMode(e.target.value as 'seed' | 'energy')}
                    className="bg-[#111318] border border-white/[0.08] rounded-md px-1.5 py-1 text-[#FF8A3D] focus:outline-none"
                  >
                    <option value="seed">{cs ? 'Matice seedů' : 'Seed Matrix'}</option>
                    <option value="energy">{cs ? 'Matice energie (1–5)' : 'Energy Matrix (1–5)'}</option>
                  </select>
                )}
              </div>
            </div>

            {showSections && (
              <div className="pt-2 border-t border-white/[0.06] space-y-2">
                <div className="flex items-center justify-between flex-wrap gap-1.5">
                  <span className="text-[11px] text-[#9AA3B2]">
                    {cs ? 'Sekce skladby (Intro → Chorus → Outro)' : 'Song sections (Intro → Chorus → Outro)'}
                  </span>
                  <div className="flex gap-1 flex-wrap">
                    {SECTION_CHOICES.map((label) => (
                      <button
                        key={label}
                        type="button"
                        onClick={() => setSections((cur) => [...cur, { label, duration_sec: 10 }])}
                        className="px-1.5 py-0.5 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[10.5px] text-[#C4CBD6]"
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
                        {cs ? 'Vyčistit' : 'Clear'}
                      </button>
                    )}
                  </div>
                </div>
                {sections.length > 0 && (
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
                )}
              </div>
            )}

            <div className="pt-2 border-t border-white/[0.06] flex items-center justify-between gap-2 flex-wrap">
              <div className="flex items-center gap-3 flex-wrap">
                {billingMode === 'localiosound_credits' && (
                  <label className="flex items-center gap-1.5 text-[#9AA3B2]">
                    <span>{cs ? 'Limit kreditů / dávka:' : 'Credit cap / batch:'}</span>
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
                          /* ignore */
                        }
                      }}
                      placeholder="∞"
                      className="w-12 bg-[#111318] border border-white/[0.08] rounded px-1.5 py-0.5 font-mono text-white"
                    />
                  </label>
                )}
                {provider?.kind === 'local_acestep' && (
                  <label
                    className="flex items-center gap-1.5 text-amber-300 cursor-pointer"
                    title="Local procedural synth fallback when server is offline (cannot be submitted to public library)"
                  >
                    <input
                      type="checkbox"
                      checked={demoFallback}
                      onChange={(e) => setDemoFallback(e.target.checked)}
                      className="accent-[#FF5A36]"
                    />
                    <span>Offline Demo Synth</span>
                  </label>
                )}
              </div>
              {onOpenTemplates && (
                <button
                  type="button"
                  onClick={onOpenTemplates}
                  className="text-[11.5px] font-medium text-[#FF8A3D] hover:text-white transition"
                >
                  {cs ? 'Knihovna šablon →' : 'Prompt Templates →'}
                </button>
              )}
            </div>
          </div>
        )}

        {/* Row 2: Clean Core Controls + Primary Generate CTA */}
        <div className="pt-2 border-t border-white/[0.06] flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-1.5 flex-wrap">
            {/* Compact Duration Pill + Popover */}
            <div className="relative" ref={durationRef}>
              <button
                type="button"
                onClick={() => setDurationOpen((v) => !v)}
                className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#090A0D] border border-[#FF5A36]/40 text-[12px] font-mono font-medium text-white hover:border-[#FF5A36] transition"
                title={fixedList ? `${fixedList.join('/')}s` : `${minSec}–${maxSec}s`}
              >
                <span>{fmtPresetLabel(durationSec)}</span>
                <ChevronDown className="w-3 h-3 text-[#9AA3B2]" />
              </button>

              {durationOpen && (
                <div className="absolute left-0 bottom-10 w-64 rounded-xl bg-[#111318] border border-white/[0.14] shadow-2xl p-3 z-40 space-y-2.5">
                  <div className="flex items-center justify-between text-[11px] text-[#9AA3B2]">
                    <span>{cs ? 'Délka skladby' : 'Track length'}</span>
                    <span className="font-mono text-[#687283]">
                      {fixedList ? `${fixedList.join('/')}s` : `${minSec}–${maxSec}s`}
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-1">
                    {presetList.map((d) => (
                      <button
                        key={d}
                        type="button"
                        onClick={() => {
                          setDurationSec(d);
                          setDurationOpen(false);
                        }}
                        className={`px-2 py-1 rounded-md text-[11.5px] font-mono transition ${
                          durationSec === d
                            ? 'bg-[#FF5A36] text-white'
                            : 'bg-white/[0.05] text-[#C4CBD6] hover:bg-white/[0.1]'
                        }`}
                      >
                        {fmtPresetLabel(d)}
                      </button>
                    ))}
                  </div>
                  {!fixedList && (
                    <label className="flex items-center justify-between gap-2 pt-2 border-t border-white/[0.07] text-[11.5px] text-[#9AA3B2]">
                      <span>{cs ? 'Vlastní (s):' : 'Custom (s):'}</span>
                      <input
                        type="number"
                        min={minSec}
                        max={maxSec}
                        value={durationSec}
                        onChange={(e) =>
                          setDurationSec(Math.max(minSec, Math.min(maxSec, Number(e.target.value) || minSec)))
                        }
                        className="w-20 bg-[#090A0D] border border-white/[0.1] rounded-md px-2 py-1 text-right font-mono text-white focus:outline-none focus:border-[#FF5A36]"
                      />
                    </label>
                  )}
                </div>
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
                className="px-2 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] text-[11.5px] text-[#D1D6E0] hover:text-white transition"
              >
                {t.matchVideo} ({Math.ceil(pinnedVideoDuration)}s)
              </button>
            )}

            {caps?.supports_vocals !== false && (
              <select
                value={voice}
                onChange={(e) => setVoice(e.target.value)}
                className="bg-[#090A0D] border border-white/[0.08] rounded-lg px-2.5 py-1.5 text-[12px] text-white focus:outline-none hover:border-white/[0.18]"
              >
                <option value="instrumental">{t.instrumental}</option>
                <option value="female">{t.female}</option>
                <option value="male">{t.male}</option>
                <option value="duet">{t.duet}</option>
                <option value="choir">{t.choir}</option>
              </select>
            )}

            <select
              value={genre}
              onChange={(e) => setGenre(e.target.value)}
              className="bg-[#090A0D] border border-white/[0.08] rounded-lg px-2.5 py-1.5 text-[12px] text-white focus:outline-none hover:border-white/[0.18]"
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
              className="bg-[#090A0D] border border-white/[0.08] rounded-lg px-2.5 py-1.5 text-[12px] text-[#D1D6E0] focus:outline-none hover:border-white/[0.18]"
            >
              {MOODS.map((m) => (
                <option key={m} value={m} className="bg-[#111318]">
                  {m}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={() => setOptionsOpen((v) => !v)}
              className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border text-[12px] transition ${
                optionsOpen || activeAdvancedCount > 0
                  ? 'bg-[#FF5A36]/12 border-[#FF5A36]/35 text-[#FF8A3D]'
                  : 'bg-[#090A0D] border-white/[0.08] text-[#9AA3B2] hover:text-white hover:border-white/[0.18]'
              }`}
            >
              <SlidersHorizontal className="w-3.5 h-3.5" />
              <span>{cs ? 'Možnosti' : 'Options'}</span>
              {activeAdvancedCount > 0 && (
                <span className="text-[10.5px] font-mono px-1.5 rounded-full bg-[#FF5A36]/25 text-[#FF8A3D]">
                  {activeAdvancedCount}
                </span>
              )}
              <ChevronDown className={`w-3 h-3 transition-transform ${optionsOpen ? 'rotate-180' : ''}`} />
            </button>
          </div>

          <div className="flex items-center gap-2 ml-auto flex-wrap">
            {isCloud && prompt.trim().length > 320 && (
              <span className={`text-[11px] font-mono ${cloudPromptTooLong ? 'text-rose-400' : 'text-amber-300'}`}>
                {prompt.trim().length}/400
              </span>
            )}
            {cloudLyricsMissing && (
              <span className="text-[11px] text-rose-400">
                {cs ? 'Přidejte anglický text' : 'Add English lyrics'}
              </span>
            )}

            <span
              className={`text-[11px] font-mono px-2 py-1 rounded-md border ${
                billingMode === 'local_free'
                  ? 'bg-emerald-500/10 border-emerald-500/25 text-emerald-300'
                  : billingMode === 'localiosound_credits'
                    ? exceedsBatchLimit
                      ? 'bg-rose-500/15 border-rose-500/40 text-rose-300'
                      : 'bg-sky-500/12 border-sky-500/30 text-sky-300'
                    : 'bg-amber-500/10 border-amber-500/25 text-amber-300'
              }`}
            >
              {billingMode === 'local_free'
                ? cs
                  ? '0 kreditů · lokální'
                  : '0 credits · local'
                : billingMode === 'localiosound_credits'
                  ? `≈ ${estimatedCredits} ${cs ? 'kr.' : 'cr.'}`
                  : 'BYOK'}
            </span>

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
              className="flex items-center gap-1.5 px-4 py-1.5 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] hover:opacity-95 disabled:opacity-40 text-[12.5px] font-semibold text-white transition"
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
