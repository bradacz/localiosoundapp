import React from 'react';
import { Pause, Play, Repeat, Volume2 } from 'lucide-react';
import type { TransportSnapshot } from '../lib/audio-engine';
import type { SlotId } from '../types';

interface TransportBarProps {
  snap: TransportSnapshot;
  onTogglePlay: () => void;
  onSeek: (sec: number) => void;
  onSelectSlot: (slot: SlotId) => void;
  onToggleLoop: () => void;
  onToggleLoudnessMatch: () => void;
}

const SLOT_COLORS: Record<SlotId, string> = {
  A: 'bg-[#FF5A36] text-white',
  B: 'bg-sky-500 text-white',
  C: 'bg-emerald-500 text-white',
  D: 'bg-amber-500 text-white',
};

function fmt(sec: number): string {
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
}

export const TransportBar: React.FC<TransportBarProps> = ({
  snap,
  onTogglePlay,
  onSeek,
  onSelectSlot,
  onToggleLoop,
  onToggleLoudnessMatch,
}) => {
  const activeLabel = snap.slotLabels[snap.activeSlot];

  return (
    <footer className="h-12 shrink-0 bg-[#0D0F14] border-t border-white/[0.07] px-4 flex items-center gap-3.5">
      <div className="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          onClick={onTogglePlay}
          className="w-7 h-7 rounded-full bg-[#FF5A36] hover:bg-[#FF6E4E] text-white flex items-center justify-center transition"
          title="Play / Pause (Space)"
        >
          {snap.isPlaying ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />}
        </button>
        <button
          type="button"
          onClick={onToggleLoop}
          className={`p-1.5 rounded transition ${snap.loop ? 'text-[#FF5A36] bg-[#FF5A36]/15' : 'text-[#687283] hover:text-white'}`}
          title="Loop (L)"
        >
          <Repeat className="w-3.5 h-3.5" />
        </button>
      </div>

      <div className="min-w-0 w-[170px] shrink-0">
        <div className="text-[12px] font-medium text-white truncate">{activeLabel || '—'}</div>
        <div className="text-[10px] font-mono text-[#687283]">Slot {snap.activeSlot}</div>
      </div>

      <div className="flex-1 flex items-center gap-2.5 min-w-0">
        <span className="text-[11px] font-mono text-[#9AA3B2] w-10 text-right">{fmt(snap.currentTime)}</span>
        <input
          type="range"
          min={0}
          max={Math.max(1, snap.duration)}
          step={0.1}
          value={Math.min(snap.currentTime, snap.duration)}
          onChange={(e) => onSeek(Number(e.target.value))}
          className="flex-1 accent-[#FF5A36] h-1"
        />
        <span className="text-[11px] font-mono text-[#687283] w-10">{fmt(snap.duration)}</span>
      </div>

      {/* Loudness Match toggle for fair A/B/C/D comparison */}
      <button
        type="button"
        onClick={onToggleLoudnessMatch}
        title="LUFS Match (-16 LUFS)"
        className={`flex items-center gap-1 px-2 py-1 rounded-md text-[10.5px] font-mono border shrink-0 transition ${
          snap.loudnessMatch
            ? 'bg-emerald-500/15 border-emerald-500/35 text-emerald-300'
            : 'bg-white/[0.04] border-white/[0.08] text-[#687283] hover:text-white'
        }`}
      >
        <Volume2 className="w-3 h-3" /> LUFS
      </button>

      {/* Synchronized A/B/C/D Switch */}
      <div className="flex items-center bg-[#090A0D] border border-white/[0.08] rounded-md p-0.5 shrink-0">
        {(['A', 'B', 'C', 'D'] as SlotId[]).map((s, idx) => (
          <button
            key={s}
            type="button"
            onClick={() => onSelectSlot(s)}
            className={`px-2 py-0.5 rounded text-[11px] font-mono transition ${
              snap.activeSlot === s
                ? SLOT_COLORS[s]
                : snap.slotLabels[s]
                  ? 'text-[#C4CBD6] hover:text-white'
                  : 'text-[#687283] hover:text-white'
            }`}
            title={`Slot ${s} (${idx + 1})${snap.slotLabels[s] ? `: ${snap.slotLabels[s]}` : ''}`}
          >
            {s}
          </button>
        ))}
      </div>
    </footer>
  );
};
