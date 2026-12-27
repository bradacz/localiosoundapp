import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  Copy,
  Redo2,
  Save,
  Scissors,
  Trash2,
  Undo2,
  Wand2,
  X,
} from 'lucide-react';
import type { EditorClip, EditorState, TakeRecord, WavSampleInfo } from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface AudioEditorModalProps {
  open: boolean;
  lang: Lang;
  take: TakeRecord | null;
  onClose: () => void;
  onRenderedTake: (take: TakeRecord) => Promise<void>;
}

function samplesToSec(samples: number, sr: number): string {
  return (samples / Math.max(1, sr)).toFixed(3);
}

export const AudioEditorModal: React.FC<AudioEditorModalProps> = ({
  open,
  lang,
  take,
  onClose,
  onRenderedTake,
}) => {
  const cs = lang === 'cs';
  const [info, setInfo] = useState<WavSampleInfo | null>(null);
  const [history, setHistory] = useState<EditorState[]>([]);
  const [histIdx, setHistIdx] = useState(0);
  const [selectedClipId, setSelectedClipId] = useState<string | null>(null);
  const [zoom, setZoom] = useState(1);
  const [showGrid, setShowGrid] = useState(true);
  const [suffix, setSuffix] = useState('Edit');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const modalRef = useRef<HTMLDivElement | null>(null);

  const current = history[histIdx] ?? null;

  const pushState = (next: EditorState) => {
    setHistory((prev) => {
      const sliced = prev.slice(0, histIdx + 1);
      const capped = [...sliced, next].slice(-50);
      setHistIdx(capped.length - 1);
      return capped;
    });
  };

  useEffect(() => {
    if (!open || !take) return;
    setError(null);
    setNotice(null);
    setZoom(1);
    setSuffix('Edit');
    void (async () => {
      try {
        const [wavInfo, savedRaw] = await Promise.all([
          desktopApi.inspectWavSamples(take.id),
          desktopApi.getTakeEditState(take.id),
        ]);
        setInfo(wavInfo);
        let initial: EditorState;
        if (savedRaw) {
          try {
            initial = JSON.parse(savedRaw) as EditorState;
          } catch {
            initial = {
              sample_rate: wavInfo.sample_rate,
              total_source_samples: wavInfo.total_samples,
              bpm: take.bpm || 120,
              bpm_source: 'manual',
              beat_origin_sample: 0,
              clips: [
                {
                  id: 'clip_1',
                  source_start_sample: 0,
                  source_end_sample: wavInfo.total_samples,
                  timeline_start_sample: 0,
                  fade_in_samples: 0,
                  fade_out_samples: 0,
                  crossfade_in_samples: 0,
                  gain_db: 0,
                  label: 'Clip 1',
                },
              ],
            };
          }
        } else {
          initial = {
            sample_rate: wavInfo.sample_rate,
            total_source_samples: wavInfo.total_samples,
            bpm: take.bpm || 120,
            bpm_source: 'manual',
            beat_origin_sample: 0,
            clips: [
              {
                id: 'clip_1',
                source_start_sample: 0,
                source_end_sample: wavInfo.total_samples,
                timeline_start_sample: 0,
                fade_in_samples: 0,
                fade_out_samples: 0,
                crossfade_in_samples: 0,
                gain_db: 0,
                label: 'Clip 1',
              },
            ],
          };
        }
        setHistory([initial]);
        setHistIdx(0);
        setSelectedClipId(initial.clips[0]?.id ?? null);
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      }
    })();
  }, [open, take?.id]);

  // Scoped Undo/Redo (never hijacks text inputs/textareas!)
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName)) return;
      const mod = e.metaKey || e.ctrlKey;
      if (!mod) return;
      if (e.key.toLowerCase() === 'z' && !e.shiftKey) {
        e.preventDefault();
        setHistIdx((i) => Math.max(0, i - 1));
      } else if ((e.key.toLowerCase() === 'z' && e.shiftKey) || e.key.toLowerCase() === 'y') {
        e.preventDefault();
        setHistIdx((i) => Math.min(history.length - 1, i + 1));
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, history.length]);

  const peaks = useMemo(() => {
    const hex = info?.peaks_hex_hi ?? '';
    const arr: number[] = [];
    for (let i = 0; i + 1 < hex.length; i += 2) {
      arr.push(parseInt(hex.slice(i, i + 2), 16) / 255);
    }
    return arr;
  }, [info?.peaks_hex_hi]);

  if (!open || !take) return null;

  const updateClip = (id: string, patch: Partial<EditorClip>) => {
    if (!current) return;
    const nextClips = current.clips.map((c) => (c.id === id ? { ...c, ...patch } : c));
    pushState({ ...current, clips: nextClips });
  };

  const relayoutSequential = (clips: EditorClip[]): EditorClip[] => {
    let cursor = 0;
    return clips.map((c) => {
      const len = Math.max(1, c.source_end_sample - c.source_start_sample);
      const next = { ...c, timeline_start_sample: cursor };
      cursor += Math.max(1, len - Math.min(c.crossfade_in_samples, Math.floor(len / 2)));
      return next;
    });
  };

  const splitSelected = () => {
    if (!current || !selectedClipId) return;
    const idx = current.clips.findIndex((c) => c.id === selectedClipId);
    if (idx < 0) return;
    const c = current.clips[idx];
    const len = c.source_end_sample - c.source_start_sample;
    if (len < 1000) return;
    const mid = c.source_start_sample + Math.floor(len / 2);
    const left: EditorClip = {
      ...c,
      source_end_sample: mid,
      fade_out_samples: 0,
      label: `${c.label ?? 'Clip'} A`,
    };
    const right: EditorClip = {
      id: `clip_${Date.now()}`,
      source_start_sample: mid,
      source_end_sample: c.source_end_sample,
      timeline_start_sample: c.timeline_start_sample + Math.floor(len / 2),
      fade_in_samples: 0,
      fade_out_samples: c.fade_out_samples,
      crossfade_in_samples: 0,
      gain_db: c.gain_db,
      label: `${c.label ?? 'Clip'} B`,
    };
    const nextClips = [...current.clips];
    nextClips.splice(idx, 1, left, right);
    pushState({ ...current, clips: relayoutSequential(nextClips) });
    setSelectedClipId(right.id);
  };

  const moveClip = (id: string, delta: number) => {
    if (!current) return;
    const idx = current.clips.findIndex((c) => c.id === id);
    const nextIdx = idx + delta;
    if (idx < 0 || nextIdx < 0 || nextIdx >= current.clips.length) return;
    const copy = [...current.clips];
    const [item] = copy.splice(idx, 1);
    copy.splice(nextIdx, 0, item);
    pushState({ ...current, clips: relayoutSequential(copy) });
  };

  const duplicateClip = (id: string) => {
    if (!current) return;
    const idx = current.clips.findIndex((c) => c.id === id);
    if (idx < 0) return;
    const c = current.clips[idx];
    const clone: EditorClip = {
      ...c,
      id: `clip_${Date.now()}`,
      label: `${c.label ?? 'Clip'} copy`,
    };
    const copy = [...current.clips];
    copy.splice(idx + 1, 0, clone);
    pushState({ ...current, clips: relayoutSequential(copy) });
    setSelectedClipId(clone.id);
  };

  const deleteClip = (id: string) => {
    if (!current || current.clips.length <= 1) return;
    const copy = current.clips.filter((c) => c.id !== id);
    pushState({ ...current, clips: relayoutSequential(copy) });
    setSelectedClipId(copy[0]?.id ?? null);
  };

  const sr = current?.sample_rate ?? 48000;
  const totalSrc = current?.total_source_samples ?? 1;
  const selectedClip = current?.clips.find((c) => c.id === selectedClipId) ?? null;

  const beatLines = (() => {
    if (!showGrid || !current || current.bpm < 40) return [];
    const samplesPerBeat = (sr * 60) / current.bpm;
    const lines: number[] = [];
    for (let s = current.beat_origin_sample; s < totalSrc && lines.length < 400; s += samplesPerBeat) {
      lines.push((s / totalSrc) * 100);
    }
    return lines;
  })();

  return (
    <div
      ref={modalRef}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Nedestruktivní audio editor' : 'Non-destructive Audio Editor'}
    >
      <div className="w-full max-w-5xl max-h-[90vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3 border-b border-white/[0.07] flex items-center justify-between gap-3">
          <div>
            <h2 className="text-[15px] font-semibold text-white flex items-center gap-2">
              <Scissors className="w-4 h-4 text-[#FF5A36]" />
              {cs ? 'Nedestruktivní editor (přesnost na vzorek)' : 'Non-destructive Editor (Sample-Accurate)'}
            </h2>
            <div className="text-[11px] font-mono text-[#687283]">
              {cs ? take.title_cs : take.title_en} · {sr} Hz · {totalSrc.toLocaleString()} samples
              {take.source_origin_kind === 'imported' ? (cs ? ' · Import (originál chráněn)' : ' · Imported (original untouched)') : ''}
            </div>
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              disabled={histIdx <= 0}
              onClick={() => setHistIdx((i) => Math.max(0, i - 1))}
              className="p-1.5 rounded bg-white/[0.06] hover:bg-white/[0.12] text-white disabled:opacity-30"
              title="Undo (Cmd/Ctrl+Z)"
            >
              <Undo2 className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              disabled={histIdx >= history.length - 1}
              onClick={() => setHistIdx((i) => Math.min(history.length - 1, i + 1))}
              className="p-1.5 rounded bg-white/[0.06] hover:bg-white/[0.12] text-white disabled:opacity-30"
              title="Redo (Cmd/Ctrl+Shift+Z)"
            >
              <Redo2 className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white ml-1"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </header>

        <div className="flex-1 overflow-y-auto p-5 space-y-4">
          {error && (
            <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[12px] text-rose-300">
              {error}
            </div>
          )}
          {notice && (
            <div className="p-2.5 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-[12px] text-emerald-300">
              {notice}
            </div>
          )}

          {/* Toolbar */}
          {current && (
            <div className="flex items-center gap-3 flex-wrap text-[12px]">
              <label className="flex items-center gap-1.5 text-[#9AA3B2]">
                Zoom:
                <input
                  type="range"
                  min={1}
                  max={8}
                  step={0.5}
                  value={zoom}
                  onChange={(e) => setZoom(Number(e.target.value))}
                  className="w-24 accent-[#FF5A36]"
                />
                <span className="font-mono text-white w-8">{zoom}×</span>
              </label>
              <label className="flex items-center gap-1.5 text-[#9AA3B2] cursor-pointer">
                <input
                  type="checkbox"
                  checked={showGrid}
                  onChange={(e) => setShowGrid(e.target.checked)}
                  className="accent-[#FF5A36]"
                />
                {cs ? 'BPM mřížka' : 'BPM Grid'}
              </label>
              <label className="flex items-center gap-1 text-[#9AA3B2]">
                BPM:
                <input
                  type="number"
                  min={40}
                  max={240}
                  value={current.bpm}
                  onChange={(e) => pushState({ ...current, bpm: Number(e.target.value) || 120, bpm_source: 'manual' })}
                  className="w-16 bg-[#111318] border border-white/[0.08] rounded px-1.5 py-0.5 font-mono text-white"
                />
                <span className="text-[10px] font-mono text-[#687283]">({current.bpm_source || 'manual'})</span>
              </label>
              <label className="flex items-center gap-1 text-[#9AA3B2]">
                {cs ? 'Začátek taktu (samples):' : 'Bar origin (samples):'}
                <input
                  type="number"
                  min={0}
                  max={totalSrc}
                  value={current.beat_origin_sample}
                  onChange={(e) =>
                    pushState({ ...current, beat_origin_sample: Math.max(0, Number(e.target.value) || 0) })
                  }
                  className="w-24 bg-[#111318] border border-white/[0.08] rounded px-1.5 py-0.5 font-mono text-white"
                />
              </label>
            </div>
          )}

          {/* Zoomable waveform with BPM grid and clip highlights */}
          <div className="rounded-xl bg-[#090A0D] border border-white/[0.08] p-3 overflow-x-auto">
            <div className="relative h-28" style={{ width: `${zoom * 100}%`, minWidth: '100%' }}>
              {/* Beat grid */}
              {beatLines.map((pct, i) => (
                <div
                  key={i}
                  className={`absolute top-0 bottom-0 w-px ${i % 4 === 0 ? 'bg-[#FF8A3D]/35' : 'bg-white/[0.08]'}`}
                  style={{ left: `${pct}%` }}
                />
              ))}
              {/* Clip regions */}
              {current?.clips.map((c) => {
                const leftPct = (c.source_start_sample / totalSrc) * 100;
                const widthPct = Math.max(0.5, ((c.source_end_sample - c.source_start_sample) / totalSrc) * 100);
                const active = c.id === selectedClipId;
                return (
                  <button
                    key={c.id}
                    type="button"
                    onClick={() => setSelectedClipId(c.id)}
                    className={`absolute top-1 bottom-1 rounded border transition ${
                      active
                        ? 'bg-[#FF5A36]/20 border-[#FF5A36]'
                        : 'bg-sky-500/10 border-sky-400/40 hover:bg-sky-500/20'
                    }`}
                    style={{ left: `${leftPct}%`, width: `${widthPct}%` }}
                    title={`${c.label ?? c.id}: ${c.source_start_sample}–${c.source_end_sample} samples`}
                  />
                );
              })}
              {/* Waveform bars */}
              <div className="absolute inset-0 flex items-center pointer-events-none px-0.5">
                {peaks.map((v, i) => (
                  <div
                    key={i}
                    className="flex-1 mx-px rounded-full bg-white/55"
                    style={{ height: `${Math.max(4, Math.round(v * 92))}%` }}
                  />
                ))}
              </div>
            </div>
          </div>

          {/* Clip list & sample-accurate controls */}
          {current && (
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <h3 className="text-[12px] font-semibold text-white">
                    {cs ? `Klipy (${current.clips.length})` : `Clips (${current.clips.length})`}
                  </h3>
                  <button
                    type="button"
                    onClick={splitSelected}
                    className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-[11px] text-white"
                  >
                    <Scissors className="w-3 h-3" /> {cs ? 'Rozdělit v půli' : 'Split at mid'}
                  </button>
                </div>
                <div className="space-y-1.5">
                  {current.clips.map((c, idx) => (
                    <div
                      key={c.id}
                      onClick={() => setSelectedClipId(c.id)}
                      className={`px-3 py-2 rounded-lg border cursor-pointer flex items-center justify-between gap-2 text-[11.5px] ${
                        selectedClipId === c.id
                          ? 'bg-[#171B26] border-[#FF5A36]/60'
                          : 'bg-[#111318] border-white/[0.07]'
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="font-medium text-white truncate">{c.label ?? `Clip ${idx + 1}`}</div>
                        <div className="font-mono text-[10.5px] text-[#687283]">
                          {samplesToSec(c.source_start_sample, sr)}s → {samplesToSec(c.source_end_sample, sr)}s (
                          {(c.source_end_sample - c.source_start_sample).toLocaleString()} smp)
                        </div>
                      </div>
                      <div className="flex items-center gap-1 shrink-0">
                        <button type="button" onClick={(e) => { e.stopPropagation(); moveClip(c.id, -1); }} className="p-1 rounded hover:bg-white/[0.1] text-[#9AA3B2]"><ArrowUp className="w-3 h-3" /></button>
                        <button type="button" onClick={(e) => { e.stopPropagation(); moveClip(c.id, 1); }} className="p-1 rounded hover:bg-white/[0.1] text-[#9AA3B2]"><ArrowDown className="w-3 h-3" /></button>
                        <button type="button" onClick={(e) => { e.stopPropagation(); duplicateClip(c.id); }} className="p-1 rounded hover:bg-white/[0.1] text-[#9AA3B2]"><Copy className="w-3 h-3" /></button>
                        <button type="button" disabled={current.clips.length <= 1} onClick={(e) => { e.stopPropagation(); deleteClip(c.id); }} className="p-1 rounded hover:bg-rose-500/20 text-[#9AA3B2] hover:text-rose-400 disabled:opacity-30"><Trash2 className="w-3 h-3" /></button>
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              {selectedClip && (
                <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4 space-y-2.5 text-[12px]">
                  <h3 className="font-semibold text-white">{cs ? 'Hrany a přechody (vzorky)' : 'Clip Edges & Fades (samples)'}</h3>
                  <div className="grid grid-cols-2 gap-2.5">
                    <label className="space-y-1">
                      <span className="text-[11px] text-[#9AA3B2]">Start (samples)</span>
                      <input
                        type="number"
                        min={0}
                        max={Math.max(0, selectedClip.source_end_sample - 1)}
                        value={selectedClip.source_start_sample}
                        onChange={(e) => updateClip(selectedClip.id, { source_start_sample: Math.max(0, Number(e.target.value) || 0) })}
                        className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="text-[11px] text-[#9AA3B2]">End (samples)</span>
                      <input
                        type="number"
                        min={selectedClip.source_start_sample + 1}
                        max={totalSrc}
                        value={selectedClip.source_end_sample}
                        onChange={(e) =>
                          updateClip(selectedClip.id, {
                            source_end_sample: Math.min(totalSrc, Math.max(selectedClip.source_start_sample + 1, Number(e.target.value) || totalSrc)),
                          })
                        }
                        className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="text-[11px] text-[#9AA3B2]">Fade In (samples)</span>
                      <input
                        type="number"
                        min={0}
                        value={selectedClip.fade_in_samples}
                        onChange={(e) => updateClip(selectedClip.id, { fade_in_samples: Math.max(0, Number(e.target.value) || 0) })}
                        className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="text-[11px] text-[#9AA3B2]">Fade Out (samples)</span>
                      <input
                        type="number"
                        min={0}
                        value={selectedClip.fade_out_samples}
                        onChange={(e) => updateClip(selectedClip.id, { fade_out_samples: Math.max(0, Number(e.target.value) || 0) })}
                        className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="text-[11px] text-[#9AA3B2]">Crossfade In (samples)</span>
                      <input
                        type="number"
                        min={0}
                        value={selectedClip.crossfade_in_samples}
                        onChange={(e) => updateClip(selectedClip.id, { crossfade_in_samples: Math.max(0, Number(e.target.value) || 0) })}
                        className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="text-[11px] text-[#9AA3B2]">Gain (dB)</span>
                      <input
                        type="number"
                        step={0.5}
                        min={-24}
                        max={12}
                        value={selectedClip.gain_db}
                        onChange={(e) => updateClip(selectedClip.id, { gain_db: Number(e.target.value) || 0 })}
                        className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white"
                      />
                    </label>
                  </div>
                </div>
              )}
            </div>
          )}
        </div>

        <footer className="px-5 py-3 border-t border-white/[0.07] flex items-center justify-between gap-3 flex-wrap">
          <input
            value={suffix}
            onChange={(e) => setSuffix(e.target.value)}
            placeholder={cs ? 'Název nové verze' : 'New version suffix'}
            className="bg-[#111318] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12px] text-white w-44"
          />
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={busy || !current}
              onClick={async () => {
                if (!current) return;
                setBusy(true);
                setError(null);
                try {
                  await desktopApi.saveTakeEditState(take.id, JSON.stringify(current));
                  setNotice(cs ? 'Nedestruktivní stav uložen.' : 'Non-destructive edit state saved.');
                } catch (e) {
                  setError(e instanceof Error ? e.message : String(e));
                } finally {
                  setBusy(false);
                }
              }}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] text-[12px] text-white disabled:opacity-40"
            >
              <Save className="w-3.5 h-3.5" /> {cs ? 'Uložit projekt střihu' : 'Save Edit State'}
            </button>
            <button
              type="button"
              disabled={busy || !current}
              onClick={async () => {
                if (!current) return;
                setBusy(true);
                setError(null);
                try {
                  await desktopApi.saveTakeEditState(take.id, JSON.stringify(current));
                  const created = await desktopApi.renderEditedTake(take.id, current, suffix.trim() || 'Edit');
                  await onRenderedTake(created);
                  setNotice(cs ? 'Nová upravená verze vytvořena (originál beze změny).' : 'Rendered new edited take (original untouched).');
                } catch (e) {
                  setError(e instanceof Error ? e.message : String(e));
                } finally {
                  setBusy(false);
                }
              }}
              className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-md bg-[#FF5A36] hover:bg-[#FF6E4E] text-[12px] font-semibold text-white disabled:opacity-40"
            >
              <Wand2 className="w-3.5 h-3.5" /> {cs ? 'Renderovat novou verzi' : 'Render New Take'}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
};
