import React, { useEffect, useRef, useState } from 'react';
import {
  Anchor,
  ChevronDown,
  Download,
  Film,
  FolderOpen,
  Layers,
  LogIn,
  Pause,
  Play,
  Repeat,
  Scissors,
  ShieldAlert,
  SlidersHorizontal,
  Sparkles,
  Square,
  Trash2,
  Upload,
  Wand2,
} from 'lucide-react';
import { LIBRARY_GENRES, providerPublicLibraryEligibility } from '../lib/catalog';
import type {
  AccountOverview,
  AudioQaReport,
  ProviderView,
  StemFileOutput,
  StyleMatchReport,
  TakeCutRecord,
  TakeRecord,
} from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine, type TransportSnapshot } from '../lib/audio-engine';
import { WaveformCanvas, type WaveformStyle } from './WaveformCanvas';
import { VideoMixPanel } from './VideoMixPanel';
import {
  describePublishStatus,
  isCuratorMetadataOwnedByAccount,
  publishStatusBadgeClasses,
} from '../lib/publishStatus';
import { STRINGS, type Lang } from '../i18n/strings';

interface InspectorPanelProps {
  lang: Lang;
  take: TakeRecord | null;
  cuts: TakeCutRecord[];
  providers?: ProviderView[];
  account: AccountOverview | null;
  isTrackUnverified?: (trackId: string | null | undefined) => boolean;
  pinnedVideoPath: string | null;
  pinnedVideoDuration: number | null;
  onSetPinnedVideo: (path: string | null, dur: number | null) => void;
  onSaveMeta: (args: {
    id: string;
    title_en: string;
    title_cs: string;
    genre: string;
    mood: string;
    tags: string[];
    voiceover_safe: boolean;
  }) => Promise<void>;
  onSuggestMeta: (
    take: TakeRecord,
  ) => Promise<{ title_en: string; title_cs: string; genre: string; mood: string; tags: string[] }>;
  onCreateCut: (args: {
    parent_take_id: string;
    label: string;
    start_sec: number;
    duration_sec: number;
  }) => Promise<void>;
  onDeleteCut: (cutId: string) => Promise<void>;
  onDeleteTake: (takeId: string) => Promise<void>;
  onExtractStyleDna: (takeId: string) => Promise<void>;
  onDerivedTakeCreated: (take: TakeRecord) => Promise<void>;
  onOpenAccount: () => void;
  onOpenHelpTopic?: (topicId: 'video-export' | 'editing-processing' | 'library-curator') => void;
  onVerifyStatuses?: () => Promise<void>;
  onVideoRenderingChange?: (busy: boolean) => void;
  onSaveAnnotations?: (args: {
    id: string;
    branch_name?: string | null;
    user_notes?: string | null;
    rating?: number | null;
    color_label?: string | null;
  }) => Promise<void>;
  onStartRevision?: (take: TakeRecord) => void;
  onOpenEditor?: (take: TakeRecord) => void;
  onOpenMixer?: (take: TakeRecord, stems: StemFileOutput[]) => void;
  onOpenAiAssist?: (take: TakeRecord) => void;
  onOpenVideoTimeline?: () => void;
  waveformStyle?: WaveformStyle;
  onPublish: (args: {
    take_id: string;
    cut_id?: string | null;
    target_visibility: 'project_private' | 'social_library';
    attest_ai: boolean;
    attest_copyright: boolean;
    attest_license: boolean;
    expected_source_sha256?: string | null;
  }) => Promise<{ track_id: string; review_status: string; visibility: string; status_verified?: boolean }>;
}

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  lang,
  take,
  cuts,
  providers = [],
  account,
  isTrackUnverified = () => false,
  pinnedVideoPath,
  pinnedVideoDuration,
  onSetPinnedVideo,
  onSaveMeta,
  onSuggestMeta,
  onCreateCut,
  onDeleteCut,
  onDeleteTake,
  onExtractStyleDna,
  onDerivedTakeCreated,
  onOpenAccount,
  onOpenHelpTopic,
  onVerifyStatuses,
  onVideoRenderingChange,
  onSaveAnnotations,
  onStartRevision,
  onOpenEditor,
  onOpenMixer,
  onOpenAiAssist,
  onOpenVideoTimeline,
  waveformStyle = 'ribbon',
  onPublish,
}) => {
  const t = STRINGS[lang];
  const cs = lang === 'cs';
  const [tab, setTab] = useState<'detail' | 'mix'>('detail');
  const [title, setTitle] = useState('');
  const [genre, setGenre] = useState('cinematic');
  const [mood, setMood] = useState('warm');
  const [tagsText, setTagsText] = useState('');
  const [voiceoverSafe, setVoiceoverSafe] = useState(true);
  const [transport, setTransport] = useState<TransportSnapshot>(() => audioEngine.snapshot());

  useEffect(() => audioEngine.subscribe(setTransport), []);

  const [targetVisibility, setTargetVisibility] = useState<'project_private' | 'social_library'>('project_private');
  const [attestAi, setAttestAi] = useState(false);
  const [attestCopyright, setAttestCopyright] = useState(false);
  const [attestLicense, setAttestLicense] = useState(false);
  const [cutDuration, setCutDuration] = useState(30);
  const [cutStart, setCutStart] = useState(0);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [inpaintStart, setInpaintStart] = useState(2);
  const [inpaintEnd, setInpaintEnd] = useState(8);
  const [inpaintPrompt, setInpaintPrompt] = useState('');
  const [extendSec, setExtendSec] = useState(15);
  const [extendPrompt, setExtendPrompt] = useState('');
  const [loopXfade, setLoopXfade] = useState(1.5);
  const [stems, setStems] = useState<StemFileOutput[]>([]);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [branchName, setBranchName] = useState('');
  const [userNotes, setUserNotes] = useState('');
  const [rating, setRating] = useState<number | null>(null);
  const [colorLabel, setColorLabel] = useState<string | null>(null);

  const takeIdRef = useRef<string | null>(take?.id ?? null);
  takeIdRef.current = take?.id ?? null;
  const metaEditSeqRef = useRef(0);
  const suggestReqIdRef = useRef(0);

  const resetAttestations = () => {
    setAttestAi(false);
    setAttestCopyright(false);
    setAttestLicense(false);
  };

  useEffect(() => {
    resetAttestations();
  }, [account?.user.id]);

  useEffect(() => {
    metaEditSeqRef.current += 1;
    suggestReqIdRef.current += 1;
    setBusy(false);
    if (!take) return;
    setTitle((cs ? take.title_cs : take.title_en) || take.title_cs || take.title_en || '');
    setGenre(take.genre);
    setMood(take.mood);
    setTagsText(take.tags.join(', '));
    setVoiceoverSafe(take.voiceover_safe);
    setCutStart(0);
    setConfirmDelete(false);
    setCutDuration(Math.min(30, take.duration_sec));
    setInpaintStart(Math.min(2, Math.max(0, take.duration_sec - 2)));
    setInpaintEnd(Math.min(take.duration_sec, Math.max(4, Math.round(take.duration_sec * 0.45))));
    setAttestAi(false);
    setAttestCopyright(false);
    setAttestLicense(false);
    setStems([]);
    setNotice(null);
    setBranchName(take.branch_name ?? '');
    setUserNotes(take.user_notes ?? '');
    setRating(take.rating ?? null);
    setColorLabel(take.color_label ?? null);
  }, [take?.id]);

  let qa: AudioQaReport | null = null;
  try {
    if (take?.qa_json) qa = JSON.parse(take.qa_json) as AudioQaReport;
  } catch {
    qa = null;
  }

  let styleMatch: StyleMatchReport | null = null;
  try {
    if (take?.style_match_json) styleMatch = JSON.parse(take.style_match_json) as StyleMatchReport;
  } catch {
    styleMatch = null;
  }

  const isDemo = Boolean(
    take && (take.provider_origin.startsWith('demo:') || take.model_revision.toLowerCase().endsWith('-demo')),
  );
  const isDspSynth = Boolean(
    take && (take.provider_origin.startsWith('dsp:') || take.model_revision.toLowerCase().includes('+dsp-synth')),
  );
  const isPrivateOnly = Boolean(take && (
    take.provider_origin.startsWith('private:') || take.provider_origin.startsWith('voice:') ||
    (take.take_role === 'mix' && !take.mix_sources?.length) ||
    take.mix_sources?.some((source) => !source.public_eligible || !source.take_id)
  ));
  const isImported = Boolean(
    take && (take.source_origin_kind === 'imported' || take.provider_origin.startsWith('import:')),
  );
  const takeCuts = take ? cuts.filter((c) => c.parent_take_id === take.id) : [];
  const takeProvider = take ? providers.find((p) => p.id === take.provider_id) : undefined;
  const providerDisallowsPublic = Boolean(
    take &&
      !isImported &&
      ((takeProvider && takeProvider.distribution_rights !== 'eligible_for_public_library') ||
        (!takeProvider && providers.length > 0 && take.provider_origin !== 'localiosound-cloud')),
  );
  const eligiblePublic = Boolean(
    take &&
      !isDemo &&
      !isDspSynth &&
      !isPrivateOnly &&
      !isImported &&
      !providerDisallowsPublic &&
      providerPublicLibraryEligibility(take.provider_origin) === 'eligible_for_public_library',
  );
  const canDirectPublish = Boolean(
    account?.contributorTrust.canDirectPublish ||
      account?.user.role === 'curator' ||
      account?.user.role === 'superadmin',
  );

  const publishedSummary =
    take && take.published_track_id
      ? (() => {
          const takeUnverified = isTrackUnverified(take.published_track_id);
          const takeOwned = isCuratorMetadataOwnedByAccount(
            take,
            account?.user.id ?? null,
            takeUnverified,
          );
          return describePublishStatus({
            review_status: takeOwned ? take.review_status : null,
            published_visibility: takeOwned ? take.published_visibility : null,
            lang,
            unverified: takeOwned ? takeUnverified : true,
          });
        })()
      : null;

  return (
    <aside className="w-[336px] shrink-0 bg-[#0D0F14] border-l border-white/[0.07] flex flex-col h-full">
      <div className="h-10 shrink-0 border-b border-white/[0.07] flex px-2 pt-1.5 gap-1">
        <button
          type="button"
          onClick={() => setTab('detail')}
          className={`flex-1 rounded-t-md text-[12px] font-medium border-b-2 transition ${
            tab === 'detail'
              ? 'text-white border-[#FF5A36] bg-white/[0.03]'
              : 'text-[#687283] border-transparent hover:text-[#9AA3B2]'
          }`}
        >
          {t.detailTab}
        </button>
        <button
          type="button"
          onClick={() => setTab('mix')}
          className={`flex-1 rounded-t-md text-[12px] font-medium border-b-2 transition flex items-center justify-center gap-1.5 ${
            tab === 'mix'
              ? 'text-white border-[#FF5A36] bg-white/[0.03]'
              : 'text-[#687283] border-transparent hover:text-[#9AA3B2]'
          }`}
        >
          <Film className="w-3.5 h-3.5" /> {t.mixTab}
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-3.5 space-y-4">
        <div className={tab === 'mix' ? 'block' : 'hidden'}>
          <VideoMixPanel
            lang={lang}
            take={take}
            pinnedVideoPath={pinnedVideoPath}
            pinnedVideoDuration={pinnedVideoDuration}
            onSetPinnedVideo={onSetPinnedVideo}
            onOpenHelp={onOpenHelpTopic ? () => onOpenHelpTopic('video-export') : undefined}
            onOpenTimeline={onOpenVideoTimeline}
            onRenderingChange={onVideoRenderingChange}
            waveformStyle={waveformStyle}
          />
        </div>

        <div className={tab === 'detail' ? 'block space-y-4' : 'hidden'}>
          {notice && (
            <div className="flex items-center justify-between gap-2 text-[11.5px] text-[#FF8A3D] bg-[#FF5A36]/10 border border-[#FF5A36]/25 rounded-md px-2.5 py-1.5">
              <span className="min-w-0 break-words">{notice}</span>
              <button
                type="button"
                onClick={() => setNotice(null)}
                className="text-[#9AA3B2] hover:text-white shrink-0"
              >
                ×
              </button>
            </div>
          )}

          {!take ? (
            <div className="text-[12.5px] text-[#687283] py-8 text-center">
              {cs ? 'Vyberte skladbu pro zobrazení detailů.' : 'Select a take to inspect details.'}
            </div>
          ) : (
            <>
              {/* 1. Basic Info & File */}
              <section className="space-y-2.5">
                <div className="flex items-center justify-between">
                  <h2 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                    {cs ? 'Základní údaje' : 'Basic info'}
                  </h2>
                  <button
                    type="button"
                    onClick={async () => {
                      const targetTakeId = take.id;
                      const startEditSeq = metaEditSeqRef.current;
                      const reqId = ++suggestReqIdRef.current;
                      setBusy(true);
                      try {
                        const s = await onSuggestMeta(take);
                        if (
                          takeIdRef.current === targetTakeId &&
                          metaEditSeqRef.current === startEditSeq &&
                          suggestReqIdRef.current === reqId
                        ) {
                          setTitle(cs ? s.title_cs || s.title_en : s.title_en || s.title_cs);
                          setGenre(s.genre);
                          setMood(s.mood);
                          setTagsText(s.tags.join(', '));
                        }
                      } finally {
                        if (takeIdRef.current === targetTakeId && suggestReqIdRef.current === reqId) {
                          setBusy(false);
                        }
                      }
                    }}
                    disabled={busy}
                    className="flex items-center gap-1 text-[11px] text-[#FF8A3D] hover:text-white disabled:opacity-40"
                  >
                    <Sparkles className="w-3 h-3" /> {t.suggestMetadata}
                  </button>
                </div>

                <label className="block">
                  <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Název' : 'Title'}</span>
                  <input
                    value={title}
                    onChange={(e) => {
                      metaEditSeqRef.current += 1;
                      setTitle(e.target.value);
                    }}
                    className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12.5px] text-white focus:outline-none focus:border-[#FF5A36]/60"
                  />
                </label>

                <div className="grid grid-cols-2 gap-2">
                  <label>
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Žánr' : 'Genre'}</span>
                    <select
                      value={genre}
                      onChange={(e) => {
                        metaEditSeqRef.current += 1;
                        setGenre(e.target.value);
                      }}
                      className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1.5 text-[12px] text-white"
                    >
                      {LIBRARY_GENRES.map((g) => (
                        <option key={g.id} value={g.id}>
                          {g.label[lang]}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Nálada' : 'Mood'}</span>
                    <input
                      value={mood}
                      onChange={(e) => {
                        metaEditSeqRef.current += 1;
                        setMood(e.target.value);
                      }}
                      className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1.5 text-[12px] text-white"
                    />
                  </label>
                </div>

                <label className="block">
                  <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Tagy' : 'Tags'}</span>
                  <input
                    value={tagsText}
                    onChange={(e) => {
                      metaEditSeqRef.current += 1;
                      setTagsText(e.target.value);
                    }}
                    className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12px] text-white"
                  />
                </label>

                <label className="flex items-center gap-2 text-[12px] text-[#C4CBD6] cursor-pointer">
                  <input
                    type="checkbox"
                    checked={voiceoverSafe}
                    onChange={(e) => setVoiceoverSafe(e.target.checked)}
                    className="accent-[#FF5A36]"
                  />
                  {t.voiceoverSafe}
                </label>

                <div className="flex gap-2">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={async () => {
                      const trimmed = title.trim() || take.title_cs || take.title_en;
                      setBusy(true);
                      try {
                        await onSaveMeta({
                          id: take.id,
                          title_en: trimmed,
                          title_cs: trimmed,
                          genre,
                          mood,
                          tags: tagsText
                            .split(',')
                            .map((s) => s.trim())
                            .filter(Boolean),
                          voiceover_safe: voiceoverSafe,
                        });
                        setTitle(trimmed);
                        setNotice(cs ? 'Údaje uloženy.' : 'Saved.');
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="flex-1 py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] border border-white/[0.09] text-[12px] font-medium text-white transition disabled:opacity-40"
                  >
                    {cs ? 'Uložit' : 'Save'}
                  </button>
                  {take.file_path && (
                    <>
                      <button
                        type="button"
                        title={cs ? 'Zobrazit ve složce' : 'Show in folder'}
                        onClick={() => void desktopApi.revealInFinder(take.file_path!)}
                        className="px-2 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[#9AA3B2] hover:text-white"
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        title={cs ? 'Exportovat kopii do Stažených' : 'Export copy to Downloads'}
                        onClick={async () => {
                          try {
                            const dst = await desktopApi.exportTakeCopy(take.id);
                            setNotice(cs ? `Exportováno: ${dst}` : `Exported: ${dst}`);
                          } catch (e) {
                            setNotice(e instanceof Error ? e.message : String(e));
                          }
                        }}
                        className="px-2 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[#9AA3B2] hover:text-white"
                      >
                        <Download className="w-3.5 h-3.5" />
                      </button>
                    </>
                  )}
                  {confirmDelete ? (
                    <div className="flex items-center gap-1">
                      <button
                        type="button"
                        onClick={async () => {
                          setConfirmDelete(false);
                          await onDeleteTake(take.id);
                        }}
                        className="px-2 py-1.5 rounded-md bg-rose-500/25 hover:bg-rose-500/35 border border-rose-500/50 text-[11px] font-medium text-rose-200"
                      >
                        {cs ? 'Smazat?' : 'Delete?'}
                      </button>
                      <button
                        type="button"
                        onClick={() => setConfirmDelete(false)}
                        className="px-1.5 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.1] border border-white/[0.08] text-[11px] text-[#9AA3B2]"
                      >
                        ×
                      </button>
                    </div>
                  ) : (
                    <button
                      type="button"
                      title={cs ? 'Smazat skladbu' : 'Delete take'}
                      onClick={() => setConfirmDelete(true)}
                      className="px-2 py-1.5 rounded-md bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/25 text-rose-300"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </section>

              {/* 2. Studio Tools */}
              <section className="pt-3 border-t border-white/[0.07] space-y-2">
                <h2 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                  {cs ? 'Nástroje studia' : 'Studio Tools'}
                </h2>

                {onOpenEditor && (
                  <button
                    type="button"
                    disabled={!take.file_path}
                    onClick={() => onOpenEditor(take)}
                    className="w-full flex items-center justify-center gap-1.5 py-2 rounded-lg bg-[#111318] hover:bg-white/[0.08] border border-white/[0.08] text-[12px] font-medium text-white disabled:opacity-40 transition"
                  >
                    <Scissors className="w-3.5 h-3.5 text-[#FF8A3D]" />
                    {cs ? 'Audio Editor' : 'Audio Editor'}
                  </button>
                )}

                {onOpenAiAssist && (
                  <button
                    type="button"
                    disabled={!take.file_path}
                    onClick={() => onOpenAiAssist(take)}
                    className="w-full flex items-center justify-center gap-1.5 py-2 rounded-lg bg-[#FF5A36]/12 hover:bg-[#FF5A36]/20 border border-[#FF5A36]/35 text-[12px] font-medium text-[#FF8A3D] disabled:opacity-40 transition"
                  >
                    <Sparkles className="w-3.5 h-3.5" />
                    {cs ? 'AI Analýza, Smart Cut & Mastering' : 'AI Analysis, Smart Cut & Mastering'}
                  </button>
                )}

                <div className="grid grid-cols-2 gap-1.5 pt-0.5">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        await onExtractStyleDna(take.id);
                        setNotice(cs ? 'Uloženo jako Style DNA projektu.' : 'Saved as project Style DNA.');
                      } catch (e) {
                        setNotice(e instanceof Error ? e.message : String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="flex items-center justify-center gap-1.5 py-1.5 rounded-md bg-emerald-500/12 hover:bg-emerald-500/20 border border-emerald-500/30 text-[11px] font-medium text-emerald-300 disabled:opacity-40 transition"
                  >
                    <Anchor className="w-3 h-3" />
                    {cs ? 'Style DNA' : 'Style DNA'}
                  </button>

                  <button
                    type="button"
                    disabled={busy || !take.file_path}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        const list = await desktopApi.separateTakeStems(take.id);
                        setStems(list);
                        setNotice(cs ? 'Stemy vytvořeny (4 stopy).' : '4 stems created.');
                      } catch (e) {
                        setNotice(e instanceof Error ? e.message : String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="flex items-center justify-center gap-1.5 py-1.5 rounded-md bg-[#111318] hover:bg-white/[0.08] border border-white/[0.08] text-[11px] font-medium text-[#C4CBD6] hover:text-white disabled:opacity-40 transition"
                  >
                    <Layers className="w-3 h-3 text-[#FF8A3D]" />
                    {cs ? 'Oddělit stemy' : 'Split stems'}
                  </button>
                </div>

                {stems.length > 0 && (
                  <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.07] space-y-2">
                    <div className="space-y-1 text-[11.5px]">
                      {stems.map((st) => (
                        <div
                          key={st.stem_kind}
                          className="flex items-center justify-between gap-2 px-2 py-1 rounded bg-[#090A0D] border border-white/[0.06]"
                        >
                          <span className="text-[#C4CBD6] truncate">{st.label}</span>
                          <div className="flex items-center gap-1 shrink-0">
                            {(() => {
                              const stUrl = mediaUrlFromPath(st.file_path);
                              const isStLoaded = Boolean(stUrl) && transport.activeUrl === stUrl;
                              const isStPlaying = isStLoaded && transport.isPlaying;
                              return (
                                <>
                                  <button
                                    type="button"
                                    disabled={isStPlaying}
                                    onClick={() => {
                                      if (isStLoaded && transport.hasAudio) {
                                        void audioEngine.play();
                                      } else {
                                        audioEngine.loadSlot(
                                          'A',
                                          stUrl,
                                          `${take.title_cs} · ${st.label}`,
                                          st.duration_sec,
                                        );
                                        audioEngine.selectSlot('A');
                                        audioEngine.seek(0);
                                        void audioEngine.play();
                                      }
                                    }}
                                    className="p-1 rounded bg-[#FF5A36] disabled:opacity-45 text-white"
                                    title={cs ? 'Přehrát stem' : 'Play stem'}
                                    aria-label={cs ? 'Přehrát stem' : 'Play stem'}
                                  >
                                    <Play className="w-2.5 h-2.5 fill-white" />
                                  </button>
                                  <button
                                    type="button"
                                    disabled={!isStPlaying}
                                    onClick={() => audioEngine.pause()}
                                    className="p-1 rounded bg-white/[0.08] disabled:opacity-35 text-[#C4CBD6] hover:text-white"
                                    title={cs ? 'Pozastavit' : 'Pause'}
                                    aria-label={cs ? 'Pozastavit' : 'Pause'}
                                  >
                                    <Pause className="w-2.5 h-2.5" />
                                  </button>
                                  <button
                                    type="button"
                                    disabled={!(isStLoaded && (isStPlaying || transport.currentTime >= 0.05))}
                                    onClick={() => audioEngine.stop()}
                                    className="p-1 rounded bg-white/[0.08] disabled:opacity-35 text-[#C4CBD6] hover:text-white"
                                    title={cs ? 'Zastavit' : 'Stop'}
                                    aria-label={cs ? 'Zastavit' : 'Stop'}
                                  >
                                    <Square className="w-2.5 h-2.5 fill-current" />
                                  </button>
                                </>
                              );
                            })()}
                            <button
                              type="button"
                              onClick={() => void desktopApi.revealInFinder(st.file_path)}
                              className="p-1 rounded bg-white/[0.06] text-[#9AA3B2] hover:text-white"
                              title={cs ? 'Zobrazit ve složce' : 'Show in folder'}
                            >
                              <FolderOpen className="w-2.5 h-2.5" />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                    {onOpenMixer && (
                      <button
                        type="button"
                        onClick={() => onOpenMixer(take, stems)}
                        className="w-full flex items-center justify-center gap-1.5 py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] border border-white/[0.08] text-[11.5px] font-medium text-white transition"
                      >
                        <SlidersHorizontal className="w-3.5 h-3.5 text-[#FF8A3D]" />
                        {cs ? 'Otevřít stemy v Mixeru / DAW' : 'Open stems in Mixer / DAW'}
                      </button>
                    )}
                  </div>
                )}
              </section>

              {/* 3. Cuts & Offline DSP */}
              <details className="group pt-3 border-t border-white/[0.07]">
                <summary className="cursor-pointer list-none flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-[#687283] hover:text-[#9AA3B2] transition">
                  <span className="flex items-center gap-1.5">
                    <Scissors className="w-3 h-3" />
                    {cs ? 'Výřezy & offline DSP' : 'Cuts & Offline DSP'}
                    {takeCuts.length > 0 && (
                      <span className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-white/[0.07] text-[#C4CBD6]">
                        {takeCuts.length}
                      </span>
                    )}
                  </span>
                  <ChevronDown className="w-3.5 h-3.5 transition-transform group-open:rotate-180" />
                </summary>

                <div className="mt-2.5 space-y-3 text-[11.5px]">
                  {/* Social Cut */}
                  {take.duration_sec > 15 && (
                    <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] space-y-2">
                      <div className="flex items-center justify-between">
                        <span className="font-medium text-white flex items-center gap-1.5">
                          <Scissors className="w-3.5 h-3.5 text-[#FF8A3D]" /> Social Cut
                        </span>
                        <div className="flex gap-1">
                          {[15, 30, 60]
                            .filter((d) => d < take.duration_sec)
                            .map((d) => (
                              <button
                                key={d}
                                type="button"
                                onClick={() => {
                                  setCutDuration(d);
                                  setCutStart((s) => Math.min(s, Math.max(0, take.duration_sec - d)));
                                }}
                                className={`px-1.5 py-0.5 rounded text-[10.5px] font-mono ${
                                  cutDuration === d ? 'bg-[#FF5A36] text-white' : 'bg-white/[0.06] text-[#9AA3B2]'
                                }`}
                              >
                                {d}s
                              </button>
                            ))}
                        </div>
                      </div>

                      <div className="bg-[#090A0D] border border-white/[0.05] rounded p-1.5">
                        <WaveformCanvas
                          peaksHex={take.peaks_hex}
                          height={36}
                          styleMode={waveformStyle}
                          variant={isImported ? 'imported' : 'default'}
                          highlightRange={{
                            startRatio: cutStart / Math.max(1, take.duration_sec),
                            lengthRatio: Math.min(1, cutDuration / Math.max(1, take.duration_sec)),
                          }}
                          onSeek={(ratio) => {
                            const nextStart = Math.round(ratio * take.duration_sec);
                            setCutStart(Math.max(0, Math.min(take.duration_sec - cutDuration, nextStart)));
                          }}
                        />
                      </div>

                      <div className="flex items-center justify-between text-[11px] font-mono text-[#9AA3B2]">
                        <span>
                          {cutStart}s – {cutStart + cutDuration}s
                        </span>
                        <button
                          type="button"
                          disabled={busy}
                          onClick={async () => {
                            setBusy(true);
                            try {
                              await onCreateCut({
                                parent_take_id: take.id,
                                label: `Cut ${cutDuration}s`,
                                start_sec: cutStart,
                                duration_sec: cutDuration,
                              });
                              setNotice(cs ? 'Social Cut vytvořen.' : 'Social Cut created.');
                            } catch (err) {
                              setNotice(err instanceof Error ? err.message : String(err));
                            } finally {
                              setBusy(false);
                            }
                          }}
                          className="px-2.5 py-1 rounded bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 text-[#FF8A3D] disabled:opacity-40"
                        >
                          + {cs ? 'Vytvořit cut' : 'Create cut'}
                        </button>
                      </div>

                      {takeCuts.length > 0 && (
                        <div className="space-y-1.5 pt-1">
                          {takeCuts.map((c) => (
                            <div
                              key={c.id}
                              className="flex items-center justify-between gap-2 px-2 py-1.5 rounded bg-[#090A0D] border border-white/[0.06] text-[11px]"
                            >
                              <div className="flex items-center gap-1.5 min-w-0">
                                {(() => {
                                  const cutUrl = mediaUrlFromPath(c.file_path);
                                  const isCutLoaded = Boolean(cutUrl) && transport.activeUrl === cutUrl;
                                  const isCutPlaying = isCutLoaded && transport.isPlaying;
                                  return (
                                    <>
                                      <button
                                        type="button"
                                        disabled={isCutPlaying}
                                        onClick={() => {
                                          if (isCutLoaded && transport.hasAudio) {
                                            void audioEngine.play();
                                          } else {
                                            audioEngine.loadSlot(
                                              'A',
                                              cutUrl,
                                              `${take.title_cs} (${c.label})`,
                                              c.duration_sec,
                                            );
                                            audioEngine.selectSlot('A');
                                            audioEngine.seek(0);
                                            void audioEngine.play();
                                          }
                                        }}
                                        className="w-5 h-5 rounded-full bg-[#FF5A36] disabled:opacity-45 text-white flex items-center justify-center shrink-0"
                                        title={cs ? 'Přehrát výřez' : 'Play cut'}
                                        aria-label={cs ? 'Přehrát výřez' : 'Play cut'}
                                      >
                                        <Play className="w-2.5 h-2.5 ml-0.5 fill-white" />
                                      </button>
                                      <button
                                        type="button"
                                        disabled={!isCutPlaying}
                                        onClick={() => audioEngine.pause()}
                                        className="w-5 h-5 rounded bg-white/[0.08] disabled:opacity-35 text-[#C4CBD6] hover:text-white flex items-center justify-center shrink-0"
                                        title={cs ? 'Pozastavit' : 'Pause'}
                                        aria-label={cs ? 'Pozastavit' : 'Pause'}
                                      >
                                        <Pause className="w-2.5 h-2.5" />
                                      </button>
                                      <button
                                        type="button"
                                        disabled={!(isCutLoaded && (isCutPlaying || transport.currentTime >= 0.05))}
                                        onClick={() => audioEngine.stop()}
                                        className="w-5 h-5 rounded bg-white/[0.08] disabled:opacity-35 text-[#C4CBD6] hover:text-white flex items-center justify-center shrink-0"
                                        title={cs ? 'Zastavit' : 'Stop'}
                                        aria-label={cs ? 'Zastavit' : 'Stop'}
                                      >
                                        <Square className="w-2 h-2 fill-current" />
                                      </button>
                                    </>
                                  );
                                })()}
                                <span className="text-white truncate">
                                  {c.label} <span className="font-mono text-[#687283]">({c.start_sec}s)</span>
                                </span>
                              </div>
                              <div className="flex items-center gap-1 shrink-0">
                                {c.published_track_id &&
                                  (() => {
                                    const cutUnverified = isTrackUnverified(c.published_track_id);
                                    const cutOwned = isCuratorMetadataOwnedByAccount(
                                      c,
                                      account?.user.id ?? null,
                                      cutUnverified,
                                    );
                                    const cst = describePublishStatus({
                                      review_status: cutOwned ? c.review_status : null,
                                      published_visibility: cutOwned ? c.published_visibility : null,
                                      lang,
                                      unverified: cutOwned ? cutUnverified : true,
                                    });
                                    return (
                                      <span
                                        className={`font-mono text-[10px] px-1.5 py-0.5 rounded ${publishStatusBadgeClasses(cst.tone)}`}
                                        title={
                                          cutOwned && c.review_note
                                            ? `${cst.label} — ${c.review_note}`
                                            : cst.label
                                        }
                                      >
                                        {cst.shortLabel}
                                      </span>
                                    );
                                  })()}
                                {(!c.published_track_id ||
                                  (targetVisibility === 'social_library' &&
                                    c.review_status !== 'pending_review')) && (
                                  <button
                                    type="button"
                                    disabled={
                                      busy ||
                                      !attestAi ||
                                      !attestCopyright ||
                                      (targetVisibility === 'social_library' &&
                                        (!attestLicense || !eligiblePublic))
                                    }
                                    onClick={async () => {
                                      setBusy(true);
                                      try {
                                        const res = await onPublish({
                                          take_id: take.id,
                                          cut_id: c.id,
                                          target_visibility: targetVisibility,
                                          attest_ai: attestAi,
                                          attest_copyright: attestCopyright,
                                          attest_license: attestLicense,
                                          expected_source_sha256: c.sha256,
                                        });
                                        const dst = describePublishStatus({
                                          review_status: res.review_status,
                                          published_visibility: res.visibility,
                                          lang,
                                          unverified: res.status_verified === false,
                                        });
                                        setNotice(`Social Cut: ${dst.label}`);
                                      } catch (err) {
                                        setNotice(err instanceof Error ? err.message : String(err));
                                      } finally {
                                        resetAttestations();
                                        setBusy(false);
                                      }
                                    }}
                                    className="p-1 rounded bg-[#FF5A36]/15 hover:bg-[#FF5A36]/30 text-[#FF8A3D] disabled:opacity-40"
                                    title={
                                      c.published_track_id
                                        ? cs
                                          ? 'Odeslat cut do veřejné knihovny'
                                          : 'Submit cut to public library'
                                        : cs
                                          ? 'Nahrát cut'
                                          : 'Upload cut'
                                    }
                                  >
                                    <Upload className="w-3 h-3" />
                                  </button>
                                )}
                                <button
                                  type="button"
                                  onClick={() => void onDeleteCut(c.id)}
                                  className="p-1 rounded bg-rose-500/10 hover:bg-rose-500/20 text-rose-300"
                                  title={cs ? 'Smazat cut' : 'Delete cut'}
                                >
                                  <Trash2 className="w-3 h-3" />
                                </button>
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}

                  {/* Seamless Loop */}
                  <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] flex items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 text-white font-medium">
                      <Repeat className="w-3.5 h-3.5 text-[#FF8A3D]" /> Seamless Loop
                    </div>
                    <div className="flex items-center gap-1.5">
                      <input
                        type="number"
                        step={0.5}
                        min={0.5}
                        max={4}
                        value={loopXfade}
                        onChange={(e) => setLoopXfade(Number(e.target.value) || 1.5)}
                        className="w-12 bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-1 text-center font-mono text-white"
                        title="Crossfade (s)"
                      />
                      <button
                        type="button"
                        disabled={busy || !take.file_path}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            const created = await desktopApi.createSeamlessLoop(take.id, loopXfade);
                            await onDerivedTakeCreated(created);
                            setNotice(cs ? 'Bezešvá smyčka vytvořena.' : 'Seamless loop created.');
                          } catch (e) {
                            setNotice(e instanceof Error ? e.message : String(e));
                          } finally {
                            setBusy(false);
                          }
                        }}
                        className="px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                      >
                        {cs ? 'Vytvořit' : 'Create'}
                      </button>
                    </div>
                  </div>

                  {/* Inpainting (Offline DSP Synth Patch) */}
                  <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] space-y-2">
                    <div className="font-medium text-white flex items-center gap-1.5">
                      <Wand2 className="w-3.5 h-3.5 text-[#FF8A3D]" />
                      {cs ? 'DSP úprava úseku (Offline DSP)' : 'DSP Section Patch (Offline DSP)'}
                    </div>
                    <p className="text-[10.5px] text-[#687283]">
                      {cs
                        ? 'Lokální procedurální DSP syntéza (nevolá externí AI model).'
                        : 'Local procedural DSP synthesis (does not call the remote AI model).'}
                    </p>
                    <div className="bg-[#090A0D] border border-white/[0.05] rounded p-1">
                      <WaveformCanvas
                        peaksHex={take.peaks_hex}
                        height={30}
                        styleMode={waveformStyle}
                        variant={isImported ? 'imported' : 'default'}
                        highlightRange={{
                          startRatio: Math.max(0, Math.min(1, inpaintStart / Math.max(1, take.duration_sec))),
                          lengthRatio: Math.max(
                            0.04,
                            Math.min(1, (inpaintEnd - inpaintStart) / Math.max(1, take.duration_sec)),
                          ),
                        }}
                        onSeek={(ratio) => {
                          const span = Math.max(2, inpaintEnd - inpaintStart);
                          const nextStart = Math.max(
                            0,
                            Math.min(take.duration_sec - 1, Math.round(ratio * take.duration_sec)),
                          );
                          setInpaintStart(nextStart);
                          setInpaintEnd(Math.min(take.duration_sec, nextStart + span));
                        }}
                      />
                    </div>
                    <div className="grid grid-cols-2 gap-1.5 font-mono text-[11px]">
                      <label>
                        <span className="text-[#687283]">{cs ? 'Od (s)' : 'From (s)'}</span>
                        <input
                          type="number"
                          min={0}
                          max={Math.max(0, take.duration_sec - 1)}
                          value={inpaintStart}
                          onChange={(e) => {
                            const s = Math.max(0, Math.min(take.duration_sec - 1, Number(e.target.value) || 0));
                            setInpaintStart(s);
                            if (inpaintEnd <= s) setInpaintEnd(Math.min(take.duration_sec, s + 2));
                          }}
                          className="mt-0.5 w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-white"
                        />
                      </label>
                      <label>
                        <span className="text-[#687283]">{cs ? 'Do (s)' : 'To (s)'}</span>
                        <input
                          type="number"
                          min={inpaintStart + 1}
                          max={take.duration_sec}
                          value={inpaintEnd}
                          onChange={(e) => {
                            const end = Math.max(
                              inpaintStart + 1,
                              Math.min(take.duration_sec, Number(e.target.value) || inpaintStart + 2),
                            );
                            setInpaintEnd(end);
                          }}
                          className="mt-0.5 w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-white"
                        />
                      </label>
                    </div>
                    <input
                      value={inpaintPrompt}
                      onChange={(e) => setInpaintPrompt(e.target.value)}
                      placeholder={cs ? 'Co změnit v úseku…' : 'What to change in this span…'}
                      className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-white"
                    />
                    <button
                      type="button"
                      disabled={busy || !take.file_path}
                      onClick={async () => {
                        setBusy(true);
                        try {
                          const created = await desktopApi.inpaintTake({
                            take_id: take.id,
                            start_sec: inpaintStart,
                            end_sec: inpaintEnd,
                            prompt: inpaintPrompt || 'gentle dynamic lift',
                          });
                          await onDerivedTakeCreated(created);
                          setNotice(cs ? 'Vytvořena verze s upraveným úsekem.' : 'Inpainted take created.');
                        } catch (e) {
                          setNotice(e instanceof Error ? e.message : String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                      className="w-full py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                    >
                      {cs ? 'Upravit úsek' : 'Apply Inpaint'}
                    </button>
                  </div>

                  {/* Extend & Outro (Offline DSP) */}
                  <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] space-y-2">
                    <div className="font-medium text-white">
                      {cs ? 'DSP Prodloužení / Outro (Offline DSP)' : 'DSP Extend / Outro (Offline DSP)'}
                    </div>
                    <p className="text-[10.5px] text-[#687283]">
                      {cs
                        ? 'Lokální procedurální DSP pokračování (nevolá externí AI model).'
                        : 'Local procedural DSP continuation (does not call the remote AI model).'}
                    </p>
                    <div className="flex gap-1.5">
                      <select
                        value={extendSec}
                        onChange={(e) => setExtendSec(Number(e.target.value))}
                        className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-white font-mono"
                      >
                        <option value={8}>+8s</option>
                        <option value={15}>+15s</option>
                        <option value={30}>+30s</option>
                        <option value={60}>+60s</option>
                      </select>
                      <input
                        value={extendPrompt}
                        onChange={(e) => setExtendPrompt(e.target.value)}
                        placeholder={cs ? 'Směr pokračování…' : 'Continuation note…'}
                        className="flex-1 min-w-0 bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-white"
                      />
                    </div>
                    <div className="grid grid-cols-2 gap-1.5">
                      <button
                        type="button"
                        disabled={busy || !take.file_path}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            const created = await desktopApi.extendTake({
                              take_id: take.id,
                              add_sec: extendSec,
                              outro_mode: false,
                              prompt: extendPrompt || take.prompt,
                            });
                            await onDerivedTakeCreated(created);
                            setNotice(cs ? `Prodlouženo o +${extendSec}s.` : `Extended by +${extendSec}s.`);
                          } catch (e) {
                            setNotice(e instanceof Error ? e.message : String(e));
                          } finally {
                            setBusy(false);
                          }
                        }}
                        className="py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                      >
                        +{extendSec}s Extend
                      </button>
                      <button
                        type="button"
                        disabled={busy || !take.file_path}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            const created = await desktopApi.extendTake({
                              take_id: take.id,
                              add_sec: 8,
                              outro_mode: true,
                              prompt: extendPrompt || 'resolving tonic ending chord',
                            });
                            await onDerivedTakeCreated(created);
                            setNotice(cs ? 'Přidáno čisté outro.' : 'Resolving outro created.');
                          } catch (e) {
                            setNotice(e instanceof Error ? e.message : String(e));
                          } finally {
                            setBusy(false);
                          }
                        }}
                        className="py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                      >
                        +8s Outro
                      </button>
                    </div>
                  </div>
                </div>
              </details>

              {/* 4. Notes, Quality Rating & QA */}
              <details className="group pt-3 border-t border-white/[0.07]">
                <summary className="cursor-pointer list-none flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-[#687283] hover:text-[#9AA3B2] transition">
                  <span className="flex items-center gap-1.5 min-w-0">
                    <span className="truncate">{cs ? 'Poznámky, hodnocení & QA' : 'Notes, Rating & QA'}</span>
                    {rating !== null && (
                      <span className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 shrink-0">
                        {rating}/5
                      </span>
                    )}
                    {qa && (
                      <span
                        className={`font-mono text-[10px] px-1.5 py-0.5 rounded shrink-0 ${
                          qa.passed
                            ? 'bg-emerald-500/15 text-emerald-300'
                            : 'bg-amber-500/15 text-amber-300'
                        }`}
                      >
                        {qa.passed ? 'QA ✓' : 'QA ⚠'}
                      </span>
                    )}
                  </span>
                  <ChevronDown className="w-3.5 h-3.5 transition-transform group-open:rotate-180 shrink-0" />
                </summary>

                <div className="mt-2.5 space-y-3">
                  {onSaveAnnotations && (
                    <div className="space-y-2.5">
                      <div className="flex items-center justify-between">
                        <span className="text-[11px] font-medium text-[#9AA3B2]">
                          {cs ? 'Větev, hodnocení a poznámky' : 'Branch, rating & notes'}
                        </span>
                        {take.revision_of_track_id && (
                          <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300">
                            {cs ? 'Revize' : 'Revision'}
                          </span>
                        )}
                      </div>
                      <input
                        value={branchName}
                        onChange={(e) => setBranchName(e.target.value)}
                        placeholder={cs ? 'Název větve (např. Refrén B)' : 'Branch name (e.g. Chorus B)'}
                        className="w-full bg-[#111318] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12px] text-white placeholder-[#687283]"
                      />
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[11px] text-[#9AA3B2]">
                          {cs ? 'Hodnocení kvality (1–5)' : 'Quality rating (1–5)'}
                        </span>
                        <div className="flex items-center gap-1">
                          {[1, 2, 3, 4, 5].map((star) => (
                            <button
                              key={star}
                              type="button"
                              onClick={() => setRating((prev) => (prev === star ? null : star))}
                              className={`w-6 h-6 rounded text-[11px] font-mono border transition ${
                                rating !== null && star <= rating
                                  ? 'bg-amber-500/20 border-amber-500/50 text-amber-300'
                                  : 'bg-[#111318] border-white/[0.07] text-[#687283] hover:text-white'
                              }`}
                            >
                              {star}
                            </button>
                          ))}
                        </div>
                      </div>
                      <p className="text-[10.5px] text-[#687283]">
                        {cs
                          ? 'Hodnocení slouží jen pro vlastní orientaci; před úklidem chrání tlačítko „★ Vybraná“ na kartě.'
                          : 'Rating is for your own reference; use "★ Kept" on the card to protect a track from cleanup.'}
                      </p>
                      <div className="flex items-center gap-1.5 flex-wrap">
                        {(
                          [
                            ['', cs ? 'Bez' : 'None', 'bg-white/10'],
                            ['red', cs ? 'Priorita' : 'Priority', 'bg-rose-400'],
                            ['amber', cs ? 'Rozprac.' : 'WIP', 'bg-amber-400'],
                            ['green', cs ? 'Finál' : 'Final', 'bg-emerald-400'],
                            ['blue', cs ? 'Podklad' : 'Bed', 'bg-sky-400'],
                            ['purple', cs ? 'Nápad' : 'Idea', 'bg-purple-400'],
                          ] as const
                        ).map(([id, label, dot]) => {
                          const active = (colorLabel ?? '') === id;
                          return (
                            <button
                              key={id || 'none'}
                              type="button"
                              onClick={() => setColorLabel(id || null)}
                              className={`flex items-center gap-1 px-2 py-0.5 rounded text-[10.5px] border transition ${
                                active
                                  ? 'bg-white/[0.12] border-white/[0.25] text-white'
                                  : 'bg-[#111318] border-white/[0.06] text-[#9AA3B2] hover:text-white'
                              }`}
                            >
                              <span className={`w-2 h-2 rounded-full ${dot}`} />
                              {label}
                            </button>
                          );
                        })}
                      </div>
                      <textarea
                        value={userNotes}
                        onChange={(e) => setUserNotes(e.target.value)}
                        rows={2}
                        placeholder={cs ? 'Osobní poznámky k této verzi…' : 'Personal notes for this version…'}
                        className="w-full bg-[#111318] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12px] text-white placeholder-[#687283] resize-y"
                      />
                      <button
                        type="button"
                        disabled={busy}
                        onClick={async () => {
                          setBusy(true);
                          try {
                            await onSaveAnnotations({
                              id: take.id,
                              branch_name: branchName.trim() || null,
                              user_notes: userNotes.trim() || null,
                              rating,
                              color_label: colorLabel,
                            });
                            setNotice(cs ? 'Poznámky uloženy.' : 'Notes saved.');
                          } catch (e) {
                            setNotice(e instanceof Error ? e.message : String(e));
                          } finally {
                            setBusy(false);
                          }
                        }}
                        className="w-full py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] text-[12px] text-white disabled:opacity-40"
                      >
                        {cs ? 'Uložit poznámky' : 'Save notes'}
                      </button>
                    </div>
                  )}

                  {qa && (
                    <div className="bg-[#111318] border border-white/[0.06] rounded-lg p-2.5 text-[11.5px] font-mono space-y-1">
                      <div className={qa.passed ? 'text-emerald-400' : 'text-amber-400'}>
                        {qa.passed ? '✓ QA Passed' : '⚠ QA Warning'}
                      </div>
                      <div className="text-[#9AA3B2]">Loudness: {qa.estimated_lufs.toFixed(1)} LUFS</div>
                      <div className="text-[#9AA3B2]">Peak: {qa.peak_dbfs.toFixed(1)} dBFS</div>
                      <div className="text-[#9AA3B2]">
                        EU AI Act Art.50: {qa.has_ai_act_marker ? '✓ OK' : '✗ Missing'}
                      </div>
                      {qa.issues.map((issue) => (
                        <div key={issue} className="text-amber-300 text-[11px]">
                          • {issue}
                        </div>
                      ))}
                    </div>
                  )}

                  {styleMatch && (
                    <div className="bg-[#111318] border border-white/[0.06] rounded-lg p-2.5 text-[11px] font-mono space-y-1 text-[#9AA3B2]">
                      <div className="flex items-center justify-between">
                        <span className="text-[#C4CBD6]">{cs ? 'Shoda se stylem' : 'Style Drift'}</span>
                        <span
                          className={
                            styleMatch.status === 'locked'
                              ? 'text-emerald-400'
                              : styleMatch.status === 'drift'
                                ? 'text-amber-400'
                                : 'text-rose-400'
                          }
                        >
                          {styleMatch.score_pct}%
                        </span>
                      </div>
                      <div>
                        Key: {styleMatch.estimated_key} (target {styleMatch.target_key})
                      </div>
                      <div>
                        BPM Δ: {styleMatch.bpm_delta} · LUFS Δ:{' '}
                        {styleMatch.loudness_delta > 0
                          ? `+${styleMatch.loudness_delta}`
                          : styleMatch.loudness_delta}
                      </div>
                      {styleMatch.warnings.map((w) => (
                        <div key={w} className="text-amber-300">
                          • {w}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </details>

              {/* 5. Cloud Library (optional) */}
              <details className="group pt-3 border-t border-white/[0.07]">
                <summary className="cursor-pointer list-none flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-[#687283] hover:text-[#9AA3B2] transition">
                  <span className="flex items-center gap-1.5 min-w-0">
                    <Upload className="w-3 h-3 shrink-0" />
                    <span className="truncate">{cs ? 'Cloud knihovna (volitelné)' : 'Cloud Library (optional)'}</span>
                    {publishedSummary && (
                      <span
                        className={`font-mono text-[10px] px-1.5 py-0.5 rounded shrink-0 ${publishStatusBadgeClasses(publishedSummary.tone)}`}
                      >
                        {publishedSummary.shortLabel}
                      </span>
                    )}
                  </span>
                  <ChevronDown className="w-3.5 h-3.5 transition-transform group-open:rotate-180 shrink-0" />
                </summary>

                <div className="mt-2.5 space-y-2.5">
                  {take.published_track_id &&
                    (() => {
                      const takeUnverified = isTrackUnverified(take.published_track_id);
                      const takeOwned = isCuratorMetadataOwnedByAccount(
                        take,
                        account?.user.id ?? null,
                        takeUnverified,
                      );
                      const tst = describePublishStatus({
                        review_status: takeOwned ? take.review_status : null,
                        published_visibility: takeOwned ? take.published_visibility : null,
                        lang,
                        unverified: takeOwned ? takeUnverified : true,
                      });
                      return (
                        <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.07] space-y-1 text-[11.5px]">
                          <div className="flex items-center justify-between gap-2">
                            <span
                              className={`px-1.5 py-0.5 rounded font-medium ${publishStatusBadgeClasses(tst.tone)}`}
                            >
                              {tst.label}
                            </span>
                            {onVerifyStatuses && (
                              <button
                                type="button"
                                onClick={() => void onVerifyStatuses()}
                                className="text-[11px] text-[#FF8A3D] hover:text-white"
                              >
                                {cs ? 'Ověřit nyní' : 'Verify now'}
                              </button>
                            )}
                          </div>
                          {takeOwned && take.review_note && (
                            <div className="text-amber-300">
                              {cs ? 'Poznámka kurátora: ' : 'Curator note: '}
                              {take.review_note}
                            </div>
                          )}
                          {takeOwned && take.verified_at && (
                            <div className="text-[10.5px] font-mono text-[#687283]">
                              {cs ? 'Ověřeno: ' : 'Verified: '}
                              {new Date(take.verified_at).toLocaleString(cs ? 'cs-CZ' : 'en-US')}
                            </div>
                          )}
                          {onStartRevision &&
                            takeOwned &&
                            (take.review_status === 'rejected' || take.review_status === 'revoked') && (
                              <button
                                type="button"
                                onClick={() => onStartRevision(take)}
                                className="mt-1.5 w-full py-1.5 rounded-md bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/40 text-[11.5px] font-medium text-amber-300 transition"
                              >
                                {cs ? 'Vytvořit opravenou verzi' : 'Create Revised Version'}
                              </button>
                            )}
                        </div>
                      );
                    })()}

                  {!account ? (
                    <div className="p-3 rounded-lg bg-[#111318] border border-white/[0.07] space-y-2.5">
                      <p className="text-[11.5px] text-[#9AA3B2]">
                        {cs
                          ? 'Skladby můžete používat a exportovat čistě lokálně. Pro volitelné nahrání do soukromé nebo veřejné cloud knihovny se přihlaste v Nastavení.'
                          : 'You can use and export tracks purely locally. Sign in in Settings to optionally upload to your private or public cloud library.'}
                      </p>
                      <button
                        type="button"
                        onClick={onOpenAccount}
                        className="w-full flex items-center justify-center gap-1.5 py-2 rounded-lg bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 border border-[#FF5A36]/40 text-[12px] font-medium text-[#FF8A3D] transition"
                      >
                        <LogIn className="w-3.5 h-3.5" />
                        {cs ? 'Přihlásit se v Nastavení' : 'Sign in in Settings'}
                      </button>
                    </div>
                  ) : (
                    <>
                      <div className="space-y-1.5 text-[12px]">
                        <label className="flex items-start gap-2 cursor-pointer p-2 rounded-lg bg-[#111318] border border-white/[0.07]">
                          <input
                            type="radio"
                            checked={targetVisibility === 'project_private'}
                            onChange={() => {
                              setTargetVisibility('project_private');
                              resetAttestations();
                            }}
                            className="mt-0.5 accent-[#FF5A36]"
                          />
                          <div>
                            <div className="text-white font-medium">{t.privateLibrary}</div>
                            <div className="text-[11px] text-[#687283]">
                              {cs ? 'Vidíte pouze vy ve svém účtu.' : 'Visible only in your account.'}
                            </div>
                          </div>
                        </label>

                        <label className="flex items-start gap-2 cursor-pointer p-2 rounded-lg bg-[#111318] border border-white/[0.07]">
                          <input
                            type="radio"
                            checked={targetVisibility === 'social_library'}
                            onChange={() => {
                              setTargetVisibility('social_library');
                              resetAttestations();
                            }}
                            className="mt-0.5 accent-[#FF5A36]"
                          />
                          <div>
                            <div className="text-white font-medium">{t.publicLibrary}</div>
                            <div className="text-[11px] text-[#687283]">
                              {canDirectPublish
                                ? cs
                                  ? 'Publikuje se ihned (10+ kurátorských schválení).'
                                  : 'Publishes directly (10+ curator approvals).'
                                : cs
                                  ? 'Odešle se do kurátorské fronty (pending_review).'
                                  : 'Sent to curator review queue.'}
                            </div>
                          </div>
                        </label>
                      </div>

                      {targetVisibility === 'social_library' && !eligiblePublic && (
                        <div className="p-2 rounded-lg bg-amber-500/12 border border-amber-500/25 text-[11px] text-amber-300 flex gap-2">
                          <ShieldAlert className="w-4 h-4 shrink-0 mt-0.5" />
                          <span>
                            {cs
                              ? `Provider '${take.provider_origin}' je licenčně omezen pouze pro soukromou knihovnu.`
                              : `Provider '${take.provider_origin}' is restricted to private library uploads.`}
                          </span>
                        </div>
                      )}

                      <div className="space-y-1.5 text-[11.5px] text-[#9AA3B2]">
                        <label className="flex items-center gap-2 cursor-pointer">
                          <input
                            type="checkbox"
                            checked={attestAi}
                            onChange={(e) => setAttestAi(e.target.checked)}
                            className="accent-[#FF5A36]"
                          />
                          <span>{cs ? 'Potvrzuji AI generovaný původ' : 'Attest AI-generated audio'}</span>
                        </label>
                        <label className="flex items-center gap-2 cursor-pointer">
                          <input
                            type="checkbox"
                            checked={attestCopyright}
                            onChange={(e) => setAttestCopyright(e.target.checked)}
                            className="accent-[#FF5A36]"
                          />
                          <span>{cs ? 'Bez cizích autorských děl' : 'No third-party copyright'}</span>
                        </label>
                        {targetVisibility === 'social_library' && (
                          <label className="flex items-center gap-2 cursor-pointer">
                            <input
                              type="checkbox"
                              checked={attestLicense}
                              onChange={(e) => setAttestLicense(e.target.checked)}
                              className="accent-[#FF5A36]"
                            />
                            <span>
                              {cs
                                ? 'Uděluji licenci pro Social Library'
                                : 'Grant Social Library license'}
                            </span>
                          </label>
                        )}
                      </div>

                      <button
                        type="button"
                        disabled={
                          busy ||
                          !attestAi ||
                          !attestCopyright ||
                          (targetVisibility === 'social_library' && (!attestLicense || !eligiblePublic))
                        }
                        onClick={async () => {
                          setBusy(true);
                          setNotice(null);
                          try {
                            const res = await onPublish({
                              take_id: take.id,
                              target_visibility: targetVisibility,
                              attest_ai: attestAi,
                              attest_copyright: attestCopyright,
                              attest_license: attestLicense,
                              expected_source_sha256: take.sha256,
                            });
                            const dst = describePublishStatus({
                              review_status: res.review_status,
                              published_visibility: res.visibility,
                              lang,
                              unverified: res.status_verified === false,
                            });
                            setNotice(dst.label);
                          } catch (err) {
                            setNotice(err instanceof Error ? err.message : String(err));
                          } finally {
                            resetAttestations();
                            setBusy(false);
                          }
                        }}
                        className="w-full py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] disabled:opacity-40 text-[12.5px] font-semibold text-white transition"
                      >
                        {t.publish}
                      </button>
                    </>
                  )}
                </div>
              </details>
            </>
          )}
        </div>
      </div>
    </aside>
  );
};
