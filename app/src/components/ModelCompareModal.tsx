import React, { useEffect, useState } from 'react';
import { Eye, EyeOff, GitCompare, Pause, Play, Square, X } from 'lucide-react';
import type { CostEstimate, ProviderView, SlotId, TakeRecord } from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine, type TransportSnapshot } from '../lib/audio-engine';
import type { Lang } from '../i18n/strings';

interface ModelCompareModalProps {
  open: boolean;
  lang: Lang;
  sessionId: string | null;
  providers: ProviderView[];
  onClose: () => void;
  onRefresh: () => Promise<void>;
}

interface CompareResult {
  providerId: string;
  providerName: string;
  slot: SlotId;
  take?: TakeRecord;
  error?: string;
  startOffsetSec: number;
}

export const ModelCompareModal: React.FC<ModelCompareModalProps> = ({
  open,
  lang,
  sessionId,
  providers,
  onClose,
  onRefresh,
}) => {
  const cs = lang === 'cs';
  const [selectedIds, setSelectedIds] = useState<string[]>(() =>
    providers.slice(0, 2).map((p) => p.id),
  );
  const [prompt, setPrompt] = useState('');
  const [genre, setGenre] = useState('cinematic');
  const [mood, setMood] = useState('warm');
  const [bpm, setBpm] = useState(110);
  const [durationSec, setDurationSec] = useState(30);
  const [blindMode, setBlindMode] = useState(true);
  const [revealed, setRevealed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [results, setResults] = useState<CompareResult[]>([]);
  const [costMap, setCostMap] = useState<Record<string, CostEstimate>>({});
  const [transport, setTransport] = useState<TransportSnapshot>(() => audioEngine.snapshot());

  useEffect(() => {
    if (!open) return;
    return audioEngine.subscribe(setTransport);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const validIds = new Set(providers.map((p) => p.id));
    setSelectedIds((prev) => {
      const kept = prev.filter((id) => validIds.has(id));
      if (kept.length >= 2) return kept;
      const next = [...kept];
      for (const p of providers) {
        if (next.length >= 2) break;
        if (!next.includes(p.id)) next.push(p.id);
      }
      return next;
    });
  }, [open, providers]);

  useEffect(() => {
    if (!open || providers.length === 0) return;
    let cancelled = false;
    void Promise.all(
      providers.map((p) =>
        desktopApi
          .estimateGenerationCost(p.id, 1, durationSec)
          .then((est) => [p.id, est] as const)
          .catch(() => null),
      ),
    ).then((pairs) => {
      if (cancelled) return;
      const next: Record<string, CostEstimate> = {};
      for (const pair of pairs) {
        if (pair) next[pair[0]] = pair[1];
      }
      setCostMap(next);
    });
    return () => {
      cancelled = true;
    };
  }, [open, durationSec, providers.length]);

  if (!open) return null;

  const toggleProvider = (id: string) => {
    setSelectedIds((prev) => {
      if (prev.includes(id)) return prev.filter((x) => x !== id);
      if (prev.length >= 4) return prev;
      return [...prev, id];
    });
  };

  const runCompare = async () => {
    if (!sessionId || selectedIds.length < 2 || !prompt.trim()) return;
    setBusy(true);
    setRevealed(false);
    const slots: SlotId[] = ['A', 'B', 'C', 'D'];
    const out: CompareResult[] = [];
    for (let i = 0; i < selectedIds.length; i++) {
      const pid = selectedIds[i];
      const prov = providers.find((p) => p.id === pid);
      const slot = slots[i];
      try {
        const enqueued = await desktopApi
          .enqueueGenerationBatch({
            session_id: sessionId,
            parent_take_id: null,
            provider_id: pid,
            prompt: prompt.trim(),
            lyrics: null,
            genre,
            mood,
            bpm,
            duration_sec: durationSec,
            voice: 'instrumental',
            vocal_language: 'en',
            voiceover_safe: true,
            variants: 1,
            branch_name: `Compare ${slot}`,
          })
          .catch(() => []);
        const take =
          enqueued.length > 0
            ? await desktopApi.runGenerationJob(enqueued[0].id, false)
            : await desktopApi.generateTrack({
                session_id: sessionId,
                parent_take_id: null,
                provider_id: pid,
                prompt: prompt.trim(),
                lyrics: null,
                genre,
                mood,
                bpm,
                duration_sec: durationSec,
                voice: 'instrumental',
                vocal_language: 'en',
                voiceover_safe: true,
              });
        out.push({
          providerId: pid,
          providerName: prov?.name ?? pid,
          slot,
          take,
          startOffsetSec: 0,
        });
        audioEngine.loadSlot(slot, mediaUrlFromPath(take.file_path), blindMode ? `Model ${slot}` : (prov?.name ?? pid), take.duration_sec);
      } catch (e) {
        // One provider failing never blocks the others!
        out.push({
          providerId: pid,
          providerName: prov?.name ?? pid,
          slot,
          error: e instanceof Error ? e.message : String(e),
          startOffsetSec: 0,
        });
      }
      setResults([...out]);
    }
    setBusy(false);
    await onRefresh();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Porovnání modelů' : 'Compare Models'}
    >
      <div className="w-full max-w-4xl max-h-[88vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3 border-b border-white/[0.07] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <GitCompare className="w-4 h-4 text-[#FF5A36]" />
            <h2 className="text-[15px] font-semibold text-white">
              {cs ? 'Porovnání 2–4 modelů (A/B/C/D + slepý test)' : 'Multi-Model Comparison (A/B/C/D + Blind Mode)'}
            </h2>
          </div>
          <button type="button" onClick={onClose} className="p-1.5 rounded hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white">
            <X className="w-4 h-4" />
          </button>
        </header>

        <div className="flex-1 overflow-y-auto p-5 space-y-4 text-[12px]">
          <div className="space-y-2">
            <div className="text-[11px] uppercase tracking-wider text-[#687283]">
              {cs ? 'Vyberte 2 až 4 poskytovatele:' : 'Select 2 to 4 providers:'}
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
              {providers.map((p) => {
                const checked = selectedIds.includes(p.id);
                const billing = p.capabilities.billing_mode;
                return (
                  <label
                    key={p.id}
                    className={`flex items-center justify-between px-3 py-2 rounded-lg border cursor-pointer ${
                      checked ? 'bg-[#171B26] border-[#FF5A36]/60' : 'bg-[#111318] border-white/[0.07]'
                    }`}
                  >
                    <div className="flex items-center gap-2">
                      <input type="checkbox" checked={checked} onChange={() => toggleProvider(p.id)} className="accent-[#FF5A36]" />
                      <div>
                        <div className="text-white font-medium">{p.name}</div>
                        <div className="text-[10.5px] font-mono text-[#687283]">
                          {p.capabilities.supports_bpm ? 'BPM ' : ''}
                          {p.capabilities.supports_seed ? 'Seed ' : ''}
                          {p.capabilities.supports_vocals ? 'Vocals' : 'Inst'}
                        </div>
                      </div>
                    </div>
                    <span className="text-[10.5px] font-mono text-sky-300">
                      {costMap[p.id]?.unit === 'local_free' || billing === 'local_free'
                        ? (cs ? '0 kr.' : '0 cr.')
                        : costMap[p.id]?.unit === 'credits' && costMap[p.id]?.total_amount !== null
                          ? `≈ ${costMap[p.id].total_amount} ${cs ? 'kr.' : 'cr.'}`
                          : (cs ? 'neznámá' : 'unknown')}
                    </span>
                  </label>
                );
              })}
            </div>
          </div>

          <textarea
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            rows={2}
            placeholder={cs ? 'Společné zadání pro všechny vybrané modely…' : 'Shared prompt for all selected models…'}
            className="w-full bg-[#111318] border border-white/[0.08] rounded-lg px-3 py-2 text-white"
          />

          <div className="flex items-center gap-2.5 flex-wrap">
            <input value={genre} onChange={(e) => setGenre(e.target.value)} className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 text-white w-28" />
            <input value={mood} onChange={(e) => setMood(e.target.value)} className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 text-white w-24" />
            <input type="number" min={40} max={240} value={bpm} onChange={(e) => setBpm(Number(e.target.value) || 110)} className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 font-mono text-white w-16" />
            <span className="text-[#687283]">BPM</span>
            <input
              type="number"
              min={10}
              max={(() => {
                const selectedMax = providers
                  .filter((p) => selectedIds.includes(p.id))
                  .map((p) => p.capabilities.max_duration_sec);
                return selectedMax.length ? Math.min(1800, Math.max(...selectedMax)) : 600;
              })()}
              value={durationSec}
              onChange={(e) => {
                const selectedMax = providers
                  .filter((p) => selectedIds.includes(p.id))
                  .map((p) => p.capabilities.max_duration_sec);
                const cap = selectedMax.length ? Math.min(1800, Math.max(...selectedMax)) : 600;
                setDurationSec(Math.max(10, Math.min(cap, Number(e.target.value) || 30)));
              }}
              className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 font-mono text-white w-16"
            />
            <span className="text-[#687283]">s</span>
            <label className="flex items-center gap-1.5 text-[#C4CBD6] ml-auto cursor-pointer">
              <input type="checkbox" checked={blindMode} onChange={(e) => setBlindMode(e.target.checked)} className="accent-[#FF5A36]" />
              {cs ? 'Slepý test (skrýt názvy)' : 'Blind mode (hide names)'}
            </label>
            <button
              type="button"
              disabled={busy || selectedIds.length < 2 || !prompt.trim()}
              onClick={() => void runCompare()}
              className="px-4 py-1.5 rounded-lg bg-[#FF5A36] hover:bg-[#FF6E4E] text-white font-semibold disabled:opacity-40"
            >
              {busy ? (cs ? 'Generuji…' : 'Generating…') : (cs ? 'Spustit porovnání' : 'Run Comparison')}
            </button>
          </div>

          {results.length > 0 && (
            <div className="space-y-2.5 pt-2 border-t border-white/[0.07]">
              <div className="flex items-center gap-2 flex-wrap">
                {blindMode && (
                  <button
                    type="button"
                    onClick={() => setRevealed((r) => !r)}
                    className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-[11.5px] text-white"
                  >
                    {revealed ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                    {revealed ? (cs ? 'Skrýt modely' : 'Hide models') : (cs ? 'Odhalit názvy modelů' : 'Reveal model names')}
                  </button>
                )}
                {transport.hasAudio && (
                  <button
                    type="button"
                    disabled={!transport.isPlaying && transport.currentTime < 0.05}
                    onClick={() => audioEngine.stop()}
                    className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] disabled:opacity-35 text-[11.5px] text-[#C4CBD6] hover:text-white"
                  >
                    <Square className="w-3 h-3 fill-current" />
                    {cs ? 'Zastavit přehrávání' : 'Stop playback'}
                  </button>
                )}
              </div>
              {results.map((res, idx) => (
                <div key={res.providerId} className="rounded-xl bg-[#111318] border border-white/[0.07] p-3 flex items-center justify-between gap-3 flex-wrap">
                  <div className="flex items-center gap-2.5">
                    <span className="w-7 h-7 rounded bg-[#FF5A36]/20 text-[#FF8A3D] font-mono font-bold flex items-center justify-center">
                      {res.slot}
                    </span>
                    <div>
                      <div className="font-semibold text-white">
                        {blindMode && !revealed ? `Model ${res.slot}` : res.providerName}
                      </div>
                      {res.error && <div className="text-[11px] text-rose-400">{res.error}</div>}
                    </div>
                  </div>
                  {res.take && (
                    <div className="flex items-center gap-2">
                      <label className="flex items-center gap-1 text-[11px] text-[#9AA3B2]">
                        {cs ? 'Offset refrénu:' : 'Chorus offset:'}
                        <input
                          type="number"
                          step={0.5}
                          min={0}
                          max={res.take.duration_sec}
                          value={res.startOffsetSec}
                          onChange={(e) => {
                            const v = Math.max(0, Number(e.target.value) || 0);
                            setResults((prev) => prev.map((x, i) => (i === idx ? { ...x, startOffsetSec: v } : x)));
                          }}
                          className="w-16 bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-0.5 font-mono text-white"
                        />
                        s
                      </label>
                      <button
                        type="button"
                        onClick={() => {
                          if (transport.isPlaying && transport.activeSlot === res.slot) {
                            audioEngine.pause();
                          } else {
                            audioEngine.selectSlot(res.slot);
                            audioEngine.seek(res.startOffsetSec);
                            void audioEngine.play();
                          }
                        }}
                        className="flex items-center gap-1 px-2.5 py-1 rounded bg-[#FF5A36] text-white text-[11.5px]"
                        title={
                          transport.isPlaying && transport.activeSlot === res.slot
                            ? cs
                              ? 'Pozastavit'
                              : 'Pause'
                            : cs
                              ? 'Přehrát'
                              : 'Play'
                        }
                      >
                        {transport.isPlaying && transport.activeSlot === res.slot ? (
                          <Pause className="w-3 h-3" />
                        ) : (
                          <Play className="w-3 h-3 fill-white" />
                        )}{' '}
                        {res.slot}
                      </button>
                      {transport.activeSlot === res.slot && (transport.isPlaying || transport.currentTime >= 0.05) && (
                        <button
                          type="button"
                          onClick={() => audioEngine.stop()}
                          className="p-1.5 rounded bg-white/[0.08] hover:bg-white/[0.16] text-[#C4CBD6] hover:text-white"
                          title={cs ? 'Zastavit' : 'Stop'}
                          aria-label={cs ? 'Zastavit' : 'Stop'}
                        >
                          <Square className="w-3 h-3 fill-current" />
                        </button>
                      )}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
