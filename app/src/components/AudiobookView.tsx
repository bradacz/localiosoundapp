import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  BookOpen,
  CheckCircle2,
  Cloud,
  Download,
  ExternalLink,
  FileText,
  Loader2,
  Pause,
  Play,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
  Upload,
  X,
} from 'lucide-react';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { voiceApi } from '../lib/voiceApi';
import { useSpeechProjectSetup } from './SpeechProjectSetup';
import { WaveformCanvas, type WaveformStyle } from './WaveformCanvas';
import type {
  ColabExportResult,
  PronunciationRuleRecord,
  SpeechProjectDetail,
  SpeechSegmentRecord,
  SpeechTakeHistoryEntry,
  VoiceProfileRecord,
} from '../types';
import type { Lang } from '../i18n/strings';

interface AudiobookViewProps {
  lang: Lang;
  projectDetail: SpeechProjectDetail | null;
  profiles: VoiceProfileRecord[];
  activeEngineId: string | null;
  waveformStyle?: WaveformStyle;
  inspectorOpen: boolean;
  onCreateAudiobookProject: (title: string, source: string, target: string) => Promise<SpeechProjectDetail | null>;
  onRefreshProject: (projectId?: string) => Promise<void>;
  onPlayAudioUrl: (url: string, label: string) => void;
  onToast: (msg: string) => void;
}

const SPEAKER_COLORS = ['#14B8A6', '#A78BFA', '#38BDF8', '#F59E0B', '#EC4899', '#10B981'];
const EMOTIONS = ['calm', 'warm', 'tense', 'serious', 'cheerful', 'whisper'];

export const AudiobookView: React.FC<AudiobookViewProps> = ({
  lang,
  projectDetail,
  profiles,
  activeEngineId,
  waveformStyle = 'ribbon',
  inspectorOpen,
  onCreateAudiobookProject,
  onRefreshProject,
  onPlayAudioUrl,
  onToast,
}) => {
  const cs = lang === 'cs';
  const setup = useSpeechProjectSetup(cs, projectDetail);
  const [activeChapterId, setActiveChapterId] = useState<string | null>(null);
  const [selectedSegId, setSelectedSegId] = useState<string | null>(null);
  const [filterMode, setFilterMode] = useState<'all' | 'issues'>('all');
  const [busySegId, setBusySegId] = useState<string | null>(null);
  const [batchRunning, setBatchRunning] = useState(false);
  const [batchProgress, setBatchProgress] = useState<{ done: number; total: number } | null>(null);
  const batchStopRef = useRef(false);
  const [castingBusy, setCastingBusy] = useState(false);

  // Modals
  const [pasteModalOpen, setPasteModalOpen] = useState(false);
  const [pasteTitle, setPasteTitle] = useState(cs ? 'Přístav' : 'The Harbor');
  const [pasteText, setPasteText] = useState(
    cs
      ? `# Kapitola 1: Přístav\n\nV přístavu bylo ticho. Jen vítr chrastil rezavými jeřáby.\n\n„Slyšel jsi to?“ zašeptala a ustoupila od mokrého zábradlí.\n\n„Zůstaň za lucernou. Ať je to cokoli, přinesl to příliv.“\n\nOzvěnu kroků vzápětí pohltila stříbrná mlha.`
      : `# Chapter 1: The Harbor\n\nThe harbor was quiet except for the wind tapping against the rusted cranes.\n\n"Did you hear that?" she whispered, stepping back from the wet timber.\n\n"Stay behind the lantern. Whatever it is, it came in with the tide."\n\nFootsteps echoed once across the pier, then dissolved into the silver mist.`,
  );
  const [dictOpen, setDictOpen] = useState(false);
  const [rules, setRules] = useState<PronunciationRuleRecord[]>([]);
  const [newPattern, setNewPattern] = useState('');
  const [newReplacement, setNewReplacement] = useState('');
  const [exportOpen, setExportOpen] = useState(false);
  const [exportPreset, setExportPreset] = useState<'acx' | 'podcast' | 'wav'>('acx');
  const [exportAuthor, setExportAuthor] = useState('LocalioSound Studio');
  const [exportBusy, setExportBusy] = useState(false);
  const [colabModalOpen, setColabModalOpen] = useState(false);
  const [colabEngine, setColabEngine] = useState<'chatterbox' | 'kokoro'>('chatterbox');
  const [colabBusy, setColabBusy] = useState(false);
  const [colabImportBusy, setColabImportBusy] = useState(false);
  const [lastColabBundle, setLastColabBundle] = useState<ColabExportResult | null>(null);
  const [newSegText, setNewSegText] = useState('');
  const [chapterPlaying, setChapterPlaying] = useState(false);
  const chapterAudioRef = useRef<HTMLAudioElement | null>(null);
  const chapterPlayStopRef = useRef(false);

  const chapters = projectDetail?.chapters ?? [];
  const allSegments = projectDetail?.segments ?? [];

  useEffect(() => {
    if (chapters.length > 0 && !chapters.some((c) => c.id === activeChapterId)) {
      setActiveChapterId(chapters[0].id);
    }
  }, [chapters, activeChapterId]);

  const chapterSegments = useMemo(() => {
    if (!activeChapterId || chapters.length === 0) return allSegments;
    return allSegments.filter((s) => s.chapter_id === activeChapterId);
  }, [allSegments, chapters.length, activeChapterId]);

  const issues = useMemo(
    () => chapterSegments.filter((s) => !s.audio_path || s.status === 'qa_warning' || s.status === 'failed'),
    [chapterSegments],
  );
  const issueCount = issues.length;

  const visibleSegments = useMemo(() => {
    if (filterMode === 'issues') {
      return issues;
    }
    return chapterSegments;
  }, [chapterSegments, filterMode, issues]);

  useEffect(() => {
    if (visibleSegments.length > 0 && !visibleSegments.some((s) => s.id === selectedSegId)) {
      setSelectedSegId(visibleSegments[0].id);
    }
  }, [visibleSegments, selectedSegId]);

  const selectedSeg = allSegments.find((s) => s.id === selectedSegId) ?? visibleSegments[0] ?? null;

  // Cast list derived from unique speaker labels
  const castSpeakers = useMemo(() => {
    const map = new Map<string, string | null>();
    for (const s of allSegments) {
      if (!map.has(s.speaker_label)) map.set(s.speaker_label, s.voice_profile_id);
    }
    return Array.from(map.entries()).map(([speaker, voiceId], idx) => ({
      speaker,
      voiceId,
      color: SPEAKER_COLORS[idx % SPEAKER_COLORS.length],
    }));
  }, [allSegments]);

  const colorForSpeaker = (spk: string) =>
    castSpeakers.find((c) => c.speaker === spk)?.color ?? '#14B8A6';

  const loadRules = async () => {
    const list = await voiceApi.listPronunciationRules(projectDetail?.project.id ?? null);
    setRules(list);
  };

  const handleImportFile = async () => {
    try {
      const picked = await voiceApi.pickAudiobookFile();
      if (!picked) return;
      let targetProject = projectDetail;
      if (!targetProject) {
        const stem = picked.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, '') || 'Audiobook';
        targetProject = await onCreateAudiobookProject(stem, setup.source, setup.target);
      }
      if (!targetProject || !(await setup.confirmReplacement())) return;
      await voiceApi.importAudiobookSource({
        project_id: targetProject.project.id, file_path: picked, replace_version: setup.replaceVersion,
      });
      await onRefreshProject(targetProject.project.id);
      onToast(cs ? 'Kniha naimportována a rozdělena na kapitoly.' : 'Book imported and split into chapters & segments.');
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    }
  };

  const handleImportPasted = async () => {
    if (!pasteText.trim()) return;
    try {
      let targetProject = projectDetail;
      if (!targetProject) {
        targetProject = await onCreateAudiobookProject(pasteTitle.trim() || 'Audiobook', setup.source, setup.target);
      }
      if (!targetProject || !(await setup.confirmReplacement())) return;
      await voiceApi.importAudiobookSource({
        project_id: targetProject.project.id,
        replace_version: setup.replaceVersion,
        raw_text: pasteText.trim(),
      });
      await onRefreshProject(targetProject.project.id);
      setPasteModalOpen(false);
      onToast(cs ? 'Text rozdělen na kapitoly a segmenty.' : 'Text parsed into chapters & segments.');
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    }
  };

  const handleGenerateOne = async (seg: SpeechSegmentRecord) => {
    setBusySegId(seg.id);
    try {
      const updated = await voiceApi.generateSegment(seg.id, activeEngineId);
      await onRefreshProject();
      const url = mediaUrlFromPath(updated.audio_path);
      if (url) onPlayAudioUrl(url, `${updated.speaker_label} · Take ${updated.active_take_index}`);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusySegId(null);
    }
  };

  const handleGenerateChapter = async () => {
    if (batchRunning) {
      batchStopRef.current = true;
      return;
    }
    const queue = chapterSegments.filter((s) => !s.audio_path || s.status === 'draft' || s.status === 'failed' || s.status === 'qa_warning');
    const targets = queue.length > 0 ? queue : chapterSegments;
    if (targets.length === 0) return;

    batchStopRef.current = false;
    setBatchRunning(true);
    setBatchProgress({ done: 0, total: targets.length });
    let completed = 0;

    for (const seg of targets) {
      if (batchStopRef.current) break;
      setBusySegId(seg.id);
      try {
        await voiceApi.generateSegment(seg.id, activeEngineId);
        completed += 1;
        setBatchProgress({ done: completed, total: targets.length });
        await onRefreshProject();
      } catch (e) {
        onToast(e instanceof Error ? e.message : String(e));
        break;
      }
    }
    setBusySegId(null);
    setBatchRunning(false);
    setBatchProgress(null);
  };

  const handleVerifyQa = async (seg: SpeechSegmentRecord) => {
    setBusySegId(seg.id);
    try {
      const checked = await voiceApi.verifySegmentQa(seg.id);
      await onRefreshProject();
      onToast(checked.qa_notes || 'Whisper QA completed.');
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBusySegId(null);
    }
  };

  const handleAutoCast = async () => {
    if (!projectDetail || castingBusy) return;
    setCastingBusy(true);
    try {
      await voiceApi.autoCastAudiobookLlm(projectDetail.project.id);
      await onRefreshProject();
      onToast(cs ? 'LLM Auto-Cast rozřadil vypravěče a postavy.' : 'LLM Auto-Cast assigned Narrator and character roles.');
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setCastingBusy(false);
    }
  };

  const handleAssignSpeakerVoice = async (speaker: string, voiceId: string) => {
    const matching = allSegments.filter((s) => s.speaker_label === speaker);
    for (const seg of matching) {
      await voiceApi.updateSegment({ id: seg.id, voice_profile_id: voiceId });
    }
    await onRefreshProject();
    onToast(cs ? `Hlas pro „${speaker}“ aktualizován (${matching.length} segmentů).` : `Updated voice for "${speaker}" (${matching.length} segments).`);
  };

  const handleTogglePlayChapter = async () => {
    if (chapterPlaying) {
      chapterPlayStopRef.current = true;
      chapterAudioRef.current?.pause();
      setChapterPlaying(false);
      return;
    }
    const playable = chapterSegments.filter((s) => Boolean(s.audio_path));
    if (playable.length === 0) {
      onToast(cs ? 'Nejdříve vygenerujte alespoň jeden segment.' : 'Generate at least one segment before playing the chapter.');
      return;
    }
    chapterPlayStopRef.current = false;
    setChapterPlaying(true);
    for (const seg of playable) {
      if (chapterPlayStopRef.current) break;
      setSelectedSegId(seg.id);
      const url = mediaUrlFromPath(seg.audio_path);
      if (!url) continue;
      await new Promise<void>((resolve) => {
        const audio = new Audio(url);
        chapterAudioRef.current = audio;
        audio.onended = () => {
          window.setTimeout(resolve, Math.min(1200, Math.max(150, seg.pause_after_ms)));
        };
        audio.onerror = () => resolve();
        void audio.play().catch(() => resolve());
      });
    }
    setChapterPlaying(false);
  };

  const handleAddSegment = async () => {
    if (!projectDetail || !newSegText.trim()) return;
    try {
      const added = await voiceApi.addSegment({
        project_id: projectDetail.project.id,
        chapter_id: activeChapterId,
        speaker_label: selectedSeg?.speaker_label ?? 'Narrator',
        target_text: newSegText.trim(),
      });
      setNewSegText('');
      await onRefreshProject();
      setSelectedSegId(added.id);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    }
  };

  const incomplete = allSegments.filter((s) => !s.audio_path || !s.active_take_index || s.status === 'draft' || s.status === 'failed');
  const handleExport = async () => {
    if (!projectDetail || exportBusy || incomplete.length) return;
    setExportBusy(true);
    try {
      const res = await voiceApi.exportAudiobook({
        project_id: projectDetail.project.id,
        preset: exportPreset,
        author: exportAuthor.trim() || undefined,
      });
      setExportOpen(false);
      onToast(
        cs
          ? `Audiokniha exportována (${res.format.toUpperCase()}, ${res.duration_sec}s, ${res.target_lufs} LUFS).`
          : `Audiobook exported (${res.format.toUpperCase()}, ${res.duration_sec}s, ${res.target_lufs} LUFS).`,
      );
      void desktopApi.revealInFinder(res.output_path);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setExportBusy(false);
    }
  };

  // Empty Onboarding State
  if (!projectDetail || allSegments.length === 0) {
    return (
      <div className="flex-1 flex items-center justify-center p-8 bg-[#090A0D]">
        {setup.replacementDialog}
        <div className="max-w-lg w-full rounded-2xl bg-[#111318] border border-white/[0.08] p-7 text-center space-y-4">
          <div className="w-12 h-12 rounded-2xl bg-teal-500/15 border border-teal-500/30 text-teal-400 flex items-center justify-center mx-auto">
            <BookOpen className="w-6 h-6" />
          </div>
          <div>
            <h2 className="text-[17px] font-semibold text-white font-display">
              {cs ? 'Audiobook Studio' : 'Audiobook Studio'}
            </h2>
            <p className="text-[12.5px] text-[#9AA3B2] mt-1 leading-relaxed">
              {cs
                ? 'Naimportujte knihu (.txt, .md nebo .epub) nebo vložte text. Studio rozdělí kapitoly na věty, přiřadí hlasy postavám, ohlídá výslovnost přes Whisper QA a vyexportuje M4B s kapitolami.'
                : 'Import a book (.txt, .md, or .epub) or paste text. Studio splits chapters into clean sentences, casts voices, verifies speech via Whisper QA, and masters M4B with chapters.'}
            </p>
          </div>
          {!projectDetail && setup.languageFields}
          <div className="flex items-center justify-center gap-2.5 flex-wrap pt-1">
            <button
              type="button"
              onClick={handleImportFile}
              className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 text-[12.5px] font-semibold text-white transition"
            >
              <Upload className="w-4 h-4" />
              <span>{cs ? 'Importovat .txt / .md / .epub' : 'Import .txt / .md / .epub'}</span>
            </button>
            <button
              type="button"
              onClick={() => setPasteModalOpen(true)}
              className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12.5px] text-white transition"
            >
              <FileText className="w-4 h-4 text-teal-300" />
              <span>{cs ? 'Vložit ukázkový text' : 'Paste / Try Sample Text'}</span>
            </button>
          </div>
        </div>

        {/* Paste Text Modal */}
        {pasteModalOpen && (
          <div className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50" onClick={() => setPasteModalOpen(false)}>
            <div className="w-full max-w-xl rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-3" onClick={(e) => e.stopPropagation()}>
              <div className="flex items-center justify-between">
                <h3 className="text-[14.5px] font-semibold text-white">{cs ? 'Vložit text audioknihy' : 'Paste Audiobook Script'}</h3>
                <button type="button" onClick={() => setPasteModalOpen(false)} className="text-[#9AA3B2] hover:text-white"><X className="w-4 h-4" /></button>
              </div>
              <input
                value={pasteTitle}
                onChange={(e) => setPasteTitle(e.target.value)}
                placeholder={cs ? 'Název knihy' : 'Book Title'}
                className="w-full rounded-lg bg-[#090A0D] border border-white/[0.1] px-3 py-2 text-[12.5px] text-white"
              />
              <textarea
                rows={9}
                value={pasteText}
                onChange={(e) => setPasteText(e.target.value)}
                className="w-full rounded-lg bg-[#090A0D] border border-white/[0.1] p-3 text-[12.5px] text-[#E5E7EB] leading-relaxed focus:outline-none focus:border-teal-400"
              />
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setPasteModalOpen(false)} className="px-3 py-1.5 rounded-lg bg-white/[0.06] text-[12px] text-[#9AA3B2]">
                  {cs ? 'Zrušit' : 'Cancel'}
                </button>
                <button type="button" onClick={handleImportPasted} className="px-4 py-1.5 rounded-lg bg-teal-500 hover:bg-teal-400 text-[12.5px] font-semibold text-white">
                  {cs ? 'Rozdělit na segmenty' : 'Parse into Segments'}
                </button>
              </div>
            </div>
          </div>
        )}
      </div>
    );
  }

  let takeHistory: SpeechTakeHistoryEntry[] = [];
  if (selectedSeg) {
    try {
      takeHistory = JSON.parse(selectedSeg.take_history_json || '[]') as SpeechTakeHistoryEntry[];
    } catch {
      takeHistory = [];
    }
  }

  return (
    <div className="flex-1 flex min-h-0 overflow-hidden bg-[#090A0D]">
      {setup.replacementDialog}
      {/* Left Inner Chapters & Cast Rail */}
      <div className="w-[210px] shrink-0 bg-[#0D0F14] border-r border-white/[0.07] p-3 overflow-y-auto space-y-5 hidden md:block">
        <div>
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283] mb-2">
            {cs ? 'Kapitoly' : 'Chapters'} ({chapters.length})
          </div>
          <div className="space-y-1">
            {chapters.map((ch) => {
              const chSegs = allSegments.filter((s) => s.chapter_id === ch.id);
              const ready = chSegs.filter((s) => s.status === 'ready' || s.status === 'approved').length;
              const active = ch.id === activeChapterId;
              return (
                <button
                  key={ch.id}
                  type="button"
                  onClick={() => setActiveChapterId(ch.id)}
                  className={`w-full text-left px-2.5 py-1.5 rounded-lg text-[12px] border transition flex items-center justify-between gap-2 ${
                    active
                      ? 'bg-[#111318] border-teal-400/45 text-white font-medium'
                      : 'border-transparent text-[#9AA3B2] hover:text-white hover:bg-white/[0.03]'
                  }`}
                >
                  <span className="truncate">{ch.title}</span>
                  <span className="text-[10.5px] font-mono text-[#687283] shrink-0">
                    {ready}/{chSegs.length}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        <div className="pt-4 border-t border-white/[0.06]">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283] mb-2">
            {cs ? 'Obsazení (Cast)' : 'Cast'} ({castSpeakers.length})
          </div>
          <div className="space-y-2">
            {castSpeakers.map((c) => (
              <div key={c.speaker} className="space-y-1">
                <div className="flex items-center gap-1.5 text-[12px] text-white font-medium">
                  <span className="w-2 h-2 rounded-full shrink-0" style={{ backgroundColor: c.color }} />
                  <span className="truncate">{c.speaker}</span>
                </div>
                <select
                  value={c.voiceId ?? ''}
                  onChange={(e) => void handleAssignSpeakerVoice(c.speaker, e.target.value)}
                  className="w-full rounded-md bg-[#111318] border border-white/[0.08] px-2 py-1 text-[11px] text-[#D1D6E0]"
                >
                  {profiles.map((vp) => (
                    <option key={vp.id} value={vp.id}>
                      {vp.name}
                    </option>
                  ))}
                </select>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Center Clean Script Canvas */}
      <div className="flex-1 flex flex-col min-w-0 min-h-0">
        {/* Compact Action Bar */}
        <div className="shrink-0 px-5 py-2.5 border-b border-white/[0.06] flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="text-[13.5px] font-semibold text-white">
              {chapters.find((c) => c.id === activeChapterId)?.title || projectDetail.project.title}
              <small className="ml-2 text-[#9AA3B2] uppercase">{projectDetail.project.source_language} → {projectDetail.project.target_language}</small>
            </span>
            <div className="inline-flex p-0.5 rounded-lg bg-[#111318] border border-white/[0.08] text-[11.5px]">
              <button
                type="button"
                onClick={() => setFilterMode('all')}
                className={`px-2.5 py-0.5 rounded-md transition ${filterMode === 'all' ? 'bg-white/[0.1] text-white font-medium' : 'text-[#9AA3B2]'}`}
              >
                {cs ? 'Vše' : 'All'} ({chapterSegments.length})
              </button>
              <button
                type="button"
                onClick={() => setFilterMode('issues')}
                className={`px-2.5 py-0.5 rounded-md transition ${filterMode === 'issues' ? 'bg-amber-500/20 text-amber-300 font-medium' : issueCount > 0 ? 'text-amber-300' : 'text-[#9AA3B2]'}`}
              >
                ⚠ {cs ? 'Problémy' : 'Issues'} ({issueCount})
              </button>
            </div>
          </div>

          <div className="flex items-center gap-1.5 flex-wrap">
            <button
              type="button"
              onClick={handleImportFile}
              className="px-2.5 py-1.5 rounded-lg bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[12px] text-[#D1D6E0]"
            >
              {cs ? 'Import' : 'Import'}
            </button>
            <button
              type="button"
              onClick={() => void handleTogglePlayChapter()}
              className={`flex items-center gap-1 px-2.5 py-1.5 rounded-lg border text-[12px] transition ${
                chapterPlaying
                  ? 'bg-teal-500/20 border-teal-400/50 text-teal-300'
                  : 'bg-[#111318] border-white/[0.08] hover:border-teal-400/50 text-[#D1D6E0]'
              }`}
            >
              {chapterPlaying ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
              <span>{chapterPlaying ? 'Stop' : cs ? 'Přehrát kapitolu' : 'Play Chapter'}</span>
            </button>
            <button
              type="button"
              disabled={castingBusy}
              onClick={handleAutoCast}
              className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-[#111318] border border-white/[0.08] hover:border-teal-400/50 text-[12px] text-[#D1D6E0] disabled:opacity-45"
            >
              <Sparkles className="w-3.5 h-3.5 text-teal-400" />
              <span>{castingBusy ? (cs ? 'Obsazuji…' : 'Casting…') : 'Auto-Cast'}</span>
            </button>
            <button
              type="button"
              onClick={async () => {
                await loadRules();
                setDictOpen(true);
              }}
              className="px-2.5 py-1.5 rounded-lg bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[12px] text-[#D1D6E0]"
            >
              {cs ? 'Slovník' : 'Dictionary'}
            </button>
            <button
              type="button"
              onClick={handleGenerateChapter}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-[12px] font-semibold text-white transition ${
                batchRunning ? 'bg-amber-500 hover:bg-amber-400' : 'bg-white/[0.1] hover:bg-white/[0.16]'
              }`}
            >
              {batchRunning ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
              <span>
                {batchRunning && batchProgress
                  ? `${batchProgress.done}/${batchProgress.total} · Stop`
                  : cs
                    ? 'Vygenerovat kapitolu'
                    : 'Generate Chapter'}
              </span>
            </button>
            <button
              type="button"
              onClick={() => setColabModalOpen(true)}
              className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-[#111318] border border-teal-500/35 hover:border-teal-400 text-[12px] text-teal-300"
            >
              <Cloud className="w-3.5 h-3.5" />
              <span>Colab GPU</span>
            </button>
            <button
              type="button"
              onClick={() => setExportOpen(true)}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-teal-500 hover:bg-teal-400 text-[12px] font-semibold text-white transition"
            >
              <Download className="w-3.5 h-3.5" />
              <span>Export M4B</span>
            </button>
          </div>
        </div>

        {/* Script Segments List */}
        <div className="flex-1 overflow-y-auto px-5 py-4 space-y-2.5">
          {visibleSegments.length === 0 ? (
            <div className="rounded-xl p-8 bg-[#111318] border border-white/[0.07] text-center space-y-1">
              <CheckCircle2 className="w-6 h-6 text-emerald-400 mx-auto" />
              <div className="text-[14px] font-semibold text-white">
                {cs ? 'Žádné problematické segmenty' : 'No QA issues in this chapter'}
              </div>
              <p className="text-[12px] text-[#9AA3B2]">
                {cs ? 'Kapitola je připravená k exportu do M4B.' : 'Chapter is clean and ready for M4B export.'}
              </p>
            </div>
          ) : (
            visibleSegments.map((seg) => {
              const active = seg.id === selectedSeg?.id;
              const isBusy = busySegId === seg.id;
              const spkColor = colorForSpeaker(seg.speaker_label);
              const voiceObj = profiles.find((p) => p.id === seg.voice_profile_id);

              return (
                <div
                  key={seg.id}
                  onClick={() => setSelectedSegId(seg.id)}
                  className={`rounded-xl p-3.5 bg-[#111318] border transition cursor-pointer ${
                    active
                      ? 'border-teal-400/70 shadow-[0_0_20px_-10px_rgba(20,184,166,0.4)]'
                      : 'border-white/[0.07] hover:border-white/[0.15]'
                  }`}
                >
                  <div className="flex items-start gap-3">
                    <button
                      type="button"
                      disabled={isBusy}
                      onClick={(e) => {
                        e.stopPropagation();
                        if (seg.audio_path) {
                          const url = mediaUrlFromPath(seg.audio_path);
                          if (url) onPlayAudioUrl(url, `${seg.speaker_label} · #${seg.order_index + 1}`);
                        } else {
                          void handleGenerateOne(seg);
                        }
                      }}
                      className="w-8 h-8 rounded-full flex items-center justify-center text-white shrink-0 mt-0.5 transition disabled:opacity-50"
                      style={{ backgroundColor: seg.audio_path ? spkColor : 'rgba(255,255,255,0.1)' }}
                      title={seg.audio_path ? (cs ? 'Přehrát' : 'Play') : cs ? 'Vygenerovat' : 'Generate'}
                    >
                      {isBusy ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : seg.audio_path ? (
                        <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                      ) : (
                        <Sparkles className="w-3.5 h-3.5 text-teal-300" />
                      )}
                    </button>

                    <div className="flex-1 min-w-0 space-y-2">
                      <div className="flex items-center justify-between gap-2 flex-wrap">
                        <span className="inline-flex items-center gap-1.5 text-[11.5px] font-medium px-2 py-0.5 rounded-full bg-[#090A0D] border border-white/[0.08] text-white">
                          <span className="w-2 h-2 rounded-full" style={{ backgroundColor: spkColor }} />
                          <span>{seg.speaker_label}</span>
                          {voiceObj && <span className="text-[#9AA3B2]">· {voiceObj.name}</span>}
                        </span>

                        <div className="flex items-center gap-1.5" onClick={(e) => e.stopPropagation()}>
                          {seg.status === 'ready' || seg.status === 'approved' ? (
                            <span className="text-[11px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300">
                              ✓ {seg.audio_duration_sec ? `${seg.audio_duration_sec}s` : cs ? 'Hotovo' : 'Ready'}
                            </span>
                          ) : seg.status === 'qa_warning' ? (
                            <span className="text-[11px] px-2 py-0.5 rounded-full bg-amber-500/18 text-amber-300 font-medium flex items-center gap-1">
                              <AlertTriangle className="w-3 h-3" /> {cs ? 'Upozornění QA' : 'QA Warning'}
                            </span>
                          ) : (
                            <span className="text-[11px] px-2 py-0.5 rounded-full bg-white/[0.06] text-[#9AA3B2]">
                              {seg.take_count > 0 && !seg.audio_path ? (cs ? 'Zastaralá' : 'Outdated') : cs ? 'Koncept' : 'Draft'}
                            </span>
                          )}

                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={() => void handleGenerateOne(seg)}
                            className="flex items-center gap-1 px-2 py-0.5 rounded-md bg-white/[0.05] hover:bg-white/[0.12] border border-white/[0.08] text-[11px] text-[#D1D6E0]"
                          >
                            <RefreshCw className={`w-3 h-3 ${isBusy ? 'animate-spin' : ''}`} />
                            <span>{seg.audio_path ? (cs ? 'Znovu' : 'Regen') : cs ? 'Vygenerovat' : 'Generate'}</span>
                          </button>
                          <button
                            type="button"
                            onClick={async () => {
                              await voiceApi.deleteSegment(seg.id);
                              await onRefreshProject();
                            }}
                            className="p-1 rounded-md text-[#687283] hover:text-rose-300 hover:bg-rose-500/10"
                            title={cs ? 'Smazat segment' : 'Delete segment'}
                          >
                            <Trash2 className="w-3 h-3" />
                          </button>
                        </div>
                      </div>

                      <textarea
                        defaultValue={seg.target_text}
                        key={`${seg.id}-${seg.updated_at}`}
                        onClick={(e) => {
                          e.stopPropagation();
                          setSelectedSegId(seg.id);
                        }}
                        onBlur={(e) => {
                          const next = e.target.value.trim();
                          if (next && next !== seg.target_text) {
                            void voiceApi.updateSegment({ id: seg.id, target_text: next }).then(() => onRefreshProject());
                          }
                        }}
                        rows={2}
                        className="w-full bg-transparent text-[13px] text-[#F5F7FA] leading-relaxed resize-none focus:outline-none"
                      />

                      {active && seg.peaks_hex && (
                        <div className="bg-[#090A0D] border border-white/[0.05] rounded-lg px-2 py-1">
                          <WaveformCanvas peaksHex={seg.peaks_hex} height={32} variant="voice" styleMode={waveformStyle} />
                        </div>
                      )}
                    </div>
                  </div>
                </div>
              );
            })
          )}

          {/* Inline Add New Segment */}
          <div className="rounded-xl p-3 bg-[#111318] border border-dashed border-white/[0.12] flex items-center gap-2">
            <input
              value={newSegText}
              onChange={(e) => setNewSegText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void handleAddSegment();
              }}
              placeholder={cs ? '+ Přidat novou větu / odstavec na konec kapitoly…' : '+ Add a new sentence / paragraph to this chapter…'}
              className="flex-1 bg-transparent text-[12.5px] text-white placeholder-[#687283] focus:outline-none"
            />
            <button
              type="button"
              disabled={!newSegText.trim()}
              onClick={() => void handleAddSegment()}
              className="px-3 py-1 rounded-lg bg-teal-500/20 hover:bg-teal-500/30 disabled:opacity-35 text-[12px] font-medium text-teal-300"
            >
              + Add
            </button>
          </div>
        </div>
      </div>

      {/* Right Segment Inspector */}
      {inspectorOpen && selectedSeg && (
        <aside className="w-[320px] shrink-0 bg-[#0D0F14] border-l border-white/[0.07] p-4 overflow-y-auto space-y-4 text-[12px]">
          <div>
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
              {cs ? `Segment #${selectedSeg.order_index + 1}` : `Segment #${selectedSeg.order_index + 1}`}
            </div>
            <div className="text-[14px] font-semibold text-white mt-0.5">{selectedSeg.speaker_label}</div>
          </div>

          {/* Delivery Controls */}
          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2.5">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">Delivery</div>
            <label className="block">
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Hlas' : 'Voice'}</span>
              <select
                value={selectedSeg.voice_profile_id ?? ''}
                onChange={(e) =>
                  void voiceApi
                    .updateSegment({ id: selectedSeg.id, voice_profile_id: e.target.value })
                    .then(() => onRefreshProject())
                }
                className="mt-1 w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2.5 py-1.5 text-white"
              >
                {profiles.map((vp) => (
                  <option key={vp.id} value={vp.id}>
                    {vp.name}
                  </option>
                ))}
              </select>
            </label>

            <div className="grid grid-cols-2 gap-2">
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Emoce' : 'Emotion'}</span>
                <select
                  value={selectedSeg.emotion_hint}
                  onChange={(e) =>
                    void voiceApi
                      .updateSegment({ id: selectedSeg.id, emotion_hint: e.target.value })
                      .then(() => onRefreshProject())
                  }
                  className="mt-1 w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2 py-1.5 text-white capitalize"
                >
                  {EMOTIONS.map((em) => (
                    <option key={em} value={em}>
                      {em}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Pauza (ms)' : 'Pause (ms)'}</span>
                <input
                  type="number"
                  min={0}
                  max={3000}
                  step={50}
                  defaultValue={selectedSeg.pause_after_ms}
                  key={`${selectedSeg.id}-pause`}
                  onBlur={(e) =>
                    void voiceApi
                      .updateSegment({ id: selectedSeg.id, pause_after_ms: Number(e.target.value) || 420 })
                      .then(() => onRefreshProject())
                  }
                  className="mt-1 w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2 py-1.5 font-mono text-white"
                />
              </label>
            </div>
          </div>

          {/* Takes A/B History */}
          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                Takes ({takeHistory.length})
              </span>
              <button
                type="button"
                disabled={busySegId === selectedSeg.id}
                onClick={() => void handleGenerateOne(selectedSeg)}
                className="text-[11.5px] text-teal-300 hover:text-white font-medium"
              >
                + New Take
              </button>
            </div>
            {takeHistory.length === 0 ? (
              <p className="text-[11.5px] text-[#687283]">No takes generated yet.</p>
            ) : (
              <div className="space-y-1">
                {takeHistory.map((th) => (
                  <button
                    key={th.take_index}
                    type="button"
                    disabled={th.stale || th.take_index === selectedSeg.active_take_index}
                    onClick={() =>
                      void voiceApi
                        .updateSegment({ id: selectedSeg.id, active_take_index: th.take_index })
                        .then(() => onRefreshProject())
                    }
                    className={`w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg border text-left transition ${
                      selectedSeg.active_take_index === th.take_index
                        ? 'bg-teal-500/15 border-teal-400/45 text-white'
                        : 'bg-[#090A0D] border-white/[0.06] text-[#9AA3B2] hover:text-white'
                    }`}
                  >
                    <span>Take #{th.take_index} {th.stale && <span className="text-amber-300">{cs ? 'Zastaralá' : 'Outdated'}</span>}</span>
                    <span className="font-mono text-[11px]">{th.duration_sec}s</span>
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Whisper QA Verification */}
          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-[#687283] flex items-center gap-1">
                <ShieldCheck className="w-3.5 h-3.5 text-teal-400" /> Whisper QA
              </span>
              <span className={selectedSeg.status === 'qa_warning' ? 'text-amber-300' : 'text-emerald-400'}>
                {selectedSeg.status === 'qa_warning' ? '⚠ Check' : selectedSeg.qa_wer == null ? '—' : '✓ OK'}
              </span>
            </div>
            <p className="text-[11.5px] text-[#9AA3B2]">
              {selectedSeg.qa_notes || (cs ? 'Spusťte zpětnou kontrolu výslovnosti přes Whisper.' : 'Run Whisper verification to catch skipped or garbled words.')}
            </p>
            {selectedSeg.spoken_transcript && (
              <div className="p-2 rounded-lg bg-[#090A0D] border border-white/[0.07] text-[11.5px] text-[#D1D6E0]">
                <span className="text-[#687283] block text-[10.5px] mb-0.5">Heard:</span>
                {selectedSeg.spoken_transcript}
              </div>
            )}
            <button
              type="button"
              disabled={!selectedSeg.audio_path || busySegId === selectedSeg.id}
              onClick={() => void handleVerifyQa(selectedSeg)}
              className="w-full py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] disabled:opacity-40 text-white font-medium"
            >
              {cs ? 'Ověřit výslovnost (Whisper)' : 'Verify Speech (Whisper QA)'}
            </button>
          </div>
        </aside>
      )}

      {/* MODAL: Pronunciation Dictionary */}
      {dictOpen && (
        <div className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50" onClick={() => setDictOpen(false)}>
          <div className="w-full max-w-lg rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4 text-[12px]" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-[14.5px] font-semibold text-white">
                {cs ? 'Slovník výslovnosti' : 'Pronunciation Dictionary'} ({projectDetail.project.target_language.toUpperCase()})
              </h3>
              <button type="button" onClick={() => setDictOpen(false)} className="text-[#9AA3B2] hover:text-white"><X className="w-4 h-4" /></button>
            </div>
            <div className="flex gap-2">
              <input
                value={newPattern}
                onChange={(e) => setNewPattern(e.target.value)}
                placeholder="Word (e.g. Caelum)"
                className="flex-1 rounded-lg bg-[#090A0D] border border-white/[0.1] px-2.5 py-1.5 text-white"
              />
              <input
                value={newReplacement}
                onChange={(e) => setNewReplacement(e.target.value)}
                placeholder="Spoken as (e.g. KAY-lum)"
                className="flex-1 rounded-lg bg-[#090A0D] border border-white/[0.1] px-2.5 py-1.5 text-white"
              />
              <button
                type="button"
                onClick={async () => {
                  if (!newPattern.trim() || !newReplacement.trim()) return;
                  await voiceApi.savePronunciationRule({
                    project_id: projectDetail.project.id,
                    language: projectDetail.project.target_language,
                    pattern: newPattern.trim(),
                    replacement: newReplacement.trim(),
                  });
                  setNewPattern('');
                  setNewReplacement('');
                  await loadRules();
                }}
                className="px-3 py-1.5 rounded-lg bg-teal-500 text-white font-semibold"
              >
                Add
              </button>
            </div>
            <div className="space-y-1.5 max-h-56 overflow-y-auto">
              {rules.length === 0 ? (
                <div className="text-[#687283] text-center py-4">No custom pronunciation rules yet.</div>
              ) : (
                rules.map((r) => (
                  <div key={r.id} className="flex items-center justify-between px-3 py-2 rounded-lg bg-[#090A0D] border border-white/[0.06]">
                    <span>
                      <b className="text-white">{r.pattern}</b> <span className="text-[#687283]">→</span>{' '}
                      <span className="text-teal-300">{r.replacement}</span>
                    </span>
                    <button
                      type="button"
                      onClick={async () => {
                        await voiceApi.deletePronunciationRule(r.id);
                        await loadRules();
                      }}
                      className="text-rose-300 hover:text-rose-200"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}

      {/* MODAL: Google Colab Batch GPU Render */}
      {colabModalOpen && projectDetail && (
        <div className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50" onClick={() => setColabModalOpen(false)}>
          <div className="w-full max-w-lg rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4 text-[12px]" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-[15px] font-semibold text-white flex items-center gap-2">
                <Cloud className="w-4 h-4 text-teal-400" />
                {cs ? 'Google Colab GPU · Dávkový render audioknihy' : 'Google Colab GPU · Batch Audiobook Render'}
              </h3>
              <button type="button" onClick={() => setColabModalOpen(false)} className="text-[#9AA3B2] hover:text-white">
                <X className="w-4 h-4" />
              </button>
            </div>

            <p className="text-[#9AA3B2] leading-relaxed">
              {cs
                ? 'Využijte 200 měsíčních Colab Compute Units z Google AI Pro (L4 / A100 GPU). Studio vyexportuje hotový .ipynb notebook + zabalený projekt včetně vzorků hlasů, a po dokončení naimportuje vyrenderované WAV segmenty zpět jedním kliknutím.'
                : 'Use your Google AI Pro Colab GPU Compute Units (L4 / A100). Studio exports a ready-to-run .ipynb notebook + project bundle with voice references, then imports rendered_segments.zip back in 1 click.'}
            </p>

            <div className="grid grid-cols-2 gap-2">
              {(
                [
                  ['chatterbox', 'Chatterbox TTS', cs ? 'Klonované hlasy postav (L4/A100)' : 'Zero-shot cloned voices (L4/A100)'],
                  ['kokoro', 'Kokoro-82M', cs ? 'Ultra rychlá EN syntéza (T4/L4)' : 'Ultra-fast EN synthesis (T4/L4)'],
                ] as const
              ).map(([id, label, desc]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setColabEngine(id)}
                  className={`text-left p-3 rounded-xl border transition ${
                    colabEngine === id ? 'border-teal-400 bg-teal-500/12' : 'border-white/[0.08] bg-[#090A0D]'
                  }`}
                >
                  <div className="font-semibold text-white">{label}</div>
                  <div className="text-[11px] text-[#9AA3B2] mt-0.5">{desc}</div>
                </button>
              ))}
            </div>

            <div className="space-y-2 pt-1">
              <button
                type="button"
                disabled={colabBusy}
                onClick={async () => {
                  setColabBusy(true);
                  try {
                    const res = await desktopApi.exportAudiobookColab(projectDetail.project.id, colabEngine);
                    setLastColabBundle(res);
                    void desktopApi.revealInFinder(res.export_dir);
                    onToast(
                      cs
                        ? `Colab notebook exportován (${res.item_count} nevygenerovaných segmentů, ~${res.estimated_gpu_minutes} min).`
                        : `Colab notebook exported (${res.item_count} pending segments, ~${res.estimated_gpu_minutes} min).`,
                    );
                  } catch (e) {
                    onToast(e instanceof Error ? e.message : String(e));
                  } finally {
                    setColabBusy(false);
                  }
                }}
                className="w-full py-2 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-white font-semibold flex items-center justify-center gap-1.5"
              >
                <Upload className="w-3.5 h-3.5" />
                <span>
                  {colabBusy
                    ? cs
                      ? 'Exportuji Colab balíček…'
                      : 'Exporting Colab bundle…'
                    : cs
                      ? '1. Exportovat Google Colab Notebook + ZIP'
                      : '1. Export Google Colab Notebook + ZIP'}
                </span>
              </button>

              {lastColabBundle && (
                <div className="rounded-lg bg-[#090A0D] border border-teal-500/25 p-3 flex items-center justify-between gap-2">
                  <div className="text-[11px] text-teal-300 truncate">
                    {lastColabBundle.notebook_path.split(/[\\/]/).pop()}
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      onClick={() => void desktopApi.openExternalUrl(lastColabBundle.colab_url)}
                      className="px-2.5 py-1 rounded bg-teal-500 hover:bg-teal-400 text-white font-semibold flex items-center gap-1"
                    >
                      <ExternalLink className="w-3 h-3" />
                      <span>{cs ? 'Otevřít Colab' : 'Open Colab'}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => void desktopApi.revealInFinder(lastColabBundle.export_dir)}
                      className="px-2 py-1 rounded bg-white/[0.08] hover:bg-white/[0.14] text-[#D1D6E0]"
                    >
                      Finder
                    </button>
                  </div>
                </div>
              )}

              <button
                type="button"
                disabled={colabImportBusy}
                onClick={async () => {
                  try {
                    const picked = await desktopApi.pickColabFile('audiobook_wavs');
                    if (!picked) return;
                    setColabImportBusy(true);
                    const imp = await desktopApi.importAudiobookColabWavs(projectDetail.project.id, picked);
                    await onRefreshProject();
                    setColabModalOpen(false);
                    onToast(
                      cs
                        ? `Importováno ${imp.imported_count} WAV segmentů z Colabu (${imp.skipped_count} přeskočeno).`
                        : `Imported ${imp.imported_count} Colab WAV segments (${imp.skipped_count} skipped).`,
                    );
                  } catch (e) {
                    onToast(e instanceof Error ? e.message : String(e));
                  } finally {
                    setColabImportBusy(false);
                  }
                }}
                className="w-full py-2 rounded-lg bg-white/[0.07] hover:bg-white/[0.13] disabled:opacity-45 text-white font-medium flex items-center justify-center gap-1.5"
              >
                <Download className="w-3.5 h-3.5" />
                <span>
                  {colabImportBusy
                    ? cs
                      ? 'Importuji WAV segmenty…'
                      : 'Importing WAV segments…'
                    : cs
                      ? '2. Importovat rendered_segments.zip z Colabu'
                      : '2. Import rendered_segments.zip from Colab'}
                </span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL: Export M4B / ACX */}
      {exportOpen && (
        <div className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50" onClick={() => setExportOpen(false)}>
          <div className="w-full max-w-md rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4 text-[12px]" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-[15px] font-semibold text-white">{cs ? 'Exportovat audioknihu' : 'Export Audiobook'}</h3>
              <button type="button" onClick={() => setExportOpen(false)} className="text-[#9AA3B2] hover:text-white"><X className="w-4 h-4" /></button>
            </div>
            <label className="block">
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Autor / Vypravěč (metadata)' : 'Author / Narrator metadata'}</span>
              <input
                value={exportAuthor}
                onChange={(e) => setExportAuthor(e.target.value)}
                className="mt-1 w-full rounded-lg bg-[#090A0D] border border-white/[0.1] px-3 py-2 text-white"
              />
            </label>
            <div className="space-y-2">
              {(
                [
                  ['acx', 'Audible / ACX Standard (.m4b)', cs ? '-20 LUFS · -3 dBTP · vložené značky kapitol' : '-20 LUFS · -3 dBTP · Embedded chapter markers'],
                  ['podcast', 'Podcast / Web (.mp3)', cs ? '-16 LUFS · 192 kbps MP3' : '-16 LUFS · 192 kbps MP3'],
                  ['wav', 'Master WAV (.wav)', cs ? '48 kHz nekomprimovaný PCM master' : '48 kHz PCM uncompressed master'],
                ] as const
              ).map(([id, title, desc]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setExportPreset(id)}
                  className={`w-full text-left p-3 rounded-xl border transition ${
                    exportPreset === id ? 'border-teal-400 bg-teal-500/12' : 'border-white/[0.08] bg-[#090A0D]'
                  }`}
                >
                  <div className="font-semibold text-white">{title}</div>
                  <div className="text-[#9AA3B2] mt-0.5">{desc}</div>
                </button>
              ))}
            </div>
            {incomplete.length > 0 && (
              <div role="alert" className="text-amber-300">
                {cs ? 'Před exportem vygenerujte všechny chybějící nebo zastaralé věty.' : 'Generate missing or outdated recordings before export.'}
                <ul className="max-h-28 mt-1 overflow-y-auto">
                  {incomplete.map((s) => (
                    <li key={s.id} className="truncate">
                      #{s.order_index + 1} · {s.take_count ? (cs ? 'Zastaralá' : 'Outdated') : (cs ? 'Chybí' : 'Missing')} · {s.target_text}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            <div className="flex justify-end gap-2">
              <button type="button" onClick={() => setExportOpen(false)} className="px-3 py-2 rounded-lg bg-white/[0.06] text-[#9AA3B2]">
                {cs ? 'Zrušit' : 'Cancel'}
              </button>
              <button
                type="button"
                disabled={exportBusy || incomplete.length > 0}
                onClick={handleExport}
                className="px-4 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-white font-semibold"
              >
                {exportBusy ? (cs ? 'Masteruji…' : 'Mastering…') : cs ? 'Exportovat' : 'Export Now'}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
