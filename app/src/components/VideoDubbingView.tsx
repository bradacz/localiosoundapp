import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Film,
  Loader2,
  Mic,
  Play,
  RefreshCw,
  Sparkles,
  Upload,
} from 'lucide-react';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { voiceApi } from '../lib/voiceApi';
import { useSpeechProjectSetup } from './SpeechProjectSetup';
import type { PreparedVoiceSample, SpeechProjectDetail, SpeechSegmentRecord, VoiceProfileRecord } from '../types';
import type { Lang } from '../i18n/strings';

interface VideoDubbingViewProps {
  lang: Lang;
  projectDetail: SpeechProjectDetail | null;
  profiles: VoiceProfileRecord[];
  activeEngineId: string | null;
  inspectorOpen: boolean;
  onCreateDubProject: (title: string, videoPath: string, source: string, target: string) => Promise<SpeechProjectDetail | null>;
  onRefreshProject: (projectId?: string) => Promise<void>;
  onRefreshProfiles: () => Promise<void>;
  onPlayAudioUrl: (url: string, label: string) => void;
  onToast: (msg: string) => void;
}

function fmtTc(sec: number | null): string {
  const v = Math.max(0, sec ?? 0);
  const m = Math.floor(v / 60);
  const r = (v % 60).toFixed(1).padStart(4, '0');
  return `${String(m).padStart(2, '0')}:${r}`;
}

export const VideoDubbingView: React.FC<VideoDubbingViewProps> = ({
  lang,
  projectDetail,
  profiles,
  activeEngineId,
  inspectorOpen,
  onCreateDubProject,
  onRefreshProject,
  onRefreshProfiles,
  onPlayAudioUrl,
  onToast,
}) => {
  const cs = lang === 'cs';
  const setup = useSpeechProjectSetup(cs, projectDetail);
  const [step, setStep] = useState<1 | 2 | 3 | 4>(1);
  const [listenMode, setListenMode] = useState<'original' | 'dub' | 'mix'>('mix');
  const [selectedCueId, setSelectedCueId] = useState<string | null>(null);
  const [filterTiming, setFilterTiming] = useState<'all' | 'overflow'>('all');
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [dubGainDb, setDubGainDb] = useState(0);
  const [meDuckDb, setMeDuckDb] = useState(-6);
  const [previewAudioUrl, setPreviewAudioUrl] = useState<string | null>(null);
  const [previewModeRendered, setPreviewModeRendered] = useState<'dub' | 'mix' | null>(null);
  const [pendingClone, setPendingClone] = useState<{
    cue: SpeechSegmentRecord;
    sample: PreparedVoiceSample;
    name: string;
    consent: boolean;
  } | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const dubAudioRef = useRef<HTMLAudioElement | null>(null);

  const project = projectDetail?.project ?? null;
  const cues = projectDetail?.segments ?? [];

  useEffect(() => {
    setPreviewAudioUrl(null);
    setPreviewModeRendered(null);
  }, [project?.id, project?.updated_at, dubGainDb, meDuckDb]);

  useEffect(() => {
    if (!project) {
      setStep(1);
    } else if (!project.source_me_path) {
      setStep(1);
    } else if (cues.length === 0) {
      setStep(2);
    } else if (cues.every((c) => c.audio_path)) {
      setStep(4);
    } else {
      setStep(3);
    }
  }, [project?.id, project?.source_me_path, cues.length]);

  useEffect(() => {
    if (cues.length > 0 && !cues.some((c) => c.id === selectedCueId)) {
      setSelectedCueId(cues[0].id);
    }
  }, [cues, selectedCueId]);

  // Keyboard shortcuts 1 / 2 / 3 for Original / Dub / Mix
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (document.activeElement?.tagName || '').toUpperCase();
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.key === '1') setListenMode('original');
      if (e.key === '2') setListenMode('dub');
      if (e.key === '3') setListenMode('mix');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const cueRatio = (c: SpeechSegmentRecord) => {
    const slot = (c.source_end_sec ?? 0) - (c.source_start_sec ?? 0);
    if (slot <= 0.1 || !c.audio_duration_sec) return { pct: 100, overflow: false };
    const ratio = c.audio_duration_sec / slot;
    return { pct: Math.round(ratio * 100), overflow: ratio > 1.15 };
  };

  const overflowCount = useMemo(() => cues.filter((c) => cueRatio(c).overflow).length, [cues]);
  const visibleCues = useMemo(
    () => (filterTiming === 'overflow' ? cues.filter((c) => cueRatio(c).overflow) : cues),
    [cues, filterTiming],
  );
  const selectedCue = cues.find((c) => c.id === selectedCueId) ?? visibleCues[0] ?? null;

  const handlePickVideo = async () => {
    try {
      const picked = await desktopApi.pickLocalVideo();
      if (!picked) return;
      const stem = picked.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, '') || 'Video Dub';
      const created = await onCreateDubProject(stem, picked, setup.source, setup.target);
      if (created) {
        onToast(cs ? 'Video připojeno — pokračujte Krokem 1 (Oddělit M&E).' : 'Video attached — run Step 1 to separate M&E.');
      }
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    }
  };

  const separationWarning = cs
    ? 'Hlas se nepodařilo oddělit. Přepis použije původní zvuk a v podkresu může zůstat dialog.'
    : 'Vocals could not be isolated. Transcription uses the original mix and dialogue may remain in the background.';

  const handlePrepareMe = async () => {
    if (!project?.source_video_path) return;
    setBusyAction('prepare');
    try {
      const res = await voiceApi.prepareVideoDub(project.id, project.source_video_path);
      await onRefreshProject();
      setStep(2);
      onToast(
        !res.vocals_isolated ? separationWarning : cs
          ? `Audio odděleno (${res.engine} · ${res.duration_sec}s) — původní hudba a ruchy zachovány.`
          : `M&E separated (${res.engine} · ${res.duration_sec}s) — background music & effects preserved.`,
      );
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleTranscribe = async () => {
    if (!project || !(await setup.confirmReplacement())) return;
    setBusyAction('transcribe');
    try {
      const detail = await voiceApi.transcribeVideoDub(project.id, null, setup.replaceVersion);
      await onRefreshProject();
      setStep(3);
      onToast(
        cs
          ? `Přepsáno ${detail.segments.length} replik s časováním.`
          : `Transcribed ${detail.segments.length} timed dialogue cues.`,
      );
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleGenerateAllCues = async () => {
    if (!project || cues.length === 0) return;
    setBusyAction('gen_all');
    try {
      for (const c of cues) {
        await voiceApi.generateSegment(c.id, activeEngineId);
        await onRefreshProject();
      }
      setStep(4);
      onToast(cs ? 'Všechny repliky vygenerovány.' : 'All dub cues synthesized.');
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleShortenCue = async (cue: SpeechSegmentRecord) => {
    setBusyAction(cue.id);
    try {
      await voiceApi.fitDubCueIsochronyLlm(cue.id);
      await onRefreshProject();
      await voiceApi.generateSegment(cue.id, activeEngineId);
      await onRefreshProject();
      onToast(cs ? 'Replika zkrácena přes LLM a znovu vygenerována.' : 'Cue shortened with AI and regenerated.');
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleRenderSyncPreview = async (mode: 'dub' | 'mix') => {
    if (!project) return;
    setBusyAction('preview');
    try {
      const wavPath = await voiceApi.renderDubPreviewAudio(project.id, mode === 'mix', dubGainDb, meDuckDb);
      const url = mediaUrlFromPath(wavPath);
      setPreviewAudioUrl(url);
      setPreviewModeRendered(mode);
      setListenMode(mode);
      onToast(
        mode === 'mix'
          ? cs
            ? 'Synchronizovaný náhled Dub + M&E připraven.'
            : 'Synced Dub + M&E preview ready.'
          : cs
            ? 'Synchronizovaný náhled Dub Only připraven.'
            : 'Synced Dub Only preview ready.',
      );
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleExtractSpeakerClone = async (cue: SpeechSegmentRecord) => {
    if (!project) return;
    setBusyAction('clone');
    try {
      const start = Math.max(0, cue.source_start_sec ?? 0);
      const sample = await voiceApi.extractSpeakerCloneFromDub(project.id, start, 12);
      setPendingClone({
        cue,
        sample,
        name: `${cue.speaker_label} (${project.title})`,
        consent: false,
      });
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleConfirmSaveClone = async () => {
    if (!pendingClone || !project) return;
    if (!pendingClone.consent) {
      onToast(cs ? 'Potvrďte souhlas vlastníka hlasu.' : 'Confirm voice owner consent first.');
      return;
    }
    setBusyAction('clone');
    try {
      const saved = await voiceApi.saveProfile({
        name: pendingClone.name.trim() || `${pendingClone.cue.speaker_label} Clone`,
        language: project.target_language || 'en',
        kind: 'zero_shot_clone',
        color: '#14B8A6',
        prepared_ref_wav_path: pendingClone.sample.wav_path,
        sample_duration_sec: pendingClone.sample.qa.duration_sec,
        consent_confirmed: true,
        consent_note: 'Explicitly confirmed by user after extracting speaker sample from local video',
        qa_json: JSON.stringify(pendingClone.sample.qa),
        peaks_hex: pendingClone.sample.peaks_hex,
        notes: `Extracted speaker sample from ${project.title}`,
      });
      await voiceApi.updateSegment({ id: pendingClone.cue.id, voice_profile_id: saved.id });
      await onRefreshProfiles();
      await onRefreshProject();
      setPendingClone(null);
      onToast(cs ? `Hlas „${saved.name}“ uložen a přiřazen.` : `Saved and assigned "${saved.name}".`);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleRenderMp4 = async () => {
    if (!project) return;
    setBusyAction('render');
    try {
      const res = await voiceApi.renderVideoDubMp4(project.id, dubGainDb, meDuckDb);
      onToast(
        cs
          ? `Dabované MP4 uloženo (${res.cue_count} replik, ${res.duration_sec}s).`
          : `Dubbed MP4 rendered (${res.cue_count} cues, ${res.duration_sec}s).`,
      );
      void desktopApi.revealInFinder(res.output_path);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyAction(null);
    }
  };

  // Empty Onboarding State
  if (!project || !project.source_video_path) {
    return (
      <div className="flex-1 flex items-center justify-center p-8 bg-[#090A0D]">
        <div className="max-w-lg w-full rounded-2xl bg-[#111318] border border-white/[0.08] p-7 text-center space-y-4">
          <div className="w-12 h-12 rounded-2xl bg-teal-500/15 border border-teal-500/30 text-teal-400 flex items-center justify-center mx-auto">
            <Film className="w-6 h-6" />
          </div>
          <div>
            <h2 className="text-[17px] font-semibold text-white font-display">
              Video Dubbing Studio
            </h2>
            <p className="text-[12.5px] text-[#9AA3B2] mt-1 leading-relaxed">
              {cs
                ? 'Vyberte jazyk dialogu ve videu a jazyk dabingu. Oddělení hlasu od hudby a ruchů vyžaduje Demucs.'
                : 'Choose the dialogue and dubbing languages. Separating speech from music and effects requires Demucs.'}
            </p>
          </div>
          {setup.languageFields}
          <button
            type="button"
            onClick={handlePickVideo}
            className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 text-[12.5px] font-semibold text-white transition"
          >
            <Upload className="w-4 h-4" />
            <span>{cs ? 'Vybrat video (MP4 / MOV / MKV)' : 'Pick Video (MP4 / MOV / MKV)'}</span>
          </button>
        </div>
      </div>
    );
  }

  const videoUrl = mediaUrlFromPath(project.source_video_path);

  return (
    <div className="flex-1 flex min-h-0 overflow-hidden bg-[#090A0D]">
      {setup.replacementDialog}
      <div className="flex-1 flex flex-col min-w-0 min-h-0">
        {project.source_vocals_path?.endsWith('source_audio_48k.wav') && (
          <p role="status" className="text-amber-300 text-xs px-5 py-2">{separationWarning}</p>
        )}
        {/* 4-Step Guided Stepper */}
        <div className="shrink-0 px-5 py-2.5 border-b border-white/[0.06] flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-1.5 flex-wrap">
            {(
              [
                [1, cs ? '1. Oddělit M&E' : '1. Prepare M&E'],
                [2, cs ? '2. Přepis & Postavy' : '2. Script & Cast'],
                [3, cs ? '3. Generovat & Sync' : '3. Generate & Sync'],
                [4, cs ? '4. Mix & Export MP4' : '4. Mix & Export MP4'],
              ] as const
            ).map(([n, label]) => {
              const done = n < step;
              const cur = n === step;
              return (
                <button
                  key={n}
                  type="button"
                  onClick={() => setStep(n)}
                  className={`px-3 py-1 rounded-full text-[11.5px] font-medium border transition ${
                    cur
                      ? 'bg-teal-500 border-teal-400 text-white'
                      : done
                        ? 'bg-[#111318] border-emerald-500/40 text-emerald-300'
                        : 'bg-[#111318] border-white/[0.08] text-[#9AA3B2]'
                  }`}
                >
                  {done ? '✓ ' : ''}
                  {label}
                </button>
              );
            })}
          </div>

          <div className="flex items-center gap-2">
            {step === 1 && (
              <button
                type="button"
                disabled={busyAction === 'prepare'}
                onClick={handlePrepareMe}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-[12px] font-semibold text-white"
              >
                {busyAction === 'prepare' && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                <span>{cs ? 'Extrahovat & oddělit M&E' : 'Extract & Separate M&E'}</span>
              </button>
            )}
            {step === 2 && (
              <button
                type="button"
                disabled={busyAction === 'transcribe'}
                onClick={handleTranscribe}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-[12px] font-semibold text-white"
              >
                {busyAction === 'transcribe' && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                <span>{cs ? 'Přepsat přes Whisper' : 'Transcribe with Whisper'}</span>
              </button>
            )}
            {step === 3 && (
              <button
                type="button"
                disabled={busyAction === 'gen_all' || cues.length === 0}
                onClick={handleGenerateAllCues}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-[12px] font-semibold text-white"
              >
                {busyAction === 'gen_all' && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                <span>{cs ? 'Vygenerovat všechny repliky' : 'Generate All Cues'}</span>
              </button>
            )}
            {step === 4 && (
              <button
                type="button"
                disabled={busyAction === 'render'}
                onClick={handleRenderMp4}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-[12px] font-semibold text-white"
              >
                {busyAction === 'render' ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Download className="w-3.5 h-3.5" />}
                <span>Export MP4</span>
              </button>
            )}
          </div>
        </div>

        {/* Main Stage */}
        <div className="flex-1 overflow-y-auto px-5 py-4 space-y-4">
          {/* Video Preview + 2-Track Sync Panel */}
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-3.5">
            <div className="xl:col-span-5 rounded-xl bg-[#111318] border border-white/[0.08] p-3 space-y-2.5">
              <div className="aspect-video rounded-lg bg-[#090A0D] overflow-hidden relative flex items-center justify-center">
                {videoUrl ? (
                  <>
                    <video
                      ref={videoRef}
                      src={videoUrl}
                      controls
                      muted={listenMode !== 'original' && Boolean(previewAudioUrl)}
                      onPlay={() => {
                        const a = dubAudioRef.current;
                        const v = videoRef.current;
                        if (a && v && listenMode !== 'original' && previewAudioUrl) {
                          a.currentTime = v.currentTime;
                          void a.play().catch(() => {});
                        }
                      }}
                      onPause={() => dubAudioRef.current?.pause()}
                      onSeeked={() => {
                        const a = dubAudioRef.current;
                        const v = videoRef.current;
                        if (a && v) a.currentTime = v.currentTime;
                      }}
                      className="w-full h-full object-contain"
                    />
                    {previewAudioUrl && <audio ref={dubAudioRef} src={previewAudioUrl} className="hidden" />}
                  </>
                ) : (
                  <span className="text-[12px] text-[#687283]">{project.title} · {project.source_language.toUpperCase()} → {project.target_language.toUpperCase()}</span>
                )}
              </div>

              {/* Instant 3-Way A/B Audio Switcher + Real FFmpeg Sync Render */}
              <div className="flex items-center gap-1.5">
                <div className="inline-flex flex-1 p-0.5 rounded-lg bg-[#090A0D] border border-white/[0.08] text-[11.5px]">
                  {(
                    [
                      ['original', cs ? '1 · Originál' : '1 · Original'],
                      ['dub', cs ? '2 · Pouze dabing' : '2 · Dub Only'],
                      ['mix', cs ? '3 · Dabing + M&E' : '3 · Dub + M&E'],
                    ] as const
                  ).map(([m, label]) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => {
                        setListenMode(m);
                        if (m === 'original') {
                          dubAudioRef.current?.pause();
                        } else if (previewModeRendered !== m && cues.some((c) => c.audio_path)) {
                          void handleRenderSyncPreview(m);
                        }
                      }}
                      className={`flex-1 py-1 rounded-md font-medium transition ${
                        listenMode === m ? 'bg-teal-500 text-white' : 'text-[#9AA3B2] hover:text-white'
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
                <button
                  type="button"
                  disabled={busyAction === 'preview' || !cues.some((c) => c.audio_path)}
                  onClick={() => void handleRenderSyncPreview(listenMode === 'dub' ? 'dub' : 'mix')}
                  className="px-2 py-1 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] disabled:opacity-40 text-[11px] text-teal-300 shrink-0"
                  title={cs ? 'Přepočítat synchronizovaný náhled zvuku' : 'Re-render synced preview audio'}
                >
                  {busyAction === 'preview' ? '…' : 'Sync'}
                </button>
              </div>
            </div>

            {/* 2-Track Status & Mix Panel */}
            <div className="xl:col-span-7 rounded-xl bg-[#111318] border border-white/[0.08] p-4 flex flex-col justify-between gap-3 text-[12px]">
              <div className="flex items-center justify-between">
                <span className="font-semibold text-white">{cs ? '2-stopý sync & M&E mix' : '2-Track Sync & M&E Mix'}</span>
                <span className={project.source_me_path ? 'text-emerald-400' : 'text-[#687283]'}>
                  {project.source_me_path
                    ? cs
                      ? '✓ M&E pozadí připraveno'
                      : '✓ M&E background ready'
                    : cs
                      ? 'Čeká na krok 1'
                      : 'Pending Step 1'}
                </span>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <label className="block p-2.5 rounded-lg bg-[#090A0D] border border-white/[0.06]">
                  <div className="flex justify-between text-[11px] text-[#9AA3B2] mb-1">
                    <span>{cs ? 'Hlasitost dabingu' : 'Dub Voice Gain'}</span>
                    <span className="font-mono text-white">{dubGainDb > 0 ? `+${dubGainDb}` : dubGainDb} dB</span>
                  </div>
                  <input
                    type="range"
                    min={-9}
                    max={9}
                    value={dubGainDb}
                    onChange={(e) => setDubGainDb(Number(e.target.value))}
                    className="w-full accent-teal-500"
                  />
                </label>

                <label className="block p-2.5 rounded-lg bg-[#090A0D] border border-white/[0.06]">
                  <div className="flex justify-between text-[11px] text-[#9AA3B2] mb-1">
                    <span>{cs ? 'Ztišení M&E pod hlasem' : 'Original M&E Duck'}</span>
                    <span className="font-mono text-white">{meDuckDb} dB</span>
                  </div>
                  <input
                    type="range"
                    min={-20}
                    max={0}
                    value={meDuckDb}
                    onChange={(e) => setMeDuckDb(Number(e.target.value))}
                    className="w-full accent-teal-500"
                  />
                </label>
              </div>

              {/* Mini Visual Cue Blocks */}
              <div className="space-y-1">
                <div className="flex justify-between text-[11px] text-[#9AA3B2]">
                  <span>Dubbed Cues ({cues.length})</span>
                  <span className={overflowCount > 0 ? 'text-amber-300' : 'text-emerald-400'}>
                    {overflowCount > 0 ? `${overflowCount} cue too long ⚠` : 'All cues fit slot ✓'}
                  </span>
                </div>
                <div className="flex gap-1 overflow-x-auto py-1">
                  {cues.map((c) => {
                    const { pct, overflow } = cueRatio(c);
                    return (
                      <button
                        key={c.id}
                        type="button"
                        onClick={() => {
                          setSelectedCueId(c.id);
                          if (videoRef.current && c.source_start_sec !== null) {
                            videoRef.current.currentTime = c.source_start_sec;
                          }
                        }}
                        className={`px-2.5 py-1.5 rounded-md text-[11px] font-mono border shrink-0 transition ${
                          overflow
                            ? 'bg-amber-500/15 border-amber-500/45 text-amber-300'
                            : c.audio_path
                              ? 'bg-teal-500/15 border-teal-400/45 text-teal-300'
                              : 'bg-[#090A0D] border-white/[0.08] text-[#9AA3B2]'
                        }`}
                      >
                        {fmtTc(c.source_start_sec)} · {pct}%
                      </button>
                    );
                  })}
                </div>
              </div>
            </div>
          </div>

          {/* Cue List */}
          <div className="space-y-2">
            <div className="flex items-center justify-between flex-wrap gap-2">
              <div className="inline-flex p-0.5 rounded-lg bg-[#111318] border border-white/[0.08] text-[11.5px]">
                <button
                  type="button"
                  onClick={() => setFilterTiming('all')}
                  className={`px-2.5 py-0.5 rounded-md ${filterTiming === 'all' ? 'bg-white/[0.1] text-white font-medium' : 'text-[#9AA3B2]'}`}
                >
                  All Cues ({cues.length})
                </button>
                <button
                  type="button"
                  onClick={() => setFilterTiming('overflow')}
                  className={`px-2.5 py-0.5 rounded-md ${filterTiming === 'overflow' ? 'bg-amber-500/20 text-amber-300 font-medium' : overflowCount > 0 ? 'text-amber-300' : 'text-[#9AA3B2]'}`}
                >
                  ⚠ Timing ({overflowCount})
                </button>
              </div>
              <span className="text-[11px] text-[#687283]">
                {cs ? 'Klávesy 1 / 2 / 3 přepínají Original / Dub / Mix' : 'Keys 1 / 2 / 3 switch Original / Dub / Mix'}
              </span>
            </div>

            {visibleCues.length === 0 ? (
              <div className="rounded-xl p-6 bg-[#111318] border border-white/[0.07] text-center text-[12.5px] text-[#9AA3B2]">
                {cues.length === 0
                  ? cs
                    ? 'Spusťte Krok 1 (Oddělit M&E) a Krok 2 (Přepis přes Whisper) pro načtení replik.'
                    : 'Run Step 1 (Prepare M&E) and Step 2 (Transcribe) to populate timed dialogue cues.'
                  : cs
                    ? 'Všechny repliky se vejdou do časového slotu ✓'
                    : 'All cues fit their timing slots ✓'}
              </div>
            ) : (
              visibleCues.map((c) => {
                const active = c.id === selectedCue?.id;
                const { pct, overflow } = cueRatio(c);
                return (
                  <div
                    key={c.id}
                    onClick={() => {
                      setSelectedCueId(c.id);
                      if (videoRef.current && c.source_start_sec !== null) {
                        videoRef.current.currentTime = c.source_start_sec;
                      }
                    }}
                    className={`rounded-xl p-3 bg-[#111318] border transition cursor-pointer flex items-center gap-3 flex-wrap sm:flex-nowrap ${
                      active ? 'border-teal-400/70' : 'border-white/[0.07] hover:border-white/[0.16]'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        if (c.audio_path) {
                          const url = mediaUrlFromPath(c.audio_path);
                          if (url) onPlayAudioUrl(url, `${c.speaker_label} · ${fmtTc(c.source_start_sec)}`);
                        } else {
                          void voiceApi.generateSegment(c.id, activeEngineId).then(() => onRefreshProject());
                        }
                      }}
                      className="w-8 h-8 rounded-full bg-teal-500 hover:bg-teal-400 text-white flex items-center justify-center shrink-0"
                    >
                      <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                    </button>

                    <div className="font-mono text-[11px] text-[#9AA3B2] shrink-0">
                      {fmtTc(c.source_start_sec)}–{fmtTc(c.source_end_sec)}
                    </div>

                    <span className="text-[11px] px-2 py-0.5 rounded-full bg-[#090A0D] border border-white/[0.08] text-white shrink-0">
                      {c.speaker_label}
                    </span>

                    <input
                      defaultValue={c.target_text}
                      key={`${c.id}-${c.updated_at}`}
                      onClick={(e) => e.stopPropagation()}
                      onBlur={(e) => {
                        const next = e.target.value.trim();
                        if (next && next !== c.target_text) {
                          void voiceApi.updateSegment({ id: c.id, target_text: next }).then(() => onRefreshProject());
                        }
                      }}
                      className="flex-1 min-w-[180px] bg-transparent text-[12.5px] text-white focus:outline-none"
                    />

                    <span
                      className={`text-[11px] font-mono px-2 py-0.5 rounded-full shrink-0 ${
                        overflow
                          ? 'bg-amber-500/18 text-amber-300'
                          : c.audio_path
                            ? 'bg-emerald-500/15 text-emerald-300'
                            : 'bg-white/[0.06] text-[#9AA3B2]'
                      }`}
                    >
                      {c.audio_path ? `${pct}% ${overflow ? '⚠' : '✓'}` : 'Draft'}
                    </span>
                  </div>
                );
              })
            )}
          </div>
        </div>
      </div>

      {/* Right Cue Inspector */}
      {inspectorOpen && selectedCue && (
        <aside className="w-[320px] shrink-0 bg-[#0D0F14] border-l border-white/[0.07] p-4 overflow-y-auto space-y-4 text-[12px]">
          <div>
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
              {cs ? 'Inspektor repliky' : 'Cue Inspector'}
            </div>
            <div className="text-[14px] font-semibold text-white mt-0.5">
              {selectedCue.speaker_label} · {fmtTc(selectedCue.source_start_sec)} → {fmtTc(selectedCue.source_end_sec)}
            </div>
          </div>

          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                {cs ? 'Časové napasování' : 'Timing Fit'}
              </span>
              {cueRatio(selectedCue).overflow ? (
                <span className="text-amber-300 font-mono flex items-center gap-1">
                  <AlertTriangle className="w-3.5 h-3.5" /> {cueRatio(selectedCue).pct}%
                </span>
              ) : (
                <span className="text-emerald-400 font-mono flex items-center gap-1">
                  <CheckCircle2 className="w-3.5 h-3.5" /> {cueRatio(selectedCue).pct}%
                </span>
              )}
            </div>
            <button
              type="button"
              disabled={busyAction === selectedCue.id}
              onClick={() => void handleShortenCue(selectedCue)}
              className="w-full py-2 rounded-lg bg-amber-500 hover:bg-amber-400 disabled:opacity-45 text-white font-semibold flex items-center justify-center gap-1.5"
            >
              <Sparkles className="w-3.5 h-3.5" />
              <span>{cs ? 'Zkrátit & přizpůsobit AI' : 'Shorten / Fit with AI'}</span>
            </button>
            <button
              type="button"
              disabled={busyAction === selectedCue.id}
              onClick={() =>
                void voiceApi.generateSegment(selectedCue.id, activeEngineId).then(() => onRefreshProject())
              }
              className="w-full py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] text-white flex items-center justify-center gap-1.5"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              <span>{cs ? 'Přegenerovat repliku' : 'Regenerate Cue'}</span>
            </button>
          </div>

          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2.5">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
              {cs ? 'Hlas mluvčího' : 'Speaker Voice'}
            </div>
            <select
              value={selectedCue.voice_profile_id ?? ''}
              onChange={(e) =>
                void voiceApi
                  .updateSegment({ id: selectedCue.id, voice_profile_id: e.target.value })
                  .then(() => onRefreshProject())
              }
              className="w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2.5 py-1.5 text-white"
            >
              {profiles.map((vp) => (
                <option key={vp.id} value={vp.id}>
                  {vp.name}
                </option>
              ))}
            </select>
            <button
              type="button"
              disabled={busyAction === 'clone' || !project.source_vocals_path}
              onClick={() => void handleExtractSpeakerClone(selectedCue)}
              className="w-full py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] disabled:opacity-40 text-teal-300 font-medium flex items-center justify-center gap-1.5"
            >
              <Mic className="w-3.5 h-3.5" />
              <span>{cs ? 'Vyříznout 12s klon z videa' : 'Extract 12s Clone from Video'}</span>
            </button>
          </div>

          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-1">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
              {cs ? 'Původní přepis' : 'Original Transcript'}
            </div>
            <p className="text-[#9AA3B2] leading-relaxed">{selectedCue.source_text}</p>
          </div>
        </aside>
      )}

      {/* Mandatory Consent Gate Modal for Extracted Speaker Clone */}
      {pendingClone && (
        <div
          className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50"
          onClick={() => setPendingClone(null)}
        >
          <div
            className="w-full max-w-md rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4 text-[12px]"
            onClick={(e) => e.stopPropagation()}
          >
            <h3 className="text-[15px] font-semibold text-white">
              {cs ? 'Potvrdit klon hlasu mluvčího' : 'Confirm Extracted Speaker Clone'}
            </h3>
            <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.08] flex justify-between font-mono text-[11.5px]">
              <span>Length: {pendingClone.sample.qa.duration_sec}s</span>
              <span>SNR: {pendingClone.sample.qa.estimated_snr_db} dB</span>
              <span className="capitalize text-emerald-300">{pendingClone.sample.qa.noise_level} noise</span>
            </div>
            <label className="block">
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Název hlasu' : 'Voice Name'}</span>
              <input
                value={pendingClone.name}
                onChange={(e) => setPendingClone({ ...pendingClone, name: e.target.value })}
                className="mt-1 w-full rounded-lg bg-[#090A0D] border border-white/[0.1] px-3 py-2 text-white"
              />
            </label>
            <label
              className={`flex items-start gap-2.5 p-3 rounded-xl bg-[#090A0D] border cursor-pointer ${
                pendingClone.consent ? 'border-emerald-500/45' : 'border-amber-500/45'
              }`}
            >
              <input
                type="checkbox"
                checked={pendingClone.consent}
                onChange={(e) => setPendingClone({ ...pendingClone, consent: e.target.checked })}
                className="mt-0.5 accent-teal-500"
              />
              <span className="text-[11.5px] text-[#D1D6E0] leading-relaxed">
                {cs
                  ? 'Potvrzuji, že mám výslovný souhlas mluvčího ve videu s klonováním jeho hlasu pro soukromý dabing.'
                  : 'I confirm I have explicit permission from the speaker in this video to clone their voice privately.'}
              </span>
            </label>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setPendingClone(null)}
                className="px-3 py-2 rounded-lg bg-white/[0.06] text-[#9AA3B2]"
              >
                {cs ? 'Zrušit' : 'Cancel'}
              </button>
              <button
                type="button"
                disabled={!pendingClone.consent || busyAction === 'clone'}
                onClick={() => void handleConfirmSaveClone()}
                className="px-4 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-white font-semibold"
              >
                {cs ? 'Uložit a přiřadit hlas ✓' : 'Save & Assign Voice ✓'}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
