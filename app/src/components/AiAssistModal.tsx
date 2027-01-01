import React, { useEffect, useRef, useState } from 'react';
import {
  Activity,
  Pause,
  Play,
  RefreshCw,
  Save,
  Scissors,
  Sliders,
  Sparkles,
  Square,
  X,
} from 'lucide-react';
import type {
  AudioAnalysisReport,
  DetectedSection,
  MasteringAdvice,
  SmartCutCandidate,
  TakeRecord,
} from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine, type TransportSnapshot } from '../lib/audio-engine';
import type { Lang } from '../i18n/strings';

interface AiAssistModalProps {
  open: boolean;
  lang: Lang;
  take: TakeRecord | null;
  onClose: () => void;
  onCutSaved: (takeId: string) => Promise<void>;
  onDerivedTakeCreated: (take: TakeRecord) => Promise<void>;
}

export const AiAssistModal: React.FC<AiAssistModalProps> = ({
  open,
  lang,
  take,
  onClose,
  onCutSaved,
  onDerivedTakeCreated,
}) => {
  const cs = lang === 'cs';
  const [tab, setTab] = useState<'analysis' | 'smartcut' | 'mastering'>('analysis');
  const [analysis, setAnalysis] = useState<AudioAnalysisReport | null>(null);
  const [sectionsDraft, setSectionsDraft] = useState<DetectedSection[]>([]);
  const [cutTarget, setCutTarget] = useState<15 | 30 | 60>(15);
  const [cutCandidates, setCutCandidates] = useState<SmartCutCandidate[]>([]);
  const [customStarts, setCustomStarts] = useState<Record<number, number>>({});
  const [advice, setAdvice] = useState<MasteringAdvice | null>(null);
  const [targetLufs, setTargetLufs] = useState(-16);
  const [voPocket, setVoPocket] = useState(false);
  const [warmthEq, setWarmthEq] = useState(false);
  const [fadeIn, setFadeIn] = useState(0.1);
  const [fadeOut, setFadeOut] = useState(0.5);
  const [previewPath, setPreviewPath] = useState<string | null>(null);
  const previewRequest = useRef(0);
  const previewFile = useRef<string | null>(null);
  const releasePreview = () => {
    const path = previewFile.current;
    previewFile.current = null;
    if (!path) return;
    audioEngine.releasePreview('B', mediaUrlFromPath(path));
    void desktopApi.discardMasteringPreview(path).catch(() => undefined);
  };
  useEffect(() => () => {
    previewRequest.current += 1;
    releasePreview();
  }, [open, take?.id]);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [transport, setTransport] = useState<TransportSnapshot>(() => audioEngine.snapshot());
  const stopPreviewRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    if (!open) return;
    return audioEngine.subscribe(setTransport);
  }, [open]);

  useEffect(() => {
    return () => {
      stopPreviewRef.current?.();
      stopPreviewRef.current = null;
    };
  }, []);

  useEffect(() => {
    if (!open) {
      stopPreviewRef.current?.();
      stopPreviewRef.current = null;
    }
  }, [open]);

  useEffect(() => {
    if (!open || !take) return;
    setError(null);
    setNotice(null);
    setPreviewPath(null);
    setCutCandidates([]);
    setAdvice(null);
    setAnalysis(null);
    void desktopApi
      .analyzeTakeAudio(take.id, false)
      .then((rep) => {
        setAnalysis(rep);
        setSectionsDraft(rep.detected_sections);
      })
      .catch((e) => setError(e instanceof Error ? e.message : String(e)));
  }, [open, take?.id]);

  if (!open || !take) return null;

  const runSmartCut = async (sec: 15 | 30 | 60) => {
    setCutTarget(sec);
    setBusy(true);
    setError(null);
    try {
      const list = await desktopApi.proposeSmartCuts(take.id, sec);
      setCutCandidates(list);
      const map: Record<number, number> = {};
      for (const c of list) map[c.rank] = c.start_sec;
      setCustomStarts(map);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const runMasteringAdvice = async (lufs = targetLufs) => {
    setBusy(true);
    setError(null);
    try {
      const adv = await desktopApi.analyzeMasteringAdvice(take.id, lufs);
      setAdvice(adv);
      setVoPocket(adv.recommended_vo_pocket);
      setWarmthEq(adv.recommended_warmth_eq);
      setFadeIn(adv.recommended_fade_in_sec);
      setFadeOut(adv.recommended_fade_out_sec);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Lokální AI asistence' : 'Local AI Assistance'}
    >
      <div className="w-full max-w-4xl max-h-[88vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3 border-b border-white/[0.07] flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-3">
            <Sparkles className="w-4 h-4 text-[#FF5A36]" />
            <div>
              <h2 className="text-[15px] font-semibold text-white">
                {cs ? 'Lokální analýza, Smart Cut a Mastering' : 'Local Analysis, Smart Cut & Mastering'}
              </h2>
              <div className="text-[11px] font-mono text-[#687283]">
                {cs ? take.title_cs : take.title_en} · local_dsp_v1 ({cs ? 'žádné audio neopouští počítač' : 'audio stays on device'})
              </div>
            </div>
          </div>
          <div className="flex items-center gap-1.5">
            {transport.hasAudio && (transport.isPlaying || transport.currentTime >= 0.05) && (
              <>
                <button
                  type="button"
                  onClick={() => audioEngine.toggle()}
                  className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.08] hover:bg-white/[0.15] text-[11px] text-white"
                  title={transport.isPlaying ? (cs ? 'Pozastavit' : 'Pause') : cs ? 'Pokračovat' : 'Resume'}
                >
                  {transport.isPlaying ? <Pause className="w-3 h-3" /> : <Play className="w-3 h-3 fill-white" />}
                  {transport.isPlaying ? (cs ? 'Pauza' : 'Pause') : cs ? 'Přehrát' : 'Play'}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    stopPreviewRef.current?.();
                    stopPreviewRef.current = null;
                    audioEngine.stop();
                  }}
                  className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.08] hover:bg-white/[0.15] text-[11px] text-[#C4CBD6] hover:text-white"
                  title={cs ? 'Zastavit' : 'Stop'}
                >
                  <Square className="w-3 h-3 fill-current" />
                  {cs ? 'Stop' : 'Stop'}
                </button>
              </>
            )}
            <button type="button" onClick={onClose} className="p-1.5 rounded hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white">
              <X className="w-4 h-4" />
            </button>
          </div>
        </header>

        <div className="px-5 pt-3 flex items-center gap-1 border-b border-white/[0.07] text-[12px]">
          {(
            [
              ['analysis', Activity, cs ? 'Analýza zvuku' : 'Audio Analysis'],
              ['smartcut', Scissors, 'Smart Cut'],
              ['mastering', Sliders, cs ? 'Asistent masteringu' : 'Mastering Assistant'],
            ] as const
          ).map(([id, Icon, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => {
                setTab(id);
                if (id === 'mastering' && !advice) void runMasteringAdvice();
                if (id === 'smartcut' && cutCandidates.length === 0) void runSmartCut(cutTarget);
              }}
              className={`flex items-center gap-1.5 px-3 py-2 border-b-2 font-medium transition ${
                tab === id ? 'border-[#FF5A36] text-white' : 'border-transparent text-[#687283] hover:text-white'
              }`}
            >
              <Icon className="w-3.5 h-3.5" /> {label}
            </button>
          ))}
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-4 text-[12.5px]">
          {error && <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/30 text-rose-300">{error}</div>}
          {notice && <div className="p-2.5 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-emerald-300">{notice}</div>}

          {tab === 'analysis' && (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-mono text-[#9AA3B2]">
                  {analysis
                    ? `method: ${analysis.method} · ${analysis.duration_sec.toFixed(1)}s @ ${analysis.sample_rate} Hz`
                    : (cs ? 'Analyzuji lokálně…' : 'Analyzing locally…')}
                </span>
                <button
                  type="button"
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      const rep = await desktopApi.analyzeTakeAudio(take.id, true);
                      setAnalysis(rep);
                      setSectionsDraft(rep.detected_sections);
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[11.5px] text-white"
                >
                  <RefreshCw className={`w-3 h-3 ${busy ? 'animate-spin' : ''}`} />
                  {cs ? 'Přepočítat' : 'Recompute'}
                </button>
              </div>

              {analysis && (
                <>
                  <div className="grid grid-cols-2 md:grid-cols-4 gap-3 font-mono">
                    <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                      <div className="text-[10.5px] text-[#687283]">{cs ? 'Naměřené BPM' : 'Measured BPM'}</div>
                      <div className="text-[18px] text-white font-bold">{analysis.estimated_bpm.toFixed(1)}</div>
                      <div className="text-[10.5px] text-[#9AA3B2]">{cs ? 'jistota' : 'conf'}: {Math.round(analysis.bpm_confidence * 100)}%</div>
                    </div>
                    <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                      <div className="text-[10.5px] text-[#687283]">{cs ? 'Odhadovaná tónina' : 'Estimated Key'}</div>
                      <div className="text-[18px] text-white font-bold">{analysis.estimated_key}</div>
                      <div className="text-[10.5px] text-[#9AA3B2]">{cs ? 'jistota' : 'conf'}: {Math.round(analysis.key_confidence * 100)}%</div>
                    </div>
                    <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                      <div className="text-[10.5px] text-[#687283]">{cs ? 'Úseky ticha' : 'Silence regions'}</div>
                      <div className="text-[18px] text-white font-bold">{analysis.silence_regions.length}</div>
                      <div className="text-[10.5px] text-[#9AA3B2]">&lt; -45 dBFS</div>
                    </div>
                    <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                      <div className="text-[10.5px] text-[#687283]">{cs ? 'Detekované doby' : 'Detected beats'}</div>
                      <div className="text-[18px] text-white font-bold">{analysis.beats_sec.length}</div>
                      <div className="text-[10.5px] text-[#9AA3B2]">local DSP</div>
                    </div>
                  </div>

                  {/* Energy curve */}
                  <div className="rounded-xl bg-[#090A0D] border border-white/[0.07] p-3 space-y-1.5">
                    <div className="text-[10.5px] font-mono text-[#687283]">
                      {cs ? 'Křivka energie v čase (měřeno po 0,5 s)' : 'Energy curve (0.5 s hop)'}
                    </div>
                    <div className="h-20 flex items-end gap-px">
                      {analysis.energy_curve.map((v, i) => (
                        <div
                          key={i}
                          className="flex-1 bg-gradient-to-t from-[#FF5A36]/70 to-[#FF8A3D] rounded-t-sm"
                          style={{ height: `${Math.max(4, Math.round(v * 100))}%` }}
                        />
                      ))}
                    </div>
                  </div>

                  {/* Editable detected sections (separate from intended prompt structure) */}
                  <div className="space-y-2">
                    <div className="flex items-center justify-between">
                      <h3 className="text-[12px] font-semibold text-white">
                        {cs ? 'Nalezené části (lze ručně upravit)' : 'Detected sections (editable)'}
                      </h3>
                      <button
                        type="button"
                        onClick={async () => {
                          await desktopApi.saveTakeAnalysis(take.id, {
                            ...analysis,
                            detected_sections: sectionsDraft,
                          });
                          setNotice(cs ? 'Úpravy sekcí uloženy.' : 'Section edits saved.');
                        }}
                        className="flex items-center gap-1 px-2.5 py-1 rounded bg-[#FF5A36] text-[11px] font-medium text-white"
                      >
                        <Save className="w-3 h-3" /> {cs ? 'Uložit úseky' : 'Save sections'}
                      </button>
                    </div>
                    <div className="space-y-1.5">
                      {sectionsDraft.map((sec, idx) => (
                        <div key={sec.id} className="flex items-center gap-2 flex-wrap px-3 py-2 rounded-lg bg-[#111318] border border-white/[0.06]">
                          <input
                            value={sec.label}
                            onChange={(e) =>
                              setSectionsDraft((prev) =>
                                prev.map((s, i) => (i === idx ? { ...s, label: e.target.value, source: 'manual' } : s)),
                              )
                            }
                            className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-[11.5px] text-white w-32"
                          />
                          <input
                            type="number"
                            step={0.5}
                            value={sec.start_sec}
                            onChange={(e) =>
                              setSectionsDraft((prev) =>
                                prev.map((s, i) => (i === idx ? { ...s, start_sec: Number(e.target.value) || 0, source: 'manual' } : s)),
                              )
                            }
                            className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-[11px] text-white w-20"
                          />
                          <span className="text-[#687283]">→</span>
                          <input
                            type="number"
                            step={0.5}
                            value={sec.end_sec}
                            onChange={(e) =>
                              setSectionsDraft((prev) =>
                                prev.map((s, i) => (i === idx ? { ...s, end_sec: Number(e.target.value) || 0, source: 'manual' } : s)),
                              )
                            }
                            className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-[11px] text-white w-20"
                          />
                          <span className="text-[10.5px] font-mono text-[#687283] ml-auto">
                            {sec.avg_energy_db.toFixed(1)} dB · {Math.round(sec.confidence * 100)}% · {sec.source}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                </>
              )}
            </div>
          )}

          {tab === 'smartcut' && (
            <div className="space-y-4">
              <div className="flex items-center gap-2">
                {([15, 30, 60] as const).map((sec) => (
                  <button
                    key={sec}
                    type="button"
                    onClick={() => void runSmartCut(sec)}
                    className={`px-3 py-1.5 rounded-lg font-mono text-[12px] border ${
                      cutTarget === sec
                        ? 'bg-[#FF5A36] border-[#FF5A36] text-white'
                        : 'bg-[#111318] border-white/[0.08] text-[#C4CBD6]'
                    }`}
                  >
                    {sec}s
                  </button>
                ))}
              </div>

              {cutCandidates.length === 0 ? (
                <div className="p-6 text-center rounded-xl bg-[#111318] border border-white/[0.07] text-[#9AA3B2]">
                  {cs
                    ? `Pro délku ${cutTarget}s nelze z této skladby (${take.duration_sec}s) vytvořit proveditelný výřez.`
                    : `Cannot propose a ${cutTarget}s cut from a ${take.duration_sec}s track.`}
                </div>
              ) : (
                <div className="space-y-2.5">
                  {cutCandidates.map((cand) => {
                    const start = customStarts[cand.rank] ?? cand.start_sec;
                    return (
                      <div key={cand.rank} className="rounded-xl bg-[#111318] border border-white/[0.08] p-3.5 flex items-center justify-between gap-3 flex-wrap">
                        <div className="space-y-1">
                          <div className="flex items-center gap-2 flex-wrap">
                            <span className="font-mono text-[#FF8A3D] font-bold">#{cand.rank}</span>
                            <span className="text-white font-medium">{cand.reason}</span>
                            {cand.beat_aligned && (
                              <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                                beat-aligned
                              </span>
                            )}
                            <span className="text-[10.5px] font-mono text-[#9AA3B2]">
                              score {Math.round(cand.score * 100)}%
                            </span>
                          </div>
                          <div className="flex items-center gap-2 text-[11px] font-mono text-[#9AA3B2]">
                            <span>start:</span>
                            <input
                              type="number"
                              step={0.5}
                              min={0}
                              max={Math.max(0, take.duration_sec - cand.duration_sec)}
                              value={start}
                              onChange={(e) => setCustomStarts((prev) => ({ ...prev, [cand.rank]: Math.max(0, Number(e.target.value) || 0) }))}
                              className="w-20 bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-0.5 text-white"
                            />
                            <span>s → {(start + cand.duration_sec).toFixed(1)}s</span>
                          </div>
                        </div>
                        <div className="flex items-center gap-2">
                          <button
                            type="button"
                            onClick={() => {
                              stopPreviewRef.current?.();
                              const endSec = start + cand.duration_sec;
                              const url = mediaUrlFromPath(take.file_path);
                              audioEngine.loadSlot('A', url, `${take.title_cs} (Smart #${cand.rank})`, take.duration_sec);
                              audioEngine.selectSlot('A');
                              audioEngine.seek(start);
                              const unsub = audioEngine.subscribe((snap) => {
                                if (snap.activeSlot !== 'A' || !snap.isPlaying) return;
                                if (snap.currentTime >= endSec - 0.05) {
                                  audioEngine.pause();
                                  unsub();
                                  stopPreviewRef.current = null;
                                }
                              });
                              stopPreviewRef.current = unsub;
                              void audioEngine.play();
                            }}
                            className="flex items-center gap-1 px-2.5 py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white text-[11.5px]"
                          >
                            <Play className="w-3 h-3 fill-white" /> {cs ? 'Přehrát' : 'Preview'}
                          </button>
                          <button
                            type="button"
                            disabled={!transport.hasAudio || !transport.isPlaying}
                            onClick={() => audioEngine.pause()}
                            className="flex items-center gap-1 px-2 py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] disabled:opacity-35 text-white text-[11.5px]"
                            title={cs ? 'Pozastavit' : 'Pause'}
                          >
                            <Pause className="w-3 h-3" />
                          </button>
                          <button
                            type="button"
                            disabled={!transport.hasAudio || (!transport.isPlaying && transport.currentTime < 0.05)}
                            onClick={() => {
                              stopPreviewRef.current?.();
                              stopPreviewRef.current = null;
                              audioEngine.stop();
                            }}
                            className="flex items-center gap-1 px-2 py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] disabled:opacity-35 text-[#C4CBD6] hover:text-white text-[11.5px]"
                            title={cs ? 'Zastavit' : 'Stop'}
                          >
                            <Square className="w-3 h-3 fill-current" />
                          </button>
                          <button
                            type="button"
                            disabled={busy}
                            onClick={async () => {
                              setBusy(true);
                              try {
                                await desktopApi.createSocialCut({
                                  parent_take_id: take.id,
                                  label: `Smart ${cand.duration_sec}s #${cand.rank}`,
                                  start_sec: start,
                                  duration_sec: cand.duration_sec,
                                });
                                await onCutSaved(take.id);
                                setNotice(cs ? 'Smart Cut uložen jako nový výřez.' : 'Smart Cut saved.');
                              } catch (e) {
                                setError(e instanceof Error ? e.message : String(e));
                              } finally {
                                setBusy(false);
                              }
                            }}
                            className="px-3 py-1.5 rounded bg-[#FF5A36] hover:bg-[#FF6E4E] text-white text-[11.5px] font-medium"
                          >
                            {cs ? 'Uložit výřez' : 'Save Cut'}
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {tab === 'mastering' && (
            <div className="space-y-4">
              <div className="flex items-center gap-3 flex-wrap">
                <label className="flex items-center gap-2 text-[#9AA3B2]">
                  {cs ? 'Cílová hlasitost:' : 'Target loudness:'}
                  <select
                    value={targetLufs}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      setTargetLufs(v);
                      void runMasteringAdvice(v);
                    }}
                    className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                  >
                    <option value={-14}>-14 LUFS (YouTube)</option>
                    <option value={-16}>-16 LUFS (Social)</option>
                    <option value={-18}>-18 LUFS (Podcast)</option>
                  </select>
                </label>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void runMasteringAdvice()}
                  className="px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-[11.5px] text-white"
                >
                  {cs ? 'Znovu vyhodnotit' : 'Re-analyze'}
                </button>
              </div>

              {advice && (
                <>
                  <div className="space-y-1.5">
                    {advice.issues.length === 0 ? (
                      <div className="p-3 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-emerald-300">
                        {cs ? 'Žádné zásadní problémy nebyly nalezeny.' : 'No major mastering issues detected.'}
                      </div>
                    ) : (
                      advice.issues.map((iss) => (
                        <div
                          key={iss.code}
                          className={`p-3 rounded-lg border text-[12px] ${
                            iss.severity === 'critical'
                              ? 'bg-rose-500/12 border-rose-500/30 text-rose-300'
                              : iss.severity === 'warn'
                                ? 'bg-amber-500/12 border-amber-500/30 text-amber-300'
                                : 'bg-sky-500/10 border-sky-500/30 text-sky-200'
                          }`}
                        >
                          {cs ? iss.explanation_cs : iss.explanation_en}
                        </div>
                      ))
                    )}
                  </div>

                  <div className="rounded-xl bg-[#111318] border border-white/[0.08] p-4 flex items-center gap-4 flex-wrap text-[12px]">
                    <label className="flex items-center gap-1.5 text-[#C4CBD6] cursor-pointer">
                      <input type="checkbox" checked={voPocket} onChange={(e) => setVoPocket(e.target.checked)} className="accent-[#FF5A36]" />
                      VO Pocket EQ
                    </label>
                    <label className="flex items-center gap-1.5 text-[#C4CBD6] cursor-pointer">
                      <input type="checkbox" checked={warmthEq} onChange={(e) => setWarmthEq(e.target.checked)} className="accent-[#FF5A36]" />
                      Warmth Low-Shelf
                    </label>
                    <label className="flex items-center gap-1 text-[#9AA3B2]">
                      Fade In:
                      <input type="number" step={0.1} min={0} max={3} value={fadeIn} onChange={(e) => setFadeIn(Number(e.target.value) || 0)} className="w-16 bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-0.5 font-mono text-white" />
                    </label>
                    <label className="flex items-center gap-1 text-[#9AA3B2]">
                      Fade Out:
                      <input type="number" step={0.1} min={0} max={5} value={fadeOut} onChange={(e) => setFadeOut(Number(e.target.value) || 0)} className="w-16 bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-0.5 font-mono text-white" />
                    </label>
                  </div>

                  <div className="flex items-center gap-2 flex-wrap">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={async () => {
                        setBusy(true);
                        setError(null);
                        try {
                          const request = ++previewRequest.current;
                          const tmpPath = await desktopApi.renderMasteringPreview({
                            take_id: take.id,
                            target_lufs: targetLufs,
                            voiceover_pocket: voPocket,
                            warmth_eq: warmthEq,
                            fade_in_sec: fadeIn,
                            fade_out_sec: fadeOut,
                          });
                          if (request !== previewRequest.current) {
                            await desktopApi.discardMasteringPreview(tmpPath);
                            return;
                          }
                          releasePreview();
                          previewFile.current = tmpPath;
                          setPreviewPath(tmpPath);
                          const origUrl = mediaUrlFromPath(take.file_path);
                          const prevUrl = mediaUrlFromPath(tmpPath);
                          audioEngine.loadSlot('A', origUrl, 'Original (A)', take.duration_sec, advice.current_lufs);
                          audioEngine.loadSlot('B', prevUrl, 'Master Preview (B)', take.duration_sec, targetLufs);
                          audioEngine.selectSlot('B');
                          await audioEngine.play();
                          setNotice(
                            cs
                              ? 'Hlasitostně vyrovnané A/B připraveno: Slot A = originál, Slot B = náhled masteru.'
                              : 'Loudness-matched A/B ready: Slot A = original, Slot B = master preview.',
                          );
                        } catch (e) {
                          setError(e instanceof Error ? e.message : String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                      className="px-3.5 py-2 rounded-lg bg-white/[0.08] hover:bg-white/[0.15] text-white font-medium"
                    >
                      {cs ? 'Vygenerovat A/B náhled (bez uložení)' : 'Generate A/B Preview (unsaved)'}
                    </button>
                    <button
                      type="button"
                      disabled={busy || !previewPath}
                      onClick={async () => {
                        setBusy(true);
                        setError(null);
                        try {
                          const created = await desktopApi.applyMasteringChain({
                            take_id: take.id,
                            target_lufs: targetLufs,
                            voiceover_pocket: voPocket,
                            warmth_eq: warmthEq,
                            fade_in_sec: fadeIn,
                            fade_out_sec: fadeOut,
                          });
                          await onDerivedTakeCreated(created);
                          setNotice(cs ? 'Potvrzená master verze uložena jako nová skladba.' : 'Confirmed master saved as a new take.');
                        } catch (e) {
                          setError(e instanceof Error ? e.message : String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                      className="px-3.5 py-2 rounded-lg bg-[#FF5A36] hover:bg-[#FF6E4E] text-white font-semibold disabled:opacity-40"
                    >
                      {cs ? 'Potvrdit a uložit novou verzi' : 'Confirm & Save New Version'}
                    </button>
                  </div>
                </>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
