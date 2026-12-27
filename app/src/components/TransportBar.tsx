import React from 'react';
import { Pause, Play, Repeat, Square, Volume2 } from 'lucide-react';
import type { TransportSnapshot } from '../lib/audio-engine';
import type { SlotId } from '../types';
import type { Lang } from '../i18n/strings';

interface TransportBarProps {
  lang?: Lang;
  snap: TransportSnapshot;
  onTogglePlay: () => void;
  onPlay?: () => void;
  onPause?: () => void;
  onStop: () => void;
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
  lang = 'cs',
  snap,
  onTogglePlay,
  onPlay,
  onPause,
  onStop,
  onSeek,
  onSelectSlot,
  onToggleLoop,
  onToggleLoudnessMatch,
}) => {
  const cs = lang === 'cs';
  const activeLabel = snap.slotLabels[snap.activeSlot];
  const canStop = snap.hasAudio;

  return (
    <footer className="h-12 shrink-0 bg-[#0D0F14] border-t border-white/[0.07] px-4 flex items-center gap-3.5">
      <div className="flex items-center gap-1 shrink-0">
        <button
          type="button"
          disabled={!snap.hasAudio || snap.isPlaying}
          onClick={() => {
            if (onPlay) onPlay();
            else if (!snap.isPlaying) onTogglePlay();
          }}
          className="w-7 h-7 rounded-full bg-[#FF5A36] hover:bg-[#FF6E4E] disabled:opacity-40 text-white flex items-center justify-center transition"
          title={cs ? 'Přehrát (Mezerník)' : 'Play (Space)'}
          aria-label={cs ? 'Přehrát' : 'Play'}
        >
          <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
        </button>
        <button
          type="button"
          disabled={!snap.hasAudio || !snap.isPlaying}
          onClick={() => {
            if (onPause) onPause();
            else if (snap.isPlaying) onTogglePlay();
          }}
          className={`w-7 h-7 rounded-md border flex items-center justify-center transition disabled:opacity-35 ${
            snap.isPlaying
              ? 'bg-amber-500/20 hover:bg-amber-500/30 border-amber-500/40 text-amber-300'
              : 'bg-white/[0.05] border-white/[0.08] text-[#687283]'
          }`}
          title={cs ? 'Pozastavit (Mezerník)' : 'Pause (Space)'}
          aria-label={cs ? 'Pozastavit' : 'Pause'}
        >
          <Pause className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          disabled={!canStop}
          onClick={onStop}
          className="w-7 h-7 rounded-md bg-white/[0.06] hover:bg-white/[0.14] border border-white/[0.08] disabled:opacity-30 text-[#C4CBD6] hover:text-white flex items-center justify-center transition"
          title={cs ? 'Zastavit (Stop)' : 'Stop'}
          aria-label={cs ? 'Zastavit' : 'Stop'}
        >
          <Square className="w-3 h-3 fill-current" />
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
        <div className={`text-[10px] font-mono truncate ${snap.error ? 'text-rose-400' : 'text-[#687283]'}`} title={snap.error || undefined}>
          {snap.error ? snap.error : `Slot ${snap.activeSlot}`}
        </div>
      </div>

      <div className="flex-1 flex items-center gap-2.5 min-w-0">
        <span className="text-[11px] font-mono text-[#9AA3B2] w-10 text-right">{fmt(snap.currentTime)}</span>
        <input
          type="range"
          disabled={!snap.hasAudio}
          min={0}
          max={Math.max(1, snap.duration)}
          step={0.1}
          value={Math.min(snap.currentTime, Math.max(1, snap.duration))}
          onChange={(e) => onSeek(Number(e.target.value))}
          className="flex-1 accent-[#FF5A36] h-1 disabled:opacity-35"
        />
        <span className="text-[11px] font-mono text-[#687283] w-10">{snap.hasAudio ? fmt(snap.duration) : '—'}</span>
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
