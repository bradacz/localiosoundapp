import React, { useEffect, useState } from 'react';
import { Anchor, ChevronDown, Download, Film, FolderOpen, Layers, LogIn, Play, Repeat, Scissors, ShieldAlert, SlidersHorizontal, Sparkles, Trash2, Upload, Wand2 } from 'lucide-react';
import { LIBRARY_GENRES, providerPublicLibraryEligibility } from '../lib/catalog';
import type { AccountOverview, AudioQaReport, StemFileOutput, StyleMatchReport, TakeCutRecord, TakeRecord } from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine } from '../lib/audio-engine';
import { WaveformCanvas } from './WaveformCanvas';
import { VideoMixPanel } from './VideoMixPanel';
import { STRINGS, type Lang } from '../i18n/strings';

interface InspectorPanelProps {
  lang: Lang;
  take: TakeRecord | null;
  cuts: TakeCutRecord[];
  account: AccountOverview | null;
  pinnedVideoDuration: number | null;
  onPinVideoDuration: (dur: number | null) => void;
  onSaveMeta: (args: {
    id: string;
    title_en: string;
    title_cs: string;
    genre: string;
    mood: string;
    tags: string[];
    voiceover_safe: boolean;
  }) => Promise<void>;
  onSuggestMeta: (take: TakeRecord) => Promise<{ title_en: string; title_cs: string; genre: string; mood: string; tags: string[] }>;
  onCreateCut: (args: { parent_take_id: string; label: string; start_sec: number; duration_sec: number }) => Promise<void>;
  onDeleteCut: (cutId: string) => Promise<void>;
  onDeleteTake: (takeId: string) => Promise<void>;
  onExtractStyleDna: (takeId: string) => Promise<void>;
  onDerivedTakeCreated: (take: TakeRecord) => Promise<void>;
  onOpenAccount: () => void;
  onPublish: (args: {
    take_id: string;
    cut_id?: string | null;
    target_visibility: 'project_private' | 'social_library';
    attest_ai: boolean;
    attest_copyright: boolean;
    attest_license: boolean;
  }) => Promise<void>;
}

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  lang,
  take,
  cuts,
  account,
  pinnedVideoDuration,
  onPinVideoDuration,
  onSaveMeta,
  onSuggestMeta,
  onCreateCut,
  onDeleteCut,
  onDeleteTake,
  onExtractStyleDna,
  onDerivedTakeCreated,
  onOpenAccount,
  onPublish,
}) => {
  const t = STRINGS[lang];
  const [tab, setTab] = useState<'detail' | 'mix'>('detail');
  const [titleEn, setTitleEn] = useState('');
  const [titleCs, setTitleCs] = useState('');
  const [genre, setGenre] = useState('cinematic');
  const [mood, setMood] = useState('warm');
  const [tagsText, setTagsText] = useState('');
  const [voiceoverSafe, setVoiceoverSafe] = useState(true);
  const [targetVisibility, setTargetVisibility] = useState<'project_private' | 'social_library'>('project_private');
  const [attestAi, setAttestAi] = useState(true);
  const [attestCopyright, setAttestCopyright] = useState(true);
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
  const [masterLufs, setMasterLufs] = useState(-16);
  const [voPocket, setVoPocket] = useState(true);
  const [warmthEq, setWarmthEq] = useState(false);
  const [stems, setStems] = useState<StemFileOutput[]>([]);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!take) return;
    setTitleEn(take.title_en);
    setTitleCs(take.title_cs);
    setGenre(take.genre);
    setMood(take.mood);
    setTagsText(take.tags.join(', '));
    setVoiceoverSafe(take.voiceover_safe);
    setCutStart(0);
    setConfirmDelete(false);
    setCutDuration(Math.min(30, take.duration_sec));
    setInpaintStart(Math.min(2, Math.max(0, take.duration_sec - 2)));
    setInpaintEnd(Math.min(take.duration_sec, Math.max(4, Math.round(take.duration_sec * 0.45))));
    setStems([]);
    setNotice(null);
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

  const eligiblePublic = take
    ? providerPublicLibraryEligibility(take.provider_origin) === 'eligible_for_public_library'
    : false;
  const canDirectPublish = Boolean(
    account?.contributorTrust.canDirectPublish ||
      account?.user.role === 'curator' ||
      account?.user.role === 'superadmin',
  );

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
            pinnedVideoDuration={pinnedVideoDuration}
            onPinVideoDuration={onPinVideoDuration}
          />
        </div>
        <div className={tab === 'detail' ? 'block space-y-4' : 'hidden'}>
        {notice && (
          <div className="flex items-center justify-between gap-2 text-[11.5px] text-[#FF8A3D] bg-[#FF5A36]/10 border border-[#FF5A36]/25 rounded-md px-2.5 py-1.5">
            <span className="min-w-0 break-words">{notice}</span>
            <button type="button" onClick={() => setNotice(null)} className="text-[#9AA3B2] hover:text-white shrink-0">
              ×
            </button>
          </div>
        )}
        {!take ? (
          <div className="text-[12.5px] text-[#687283] py-8 text-center">
            {lang === 'cs' ? 'Vyberte skladbu pro zobrazení detailů.' : 'Select a take to inspect details.'}
          </div>
        ) : (
          <>
            {/* Metadata Editor */}
            <section className="space-y-2.5">
              <div className="flex items-center justify-between">
                <h2 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                  Metadata
                </h2>
                <button
                  type="button"
                  onClick={async () => {
                    setBusy(true);
                    try {
                      const s = await onSuggestMeta(take);
                      setTitleEn(s.title_en);
                      setTitleCs(s.title_cs);
                      setGenre(s.genre);
                      setMood(s.mood);
                      setTagsText(s.tags.join(', '));
                    } finally {
                      setBusy(false);
                    }
                  }}
                  disabled={busy}
                  className="flex items-center gap-1 text-[11px] text-[#FF8A3D] hover:text-white disabled:opacity-40"
                >
                  <Sparkles className="w-3 h-3" /> {t.suggestMetadata}
                </button>
              </div>

              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Název (EN)' : 'Title (EN)'}</span>
                <input
                  value={titleEn}
                  onChange={(e) => setTitleEn(e.target.value)}
                  className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12.5px] text-white focus:outline-none focus:border-[#FF5A36]/60"
                />
              </label>

              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Název (CS)' : 'Title (CS)'}</span>
                <input
                  value={titleCs}
                  onChange={(e) => setTitleCs(e.target.value)}
                  className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12.5px] text-white focus:outline-none focus:border-[#FF5A36]/60"
                />
              </label>

              <div className="grid grid-cols-2 gap-2">
                <label>
                  <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Žánr' : 'Genre'}</span>
                  <select
                    value={genre}
                    onChange={(e) => setGenre(e.target.value)}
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
                  <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Nálada' : 'Mood'}</span>
                  <input
                    value={mood}
                    onChange={(e) => setMood(e.target.value)}
                    className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1.5 text-[12px] text-white"
                  />
                </label>
              </div>

              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Tagy' : 'Tags'}</span>
                <input
                  value={tagsText}
                  onChange={(e) => setTagsText(e.target.value)}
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
                    setBusy(true);
                    try {
                      await onSaveMeta({
                        id: take.id,
                        title_en: titleEn,
                        title_cs: titleCs,
                        genre,
                        mood,
                        tags: tagsText.split(',').map((s) => s.trim()).filter(Boolean),
                        voiceover_safe: voiceoverSafe,
                      });
                      setNotice(lang === 'cs' ? 'Metadata uložena.' : 'Metadata saved.');
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="flex-1 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] font-medium text-white transition"
                >
                  {lang === 'cs' ? 'Uložit metadata' : 'Save metadata'}
                </button>
                {take.file_path && (
                  <>
                    <button
                      type="button"
                      title={lang === 'cs' ? 'Zobrazit ve složce' : 'Show in folder'}
                      onClick={() => void desktopApi.revealInFinder(take.file_path!)}
                      className="px-2 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[#9AA3B2] hover:text-white"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      title={lang === 'cs' ? 'Exportovat kopii do Stažených' : 'Export copy to Downloads'}
                      onClick={async () => {
                        try {
                          const dst = await desktopApi.exportTakeCopy(take.id);
                          setNotice(lang === 'cs' ? `Exportováno: ${dst}` : `Exported: ${dst}`);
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
                      {lang === 'cs' ? 'Smazat?' : 'Delete?'}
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
                    title={lang === 'cs' ? 'Smazat pokus' : 'Delete take'}
                    onClick={() => setConfirmDelete(true)}
                    className="px-2 py-1.5 rounded-md bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/25 text-rose-300"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
            </section>

            {/* Social Cut Creator for longer tracks */}
            {take.duration_sec > 15 && (
              <section className="pt-3 border-t border-white/[0.07] space-y-2.5">
                <div className="flex items-center justify-between">
                  <h2 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283] flex items-center gap-1.5">
                    <Scissors className="w-3 h-3" /> Social Cut
                  </h2>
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

                <div className="bg-[#090A0D] border border-white/[0.06] rounded-lg p-1.5">
                  <WaveformCanvas
                    peaksHex={take.peaks_hex}
                    height={38}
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
                        setNotice(lang === 'cs' ? 'Social Cut vytvořen.' : 'Social Cut created.');
                      } catch (err) {
                        setNotice(err instanceof Error ? err.message : String(err));
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="px-2.5 py-1 rounded bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 text-[#FF8A3D] disabled:opacity-40"
                  >
                    + {lang === 'cs' ? 'Vytvořit cut' : 'Create cut'}
                  </button>
                </div>

                {cuts.length > 0 && (
                  <div className="space-y-1.5">
                    {cuts.map((c) => (
                      <div
                        key={c.id}
                        className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded bg-[#111318] border border-white/[0.06] text-[11.5px]"
                      >
                        <div className="flex items-center gap-2 min-w-0">
                          <button
                            type="button"
                            onClick={() => {
                              const url = mediaUrlFromPath(c.file_path);
                              audioEngine.loadSlot('A', url, `${take.title_cs} (${c.label})`, c.duration_sec);
                              audioEngine.selectSlot('A');
                              void audioEngine.play();
                            }}
                            className="w-5 h-5 rounded-full bg-[#FF5A36] text-white flex items-center justify-center shrink-0"
                            title="Play cut"
                          >
                            <Play className="w-2.5 h-2.5 ml-0.5 fill-white" />
                          </button>
                          <span className="text-white truncate">
                            {c.label} <span className="font-mono text-[#687283]">({c.start_sec}s)</span>
                          </span>
                        </div>
                        <div className="flex items-center gap-1 shrink-0">
                          {c.published_track_id ? (
                            <span className="font-mono text-[10px] text-sky-300">✓ Cloud</span>
                          ) : (
                            <button
                              type="button"
                              disabled={busy || !attestAi || !attestCopyright}
                              onClick={async () => {
                                setBusy(true);
                                try {
                                  await onPublish({
                                    take_id: take.id,
                                    cut_id: c.id,
                                    target_visibility: targetVisibility,
                                    attest_ai: attestAi,
                                    attest_copyright: attestCopyright,
                                    attest_license: attestLicense,
                                  });
                                  setNotice(lang === 'cs' ? 'Social Cut nahrán do knihovny.' : 'Social Cut uploaded.');
                                } catch (err) {
                                  setNotice(err instanceof Error ? err.message : String(err));
                                } finally {
                                  setBusy(false);
                                }
                              }}
                              className="p-1 rounded bg-[#FF5A36]/15 hover:bg-[#FF5A36]/30 text-[#FF8A3D]"
                              title={lang === 'cs' ? 'Nahrát cut' : 'Upload cut'}
                            >
                              <Upload className="w-3 h-3" />
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => void onDeleteCut(c.id)}
                            className="p-1 rounded bg-rose-500/10 hover:bg-rose-500/20 text-rose-300"
                            title={lang === 'cs' ? 'Smazat cut' : 'Delete cut'}
                          >
                            <Trash2 className="w-3 h-3" />
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            )}

            {/* QA & Style Drift Summary */}
            {styleMatch && (
              <section className="pt-3 border-t border-white/[0.07] space-y-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283] flex items-center justify-between">
                  <span>{lang === 'cs' ? 'Shoda se stylem projektu' : 'Style Drift Check'}</span>
                  <span
                    className={`font-mono ${
                      styleMatch.status === 'locked'
                        ? 'text-emerald-400'
                        : styleMatch.status === 'drift'
                          ? 'text-amber-400'
                          : 'text-rose-400'
                    }`}
                  >
                    {styleMatch.score_pct}%
                  </span>
                </h2>
                <div className="bg-[#111318] border border-white/[0.06] rounded-lg p-2.5 text-[11px] font-mono space-y-1 text-[#9AA3B2]">
                  <div>
                    Key: {styleMatch.estimated_key} (target {styleMatch.target_key})
                  </div>
                  <div>
                    BPM Δ: {styleMatch.bpm_delta} · LUFS Δ: {styleMatch.loudness_delta > 0 ? `+${styleMatch.loudness_delta}` : styleMatch.loudness_delta}
                  </div>
                  {styleMatch.warnings.map((w) => (
                    <div key={w} className="text-amber-300">
                      • {w}
                    </div>
                  ))}
                </div>
              </section>
            )}

            {/* Studio Audio Tools: Style Anchor, Inpainting, Extend, Seamless Loop, Mastering, Stems */}
            <details className="group pt-3 border-t border-white/[0.07]">
              <summary className="cursor-pointer list-none flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-[#687283] hover:text-[#9AA3B2] transition">
                <span className="flex items-center gap-1.5">
                  <SlidersHorizontal className="w-3 h-3" />
                  {lang === 'cs' ? 'Audio nástroje (Extend, Inpaint, Stemy)' : 'Audio Tools (Extend, Inpaint, Stems)'}
                </span>
                <ChevronDown className="w-3.5 h-3.5 transition-transform group-open:rotate-180" />
              </summary>

              <div className="mt-2.5 space-y-3 text-[11.5px]">
                <button
                  type="button"
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      await onExtractStyleDna(take.id);
                      setNotice(lang === 'cs' ? 'Styl uložen jako Style DNA projektu.' : 'Saved as Project Style DNA.');
                    } catch (e) {
                      setNotice(e instanceof Error ? e.message : String(e));
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="w-full flex items-center justify-center gap-1.5 py-1.5 rounded-md bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/35 text-emerald-300 disabled:opacity-40"
                >
                  <Anchor className="w-3.5 h-3.5" />
                  {lang === 'cs' ? 'Uložit jako Style DNA projektu' : 'Save as Project Style DNA'}
                </button>

                {/* Inpainting */}
                <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] space-y-2">
                  <div className="font-medium text-white flex items-center gap-1.5">
                    <Wand2 className="w-3.5 h-3.5 text-[#FF8A3D]" />
                    {lang === 'cs' ? 'Přegenerovat úsek (Inpainting)' : 'Regenerate Section (Inpaint)'}
                  </div>
                  <div className="bg-[#090A0D] border border-white/[0.05] rounded p-1">
                    <WaveformCanvas
                      peaksHex={take.peaks_hex}
                      height={30}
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
                      <span className="text-[#687283]">Od (s)</span>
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
                      <span className="text-[#687283]">Do (s)</span>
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
                    placeholder={lang === 'cs' ? 'Co změnit v úseku…' : 'What to change in this span…'}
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
                        setNotice(lang === 'cs' ? 'Vytvořena verze s přegenerovaným úsekem.' : 'Inpainted take created.');
                      } catch (e) {
                        setNotice(e instanceof Error ? e.message : String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="w-full py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                  >
                    {lang === 'cs' ? 'Přegenerovat úsek' : 'Apply Inpaint'}
                  </button>
                </div>

                {/* Extend & Outro */}
                <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] space-y-2">
                  <div className="font-medium text-white">
                    {lang === 'cs' ? 'Prodloužit / Čisté Outro' : 'Extend / Resolve Outro'}
                  </div>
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
                      placeholder={lang === 'cs' ? 'Směr pokračování…' : 'Continuation note…'}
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
                          setNotice(lang === 'cs' ? `Prodlouženo o +${extendSec}s.` : `Extended by +${extendSec}s.`);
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
                          setNotice(lang === 'cs' ? 'Přidáno čisté outro.' : 'Resolving outro created.');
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
                          setNotice(lang === 'cs' ? 'Bezešvá smyčka vytvořena.' : 'Seamless loop created.');
                        } catch (e) {
                          setNotice(e instanceof Error ? e.message : String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                      className="px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                    >
                      {lang === 'cs' ? 'Vytvořit' : 'Create'}
                    </button>
                  </div>
                </div>

                {/* Mastering & Voice-over Pocket */}
                <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] space-y-2">
                  <div className="font-medium text-white">
                    {lang === 'cs' ? 'Mastering & Voice-over Pocket' : 'Mastering & Voice-over Pocket'}
                  </div>
                  <div className="flex items-center gap-2 flex-wrap">
                    <select
                      value={masterLufs}
                      onChange={(e) => setMasterLufs(Number(e.target.value))}
                      className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-white font-mono"
                    >
                      <option value={-14}>-14 LUFS</option>
                      <option value={-16}>-16 LUFS</option>
                      <option value={-18}>-18 LUFS</option>
                    </select>
                    <label className="flex items-center gap-1 text-[#C4CBD6] cursor-pointer">
                      <input type="checkbox" checked={voPocket} onChange={(e) => setVoPocket(e.target.checked)} className="accent-[#FF5A36]" />
                      VO EQ
                    </label>
                    <label className="flex items-center gap-1 text-[#C4CBD6] cursor-pointer">
                      <input type="checkbox" checked={warmthEq} onChange={(e) => setWarmthEq(e.target.checked)} className="accent-[#FF5A36]" />
                      Warmth
                    </label>
                  </div>
                  <button
                    type="button"
                    disabled={busy || !take.file_path}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        const created = await desktopApi.applyMasteringChain({
                          take_id: take.id,
                          target_lufs: masterLufs,
                          voiceover_pocket: voPocket,
                          warmth_eq: warmthEq,
                        });
                        await onDerivedTakeCreated(created);
                        setNotice(lang === 'cs' ? 'Master verze vytvořena.' : 'Mastered take created.');
                      } catch (e) {
                        setNotice(e instanceof Error ? e.message : String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="w-full py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                  >
                    {lang === 'cs' ? 'Aplikovat Mastering' : 'Apply Mastering'}
                  </button>
                </div>

                {/* Stem Separation */}
                <div className="p-2.5 rounded-lg bg-[#111318] border border-white/[0.06] space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="font-medium text-white flex items-center gap-1.5">
                      <Layers className="w-3.5 h-3.5 text-[#FF8A3D]" />
                      {lang === 'cs' ? 'Stemy (Oddělení stop)' : 'Stem Separation'}
                    </span>
                    <button
                      type="button"
                      disabled={busy || !take.file_path}
                      onClick={async () => {
                        setBusy(true);
                        try {
                          const list = await desktopApi.separateTakeStems(take.id);
                          setStems(list);
                          setNotice(lang === 'cs' ? 'Stemy vytvořeny (4 stopy).' : '4 stems created.');
                        } catch (e) {
                          setNotice(e instanceof Error ? e.message : String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                      className="px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
                    >
                      {lang === 'cs' ? 'Oddělit' : 'Split'}
                    </button>
                  </div>
                  {stems.length > 0 && (
                    <div className="space-y-1">
                      {stems.map((st) => (
                        <div key={st.stem_kind} className="flex items-center justify-between px-2 py-1 rounded bg-[#090A0D] border border-white/[0.06]">
                          <span className="text-[#C4CBD6] truncate">{st.label}</span>
                          <div className="flex items-center gap-1 shrink-0">
                            <button
                              type="button"
                              onClick={() => {
                                const url = mediaUrlFromPath(st.file_path);
                                audioEngine.loadSlot('A', url, `${take.title_cs} · ${st.label}`, st.duration_sec);
                                audioEngine.selectSlot('A');
                                void audioEngine.play();
                              }}
                              className="p-1 rounded bg-[#FF5A36] text-white"
                              title="Play stem"
                            >
                              <Play className="w-2.5 h-2.5 fill-white" />
                            </button>
                            <button
                              type="button"
                              onClick={() => void desktopApi.revealInFinder(st.file_path)}
                              className="p-1 rounded bg-white/[0.06] text-[#9AA3B2] hover:text-white"
                              title={lang === 'cs' ? 'Zobrazit ve složce' : 'Show in folder'}
                            >
                              <FolderOpen className="w-2.5 h-2.5" />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </details>

            {/* QA Summary */}
            {qa && (
              <section className="pt-3 border-t border-white/[0.07] space-y-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">QA</h2>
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
              </section>
            )}

            {/* Publish to Library (optional, collapsed by default) */}
            <details className="group pt-3 border-t border-white/[0.07]">
              <summary className="cursor-pointer list-none flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-[#687283] hover:text-[#9AA3B2] transition">
                <span className="flex items-center gap-1.5">
                  <Upload className="w-3 h-3" />
                  {lang === 'cs' ? 'Nahrát do cloud knihovny (volitelné)' : 'Upload to cloud library (optional)'}
                </span>
                <ChevronDown className="w-3.5 h-3.5 transition-transform group-open:rotate-180" />
              </summary>

              <div className="mt-2.5 space-y-2.5">
              {!account ? (
                <div className="p-3 rounded-lg bg-[#111318] border border-white/[0.07] space-y-2.5">
                  <p className="text-[11.5px] text-[#9AA3B2]">
                    {lang === 'cs'
                      ? 'Skladby můžete používat a exportovat čistě lokálně. Pro volitelné nahrání do soukromé nebo veřejné cloud knihovny se přihlaste v Nastavení.'
                      : 'You can use and export tracks purely locally. Sign in in Settings to optionally upload to your private or public cloud library.'}
                  </p>
                  <button
                    type="button"
                    onClick={onOpenAccount}
                    className="w-full flex items-center justify-center gap-1.5 py-2 rounded-lg bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 border border-[#FF5A36]/40 text-[12px] font-medium text-[#FF8A3D] transition"
                  >
                    <LogIn className="w-3.5 h-3.5" />
                    {lang === 'cs' ? 'Přihlásit se v Nastavení' : 'Sign in in Settings'}
                  </button>
                </div>
              ) : (
                <>
              <div className="space-y-1.5 text-[12px]">
                <label className="flex items-start gap-2 cursor-pointer p-2 rounded-lg bg-[#111318] border border-white/[0.07]">
                  <input
                    type="radio"
                    checked={targetVisibility === 'project_private'}
                    onChange={() => setTargetVisibility('project_private')}
                    className="mt-0.5 accent-[#FF5A36]"
                  />
                  <div>
                    <div className="text-white font-medium">{t.privateLibrary}</div>
                    <div className="text-[11px] text-[#687283]">
                      {lang === 'cs' ? 'Vidíte pouze vy ve svém účtu.' : 'Visible only in your account.'}
                    </div>
                  </div>
                </label>

                <label className="flex items-start gap-2 cursor-pointer p-2 rounded-lg bg-[#111318] border border-white/[0.07]">
                  <input
                    type="radio"
                    checked={targetVisibility === 'social_library'}
                    onChange={() => setTargetVisibility('social_library')}
                    className="mt-0.5 accent-[#FF5A36]"
                  />
                  <div>
                    <div className="text-white font-medium">{t.publicLibrary}</div>
                    <div className="text-[11px] text-[#687283]">
                      {canDirectPublish
                        ? lang === 'cs'
                          ? 'Publikuje se ihned (10+ kurátorských schválení).'
                          : 'Publishes directly (10+ curator approvals).'
                        : lang === 'cs'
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
                    {lang === 'cs'
                      ? `Provider '${take.provider_origin}' je licenčně omezen pouze pro soukromou knihovnu.`
                      : `Provider '${take.provider_origin}' is restricted to private library uploads.`}
                  </span>
                </div>
              )}

              <div className="space-y-1.5 text-[11.5px] text-[#9AA3B2]">
                <label className="flex items-center gap-2 cursor-pointer">
                  <input type="checkbox" checked={attestAi} onChange={(e) => setAttestAi(e.target.checked)} className="accent-[#FF5A36]" />
                  <span>{lang === 'cs' ? 'Potvrzuji AI generovaný původ' : 'Attest AI-generated audio'}</span>
                </label>
                <label className="flex items-center gap-2 cursor-pointer">
                  <input type="checkbox" checked={attestCopyright} onChange={(e) => setAttestCopyright(e.target.checked)} className="accent-[#FF5A36]" />
                  <span>{lang === 'cs' ? 'Bez cizích autorských děl' : 'No third-party copyright'}</span>
                </label>
                {targetVisibility === 'social_library' && (
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input type="checkbox" checked={attestLicense} onChange={(e) => setAttestLicense(e.target.checked)} className="accent-[#FF5A36]" />
                    <span>{lang === 'cs' ? 'Uděluji licenci pro Social Library' : 'Grant Social Library license'}</span>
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
                    await onPublish({
                      take_id: take.id,
                      target_visibility: targetVisibility,
                      attest_ai: attestAi,
                      attest_copyright: attestCopyright,
                      attest_license: attestLicense,
                    });
                    setNotice(lang === 'cs' ? 'Skladba úspěšně nahrána.' : 'Track uploaded successfully.');
                  } catch (err) {
                    setNotice(err instanceof Error ? err.message : String(err));
                  } finally {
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
