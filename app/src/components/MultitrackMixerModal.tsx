import React, { useEffect, useRef, useState } from 'react';
import {
  Download,
  Play,
  Save,
  SlidersHorizontal,
  Square,
  Wand2,
  X,
} from 'lucide-react';
import type {
  DawExportPlanItem,
  MixerChannel,
  MixerState,
  StemFileOutput,
  TakeRecord,
} from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface MultitrackMixerModalProps {
  open: boolean;
  lang: Lang;
  sessionId: string;
  sessionTitle: string;
  parentTake: TakeRecord | null;
  initialStems?: StemFileOutput[];
  sessionTakes: TakeRecord[];
  onClose: () => void;
  onRenderedTake: (take: TakeRecord) => Promise<void>;
}

export const MultitrackMixerModal: React.FC<MultitrackMixerModalProps> = ({
  open,
  lang,
  sessionId,
  sessionTitle,
  parentTake,
  initialStems = [],
  sessionTakes,
  onClose,
  onRenderedTake,
}) => {
  const cs = lang === 'cs';
  const [channels, setChannels] = useState<MixerChannel[]>([]);
  const [masterGainDb, setMasterGainDb] = useState(0);
  const [peaksById, setPeaksById] = useState<Record<string, number>>({});
  const [masterPeak, setMasterPeak] = useState(-96);
  const [isPlaying, setIsPlaying] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // DAW export drawer
  const [showDaw, setShowDaw] = useState(false);
  const [dawTemplate, setDawTemplate] = useState('{project}_{track}_{role}_{bpm}bpm');
  const [dawIncludeMix, setDawIncludeMix] = useState(true);
  const [dawOutputDir, setDawOutputDir] = useState('');
  const [dawPreview, setDawPreview] = useState<DawExportPlanItem[]>([]);

  const ctxRef = useRef<AudioContext | null>(null);
  const masterGainRef = useRef<GainNode | null>(null);
  const sourcesRef = useRef<AudioBufferSourceNode[]>([]);
  const channelNodesRef = useRef<
    Record<
      string,
      {
        low: BiquadFilterNode;
        mid: BiquadFilterNode;
        high: BiquadFilterNode;
        pan: StereoPannerNode;
        gain: GainNode;
      }
    >
  >({});

  const stopPlayback = () => {
    for (const s of sourcesRef.current) {
      try {
        s.stop();
      } catch {
        // already stopped
      }
    }
    sourcesRef.current = [];
    channelNodesRef.current = {};
    masterGainRef.current = null;
    if (ctxRef.current) {
      void ctxRef.current.close().catch(() => {});
      ctxRef.current = null;
    }
    setIsPlaying(false);
  };

  useEffect(() => {
    if (!isPlaying || !ctxRef.current) return;
    const now = ctxRef.current.currentTime;
    if (masterGainRef.current) {
      masterGainRef.current.gain.setTargetAtTime(Math.pow(10, masterGainDb / 20), now, 0.015);
    }
    const anySolo = channels.some((c) => c.solo);
    for (const ch of channels) {
      const nodes = channelNodesRef.current[ch.id];
      if (!nodes) continue;
      const audible = anySolo ? ch.solo : !ch.mute;
      nodes.low.gain.setTargetAtTime(ch.eq_low_db, now, 0.015);
      nodes.mid.gain.setTargetAtTime(ch.eq_mid_db, now, 0.015);
      nodes.high.gain.setTargetAtTime(ch.eq_high_db, now, 0.015);
      nodes.pan.pan.setTargetAtTime(Math.max(-1, Math.min(1, ch.pan)), now, 0.015);
      nodes.gain.gain.setTargetAtTime(audible ? Math.pow(10, ch.gain_db / 20) : 0, now, 0.015);
    }
  }, [channels, masterGainDb, isPlaying]);

  useEffect(() => {
    setDawPreview([]);
  }, [dawTemplate, dawOutputDir, dawIncludeMix, channels]);

  useEffect(() => {
    if (!open) {
      stopPlayback();
      return;
    }
    setError(null);
    setNotice(null);
    setDawPreview([]);
    void (async () => {
      const saved = await desktopApi.getMixerState(sessionId, parentTake?.id ?? null).catch(() => null);
      if (saved) {
        try {
          const parsed = JSON.parse(saved) as MixerState;
          if (parsed.channels?.length) {
            setChannels(parsed.channels);
            setMasterGainDb(parsed.master_gain_db ?? 0);
            return;
          }
        } catch {
          // ignore
        }
      }
      if (initialStems.length > 0) {
        setChannels(
          initialStems.map((st, idx) => ({
            id: `ch_${idx}_${st.stem_kind}`,
            label: st.label,
            file_path: st.file_path,
            stem_role: st.stem_role || st.stem_kind,
            engine: st.engine,
            gain_db: 0,
            pan: 0,
            mute: false,
            solo: false,
            eq_low_db: 0,
            eq_mid_db: 0,
            eq_high_db: 0,
          })),
        );
      } else {
        const picked = sessionTakes.filter((t) => Boolean(t.file_path)).slice(0, 4);
        const roleCounts: Record<string, number> = {};
        for (const t of picked) {
          const r = t.take_role || 'main';
          roleCounts[r] = (roleCounts[r] ?? 0) + 1;
        }
        const roleSeen: Record<string, number> = {};
        setChannels(
          picked.map((t, idx) => {
            const baseRole = t.take_role || 'main';
            let role = baseRole;
            if ((roleCounts[baseRole] ?? 0) > 1) {
              roleSeen[baseRole] = (roleSeen[baseRole] ?? 0) + 1;
              role = `${baseRole}_${roleSeen[baseRole]}`;
            }
            return {
              id: `ch_${idx}_${t.id}`,
              label: cs ? t.title_cs : t.title_en,
              file_path: t.file_path!,
              stem_role: role,
              engine: t.source_origin_kind === 'imported' ? 'import' : 'generated',
              gain_db: 0,
              pan: 0,
              mute: false,
              solo: false,
              eq_low_db: 0,
              eq_mid_db: 0,
              eq_high_db: 0,
            };
          }),
        );
      }
    })();
    return () => stopPlayback();
  }, [open, sessionId, parentTake?.id]);

  if (!open) return null;

  const hasNeuralVocals = channels.some(
    (c) => c.engine === 'demucs' && c.stem_role === 'vocals',
  );

  const updateChannel = (id: string, patch: Partial<MixerChannel>) => {
    setChannels((prev) => prev.map((c) => (c.id === id ? { ...c, ...patch } : c)));
  };

  const applyInstrumentalPreset = () => {
    if (!hasNeuralVocals) return;
    setChannels((prev) =>
      prev.map((c) =>
        c.engine === 'demucs' && c.stem_role === 'vocals'
          ? { ...c, mute: true, solo: false }
          : { ...c, mute: false },
      ),
    );
    setNotice(cs ? 'Předvolba Instrumentální mix aktivována (vokál ztlumen).' : 'Instrumental mix preset applied (vocals muted).');
  };

  const startSynchronizedPlayback = async () => {
    stopPlayback();
    setError(null);
    const anySolo = channels.some((c) => c.solo);
    const active = channels.filter((c) => (anySolo ? c.solo : !c.mute));
    if (active.length === 0) {
      setError(cs ? 'Všechny stopy jsou ztlumené.' : 'All channels are muted.');
      return;
    }
    try {
      const ctx = new AudioContext();
      ctxRef.current = ctx;
      const masterGain = ctx.createGain();
      masterGain.gain.value = Math.pow(10, masterGainDb / 20);
      masterGain.connect(ctx.destination);
      masterGainRef.current = masterGain;

      const loaded: { ch: MixerChannel; buf: AudioBuffer }[] = [];
      for (const ch of channels) {
        const url = mediaUrlFromPath(ch.file_path);
        if (!url) continue;
        const resp = await fetch(url);
        const arr = await resp.arrayBuffer();
        const buf = await ctx.decodeAudioData(arr);
        loaded.push({ ch, buf });
      }
      const startAt = ctx.currentTime + 0.08;
      const srcs: AudioBufferSourceNode[] = [];
      const nodeMap: typeof channelNodesRef.current = {};
      for (const { ch, buf } of loaded) {
        const audible = anySolo ? ch.solo : !ch.mute;
        const src = ctx.createBufferSource();
        src.buffer = buf;

        const low = ctx.createBiquadFilter();
        low.type = 'lowshelf';
        low.frequency.value = 160;
        low.gain.value = ch.eq_low_db;

        const mid = ctx.createBiquadFilter();
        mid.type = 'peaking';
        mid.frequency.value = 1500;
        mid.gain.value = ch.eq_mid_db;

        const high = ctx.createBiquadFilter();
        high.type = 'highshelf';
        high.frequency.value = 6000;
        high.gain.value = ch.eq_high_db;

        const pan = ctx.createStereoPanner();
        pan.pan.value = Math.max(-1, Math.min(1, ch.pan));

        const g = ctx.createGain();
        g.gain.value = audible ? Math.pow(10, ch.gain_db / 20) : 0;

        src.connect(low);
        low.connect(mid);
        mid.connect(high);
        high.connect(pan);
        pan.connect(g);
        g.connect(masterGain);

        src.start(startAt);
        srcs.push(src);
        nodeMap[ch.id] = { low, mid, high, pan, gain: g };
      }
      channelNodesRef.current = nodeMap;
      sourcesRef.current = srcs;
      setIsPlaying(true);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      stopPlayback();
    }
  };

  const mixerState: MixerState = {
    channels,
    master_gain_db: masterGainDb,
    target_sample_rate: 48000,
  };

  const buildDawOpts = () => ({
    session_title: sessionTitle,
    take_title: parentTake ? (cs ? parentTake.title_cs : parentTake.title_en) : 'SessionMix',
    bpm: parentTake?.bpm ?? 120,
    template: dawTemplate,
    include_mix: dawIncludeMix,
    output_dir: dawOutputDir,
    channels,
    markers: [{ label: 'Start', sample_offset: 0, time_sec: 0 }],
    master_gain_db: masterGainDb,
    embed_ai_act: parentTake ? !parentTake.provider_origin.startsWith('import:') : false,
    model_revision: parentTake?.model_revision ?? 'multitrack-mix',
    job_id: `daw_${Date.now()}`,
  });

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Multitrack Mixer a DAW export' : 'Multitrack Mixer & DAW Export'}
    >
      <div className="w-full max-w-5xl max-h-[90vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3 border-b border-white/[0.07] flex items-center justify-between gap-3">
          <div>
            <h2 className="text-[15px] font-semibold text-white flex items-center gap-2">
              <SlidersHorizontal className="w-4 h-4 text-[#FF5A36]" />
              {cs ? 'Multitrack Mixer & DAW export' : 'Multitrack Mixer & DAW Export'}
            </h2>
            <div className="text-[11px] font-mono text-[#687283]">
              {sessionTitle} · {channels.length} {cs ? 'stop' : 'channel(s)'} · Master peak: {masterPeak.toFixed(1)} dBFS
            </div>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => (isPlaying ? stopPlayback() : void startSynchronizedPlayback())}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-[#FF5A36] hover:bg-[#FF6E4E] text-[12px] font-semibold text-white"
            >
              {isPlaying ? <Square className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5 fill-white" />}
              {isPlaying ? (cs ? 'Stop' : 'Stop') : (cs ? 'Přehrát mix' : 'Play Mix')}
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </header>

        <div className="flex-1 overflow-y-auto p-5 space-y-4">
          {error && <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[12px] text-rose-300">{error}</div>}
          {notice && <div className="p-2.5 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-[12px] text-emerald-300">{notice}</div>}

          <div className="flex items-center gap-3 flex-wrap text-[12px]">
            <button
              type="button"
              disabled={!hasNeuralVocals}
              onClick={applyInstrumentalPreset}
              title={
                hasNeuralVocals
                  ? ''
                  : cs
                    ? 'Dostupné pouze při neuronovém oddělení vokálu (Demucs). Základní DSP pásma spolehlivě neoddělí zpěv.'
                    : 'Only available when a genuine neural vocal stem (Demucs) is present.'
              }
              className="px-3 py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] text-white disabled:opacity-40"
            >
              {cs ? 'Předvolba: Instrumentální mix' : 'Preset: Instrumental Mix'}
            </button>
            {!hasNeuralVocals && (
              <span className="text-[11px] text-[#687283]">
                {cs
                  ? 'DSP pásma nejsou označena jako oddělený vokál.'
                  : 'DSP band splits are not labeled as isolated vocals.'}
              </span>
            )}
            <label className="flex items-center gap-2 ml-auto text-[#9AA3B2]">
              Master Gain:
              <input
                type="range"
                min={-18}
                max={9}
                step={0.5}
                value={masterGainDb}
                onChange={(e) => setMasterGainDb(Number(e.target.value))}
                className="w-28 accent-[#FF5A36]"
              />
              <span className="font-mono text-white w-14">{masterGainDb.toFixed(1)} dB</span>
            </label>
          </div>

          {/* Channel strips */}
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3">
            {channels.map((ch) => {
              const peak = peaksById[ch.id] ?? -96;
              return (
                <div key={ch.id} className="rounded-xl bg-[#111318] border border-white/[0.08] p-3 space-y-2.5 text-[11.5px]">
                  <div className="flex items-start justify-between gap-1">
                    <div className="min-w-0">
                      <div className="font-semibold text-white truncate">{ch.label}</div>
                      <div className="text-[10px] font-mono text-[#687283]">
                        {ch.engine} · {ch.stem_role}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => updateChannel(ch.id, { mute: !ch.mute })}
                      className={`flex-1 py-1 rounded text-[11px] font-mono border ${
                        ch.mute ? 'bg-rose-500/20 border-rose-500/50 text-rose-300' : 'bg-[#090A0D] border-white/[0.07] text-[#9AA3B2]'
                      }`}
                    >
                      M
                    </button>
                    <button
                      type="button"
                      onClick={() => updateChannel(ch.id, { solo: !ch.solo })}
                      className={`flex-1 py-1 rounded text-[11px] font-mono border ${
                        ch.solo ? 'bg-amber-500/20 border-amber-500/50 text-amber-300' : 'bg-[#090A0D] border-white/[0.07] text-[#9AA3B2]'
                      }`}
                    >
                      S
                    </button>
                  </div>

                  <label className="block space-y-0.5">
                    <div className="flex justify-between text-[#9AA3B2]"><span>Gain</span><span className="font-mono text-white">{ch.gain_db.toFixed(1)} dB</span></div>
                    <input type="range" min={-24} max={12} step={0.5} value={ch.gain_db} onChange={(e) => updateChannel(ch.id, { gain_db: Number(e.target.value) })} className="w-full accent-[#FF5A36]" />
                  </label>

                  <label className="block space-y-0.5">
                    <div className="flex justify-between text-[#9AA3B2]"><span>Pan</span><span className="font-mono text-white">{ch.pan === 0 ? 'C' : ch.pan < 0 ? `L${Math.abs(Math.round(ch.pan * 100))}` : `R${Math.round(ch.pan * 100)}`}</span></div>
                    <input type="range" min={-1} max={1} step={0.05} value={ch.pan} onChange={(e) => updateChannel(ch.id, { pan: Number(e.target.value) })} className="w-full accent-[#FF5A36]" />
                  </label>

                  <div className="grid grid-cols-3 gap-1.5 text-[10px] font-mono text-[#9AA3B2]">
                    <label className="space-y-0.5">
                      <span>Low</span>
                      <input type="number" min={-12} max={12} step={1} value={ch.eq_low_db} onChange={(e) => updateChannel(ch.id, { eq_low_db: Number(e.target.value) || 0 })} className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-1 py-0.5 text-white" />
                    </label>
                    <label className="space-y-0.5">
                      <span>Mid</span>
                      <input type="number" min={-12} max={12} step={1} value={ch.eq_mid_db} onChange={(e) => updateChannel(ch.id, { eq_mid_db: Number(e.target.value) || 0 })} className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-1 py-0.5 text-white" />
                    </label>
                    <label className="space-y-0.5">
                      <span>High</span>
                      <input type="number" min={-12} max={12} step={1} value={ch.eq_high_db} onChange={(e) => updateChannel(ch.id, { eq_high_db: Number(e.target.value) || 0 })} className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-1 py-0.5 text-white" />
                    </label>
                  </div>

                  <div className="text-[10px] font-mono text-[#687283] flex justify-between">
                    <span>Peak</span>
                    <span className={peak > -1 ? 'text-rose-400' : 'text-emerald-400'}>
                      {peak > -90 ? `${peak.toFixed(1)} dBFS` : '—'}
                    </span>
                  </div>
                </div>
              );
            })}
          </div>

          {/* DAW Export drawer */}
          <div className="rounded-xl bg-[#111318] border border-white/[0.08] p-4 space-y-3 text-[12px]">
            <button
              type="button"
              onClick={() => setShowDaw((v) => !v)}
              className="flex items-center gap-2 font-semibold text-white"
            >
              <Download className="w-4 h-4 text-[#FF8A3D]" />
              {cs ? 'Předání do DAW (synchronní WAV stopy + značky)' : 'DAW Stem Export (zero-aligned WAV + markers)'}
            </button>
            {showDaw && (
              <div className="space-y-3 pt-2 border-t border-white/[0.06]">
                <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
                  <label className="space-y-1">
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Šablona názvů' : 'Filename template'}</span>
                    <input
                      value={dawTemplate}
                      onChange={(e) => setDawTemplate(e.target.value)}
                      className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                    />
                  </label>
                  <label className="space-y-1">
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Výstupní složka (volitelné)' : 'Output folder (optional)'}</span>
                    <input
                      value={dawOutputDir}
                      onChange={(e) => setDawOutputDir(e.target.value)}
                      placeholder="~/Desktop/LocalioSound_DAW_Export"
                      className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                    />
                  </label>
                </div>
                <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                  <input type="checkbox" checked={dawIncludeMix} onChange={(e) => setDawIncludeMix(e.target.checked)} className="accent-[#FF5A36]" />
                  {cs ? 'Zahrnout výsledný Master Mix WAV' : 'Include Master Mix WAV'}
                </label>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={busy || channels.length === 0}
                    onClick={async () => {
                      try {
                        const list = await desktopApi.previewDawExport(buildDawOpts());
                        setDawPreview(list);
                      } catch (e) {
                        setError(e instanceof Error ? e.message : String(e));
                      }
                    }}
                    className="px-3 py-1.5 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white text-[12px]"
                  >
                    {cs ? 'Náhled souborů a kolizí' : 'Preview filenames & collisions'}
                  </button>
                  <button
                    type="button"
                    disabled={busy || channels.length === 0 || dawPreview.some((p) => p.collision)}
                    onClick={async () => {
                      setBusy(true);
                      setError(null);
                      try {
                        const res = await desktopApi.executeDawExport(buildDawOpts());
                        setNotice(
                          cs
                            ? `DAW balíček exportován (${res.exported_files.length} WAV, ${res.sample_rate} Hz, zarovnáno od 0).`
                            : `DAW pack exported (${res.exported_files.length} WAVs, ${res.sample_rate} Hz, zero-aligned).`,
                        );
                        void desktopApi.revealInFinder(res.output_dir);
                      } catch (e) {
                        const msg = e instanceof Error ? e.message : String(e);
                        setError(msg);
                        if (msg.includes('DAW_EXPORT_COLLISION')) {
                          const refreshed = await desktopApi.previewDawExport(buildDawOpts()).catch(() => []);
                          if (refreshed.length > 0) setDawPreview(refreshed);
                        }
                      } finally {
                        setBusy(false);
                      }
                    }}
                    className="px-3 py-1.5 rounded bg-[#FF5A36] hover:bg-[#FF6E4E] disabled:opacity-40 text-white text-[12px] font-semibold"
                  >
                    {cs ? 'Exportovat pro DAW' : 'Export for DAW'}
                  </button>
                </div>
                {dawPreview.some((p) => p.collision) && (
                  <div className="p-2.5 rounded-lg bg-amber-500/12 border border-amber-500/35 text-amber-200 text-[11.5px]">
                    {cs
                      ? 'Export zablokován kvůli kolizi názvů souborů. Změňte výstupní složku, přejmenujte role stop nebo do šablony přidejte {index}.'
                      : 'Export blocked due to filename collisions. Change the output folder, rename channel roles, or add {index} to the template.'}
                  </div>
                )}
                {dawPreview.length > 0 && (
                  <div className="space-y-1 text-[11px] font-mono">
                    {dawPreview.map((p) => (
                      <div key={p.channel_id} className="flex items-center justify-between px-2 py-1 rounded bg-[#090A0D] border border-white/[0.05]">
                        <span className="text-[#C4CBD6]">{p.filename}</span>
                        {p.collision ? (
                          <span className="text-amber-300">{cs ? 'kolize (blokováno)' : 'collision (blocked)'}</span>
                        ) : (
                          <span className="text-emerald-400">OK</span>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>

        <footer className="px-5 py-3 border-t border-white/[0.07] flex items-center justify-end gap-2">
          <button
            type="button"
            disabled={busy || channels.length === 0}
            onClick={async () => {
              setBusy(true);
              setError(null);
              try {
                await desktopApi.saveMixerState(sessionId, parentTake?.id ?? null, JSON.stringify(mixerState));
                setNotice(cs ? 'Nastavení mixéru uloženo.' : 'Mixer state saved.');
              } catch (e) {
                setError(e instanceof Error ? e.message : String(e));
              } finally {
                setBusy(false);
              }
            }}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] text-[12px] text-white disabled:opacity-40"
          >
            <Save className="w-3.5 h-3.5" /> {cs ? 'Uložit mixer' : 'Save Mixer'}
          </button>
          <button
            type="button"
            disabled={busy || channels.length === 0}
            onClick={async () => {
              setBusy(true);
              setError(null);
              try {
                const [created, res] = await desktopApi.renderMixerTake({
                  session_id: sessionId,
                  parent_take_id: parentTake?.id ?? null,
                  mixer_state: mixerState,
                  title_suffix: 'Mix',
                });
                const map: Record<string, number> = {};
                for (const [id, pk] of res.channel_peaks_dbfs) map[id] = pk;
                setPeaksById(map);
                setMasterPeak(res.master_peak_dbfs);
                await onRenderedTake(created);
                setNotice(cs ? 'Nový mix uložen jako nová verze.' : 'Mix bounced to a new take.');
              } catch (e) {
                setError(e instanceof Error ? e.message : String(e));
              } finally {
                setBusy(false);
              }
            }}
            className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-md bg-[#FF5A36] hover:bg-[#FF6E4E] text-[12px] font-semibold text-white disabled:opacity-40"
          >
            <Wand2 className="w-3.5 h-3.5" /> {cs ? 'Exportovat mix do nové verze' : 'Bounce Mix to New Take'}
          </button>
        </footer>
      </div>
    </div>
  );
};
