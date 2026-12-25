import React from 'react';
import { Anchor, FolderOpen, GitFork, Play, Scissors, Star, Upload } from 'lucide-react';
import type { AudioQaReport, SlotId, StyleMatchReport, TakeRecord } from '../types';
import { desktopApi } from '../lib/ipc';
import { WaveformCanvas } from './WaveformCanvas';
import { STRINGS, type Lang } from '../i18n/strings';

interface TakeCardProps {
  lang: Lang;
  index: number;
  take: TakeRecord;
  parentTake: TakeRecord | null;
  selected: boolean;
  isSignedIn: boolean;
  isAnchor: boolean;
  assignedSlot: SlotId | null;
  progress: number;
  onSelect: () => void;
  onPlay: (seekRatio?: number) => void;
  onAssignSlot: (slot: SlotId) => void;
  onToggleAnchor: () => void;
  onFork: () => void;
  onOpenCut: () => void;
  onToggleApprove: () => void;
}

function formatDuration(sec: number): string {
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
}

export const TakeCard: React.FC<TakeCardProps> = ({
  lang,
  index,
  take,
  parentTake,
  selected,
  isSignedIn,
  isAnchor,
  assignedSlot,
  progress,
  onSelect,
  onPlay,
  onAssignSlot,
  onToggleAnchor,
  onFork,
  onOpenCut,
  onToggleApprove,
}) => {
  const t = STRINGS[lang];
  let qa: AudioQaReport | null = null;
  try {
    if (take.qa_json) qa = JSON.parse(take.qa_json) as AudioQaReport;
  } catch {
    qa = null;
  }
  let styleMatch: StyleMatchReport | null = null;
  try {
    if (take.style_match_json) styleMatch = JSON.parse(take.style_match_json) as StyleMatchReport;
  } catch {
    styleMatch = null;
  }

  const diffs: string[] = [];
  if (parentTake) {
    if (parentTake.bpm !== take.bpm) diffs.push(`Δ BPM ${parentTake.bpm}→${take.bpm}`);
    if (parentTake.duration_sec !== take.duration_sec)
      diffs.push(`Δ ${formatDuration(parentTake.duration_sec)}→${formatDuration(take.duration_sec)}`);
    if (parentTake.provider_id !== take.provider_id) diffs.push('Δ model');
    if (parentTake.prompt !== take.prompt) diffs.push('Δ prompt');
  }

  const title = lang === 'cs' ? take.title_cs : take.title_en;

  return (
    <article
      onClick={onSelect}
      className={`rounded-xl p-4 border transition cursor-pointer ${
        selected
          ? 'bg-[#151821] border-[#FF5A36]/60 shadow-[0_0_24px_-12px_rgba(255,90,54,0.45)]'
          : 'bg-[#111318] border-white/[0.07] hover:border-white/[0.15]'
      }`}
    >
      {/* Header row */}
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="text-[11px] font-mono text-[#FF8A3D] bg-[#FF5A36]/15 px-1.5 py-0.5 rounded">
              #{index + 1}
            </span>
            <h3 className="text-[14px] font-semibold text-white truncate">{title}</h3>
            <span className="text-[10.5px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">
              {formatDuration(take.duration_sec)} · {take.duration_bucket}
            </span>
            <span className="text-[10.5px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">
              {take.bpm} BPM
            </span>
            {take.take_role && take.take_role !== 'main' && (
              <span className="text-[10.5px] font-mono px-1.5 py-0.5 rounded bg-[#FF5A36]/12 text-[#FF8A3D] uppercase">
                {take.take_role}
              </span>
            )}
            {styleMatch && (
              <span
                title={
                  styleMatch.warnings.length > 0
                    ? styleMatch.warnings.join('\n')
                    : `${styleMatch.estimated_key} · match OK`
                }
                className={`text-[10.5px] font-mono px-1.5 py-0.5 rounded border ${
                  styleMatch.status === 'locked'
                    ? 'bg-emerald-500/15 border-emerald-500/30 text-emerald-300'
                    : styleMatch.status === 'drift'
                      ? 'bg-amber-500/15 border-amber-500/30 text-amber-300'
                      : 'bg-rose-500/15 border-rose-500/30 text-rose-300'
                }`}
              >
                {lang === 'cs' ? `Shoda ${styleMatch.score_pct}%` : `Style ${styleMatch.score_pct}%`}
              </span>
            )}
            {isAnchor && (
              <span className="flex items-center gap-1 text-[10.5px] font-medium px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                <Anchor className="w-2.5 h-2.5" /> Anchor
              </span>
            )}
            {take.approved && (
              <span className="text-[10.5px] font-medium px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-400">
                ★ {t.approved}
              </span>
            )}
            {take.published_track_id && (
              <span className="text-[10.5px] font-medium px-1.5 py-0.5 rounded bg-sky-500/15 text-sky-300">
                ↑ {take.review_status === 'pending_review' ? 'Pending Review' : 'Published'}
              </span>
            )}
          </div>
          <p className="text-[12px] text-[#9AA3B2] mt-1 line-clamp-2">{take.prompt}</p>
        </div>

        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onPlay();
          }}
          className="w-8 h-8 shrink-0 rounded-full bg-[#FF5A36] hover:bg-[#FF6E4E] text-white flex items-center justify-center transition"
          title="Play (Space)"
        >
          <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
        </button>
      </div>

      {/* Diff pills vs parent */}
      {diffs.length > 0 && (
        <div className="flex items-center gap-1.5 mt-2 flex-wrap">
          {diffs.map((d) => (
            <span
              key={d}
              className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-amber-500/12 text-amber-300 border border-amber-500/20"
            >
              {d}
            </span>
          ))}
        </div>
      )}

      {/* Waveform */}
      <div className="mt-3 bg-[#090A0D] border border-white/[0.05] rounded-lg px-2 py-1.5">
        <WaveformCanvas
          peaksHex={take.peaks_hex}
          progress={progress}
          height={44}
          onSeek={(ratio) => onPlay(ratio)}
        />
      </div>

      {/* Footer: QA + Actions */}
      <div className="mt-3 flex items-center justify-between gap-2 flex-wrap">
        <div className="flex items-center gap-2 text-[11px] font-mono text-[#687283]">
          {qa && (
            <span className={qa.passed ? 'text-emerald-400' : 'text-amber-400'}>
              {qa.passed ? '✓' : '⚠'} {qa.estimated_lufs.toFixed(1)} LUFS
            </span>
          )}
          {qa?.has_ai_act_marker && <span>✓ AI Act Art.50</span>}
          <span>seed {take.seed}</span>
          <span>{take.audio_format.toUpperCase()}</span>
        </div>

        <div className="flex items-center gap-1.5 flex-wrap" onClick={(e) => e.stopPropagation()}>
          <div className="flex items-center gap-0.5">
            {(['A', 'B', 'C', 'D'] as SlotId[]).map((slot) => (
              <button
                key={slot}
                type="button"
                onClick={() => onAssignSlot(slot)}
                className={`px-1.5 py-1 rounded text-[10.5px] font-mono border transition ${
                  assignedSlot === slot
                    ? 'bg-[#FF5A36]/20 border-[#FF5A36]/50 text-[#FF8A3D]'
                    : 'bg-white/[0.03] border-white/[0.07] text-[#9AA3B2] hover:text-white'
                }`}
              >
                {slot}
              </button>
            ))}
          </div>
          <button
            type="button"
            onClick={onToggleAnchor}
            title={lang === 'cs' ? 'Připnout jako kotvu stylu projektu (Style DNA)' : 'Pin as Project Style Anchor'}
            className={`flex items-center gap-1 px-2 py-1 rounded text-[11px] border transition ${
              isAnchor
                ? 'bg-emerald-500/20 border-emerald-500/40 text-emerald-300'
                : 'bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.07] text-[#C4CBD6]'
            }`}
          >
            <Anchor className="w-3 h-3" />
          </button>
          <button
            type="button"
            onClick={onFork}
            className="flex items-center gap-1 px-2 py-1 rounded text-[11px] bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] text-[#C4CBD6] transition"
          >
            <GitFork className="w-3 h-3" /> {t.fork}
          </button>
          <button
            type="button"
            onClick={onOpenCut}
            className="flex items-center gap-1 px-2 py-1 rounded text-[11px] bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] text-[#C4CBD6] transition"
          >
            <Scissors className="w-3 h-3" /> {t.cut}
          </button>
          {take.file_path && (
            <button
              type="button"
              onClick={() => void desktopApi.revealInFinder(take.file_path!)}
              title={lang === 'cs' ? 'Zobrazit ve složce' : 'Show in folder'}
              className="p-1 rounded bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] text-[#9AA3B2] hover:text-white transition"
            >
              <FolderOpen className="w-3 h-3" />
            </button>
          )}
          <button
            type="button"
            onClick={onToggleApprove}
            className={`flex items-center gap-1 px-2 py-1 rounded text-[11px] font-medium border transition ${
              take.approved
                ? 'bg-emerald-500/20 border-emerald-500/40 text-emerald-300'
                : 'bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.07] text-white'
            }`}
          >
            <Star className={`w-3 h-3 ${take.approved ? 'fill-emerald-300' : ''}`} /> {take.approved ? t.approved : t.approve}
          </button>
          {isSignedIn && take.approved && !take.published_track_id && (
            <button
              type="button"
              onClick={onSelect}
              className="flex items-center gap-1 px-2 py-1 rounded text-[11px] font-medium bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 border border-[#FF5A36]/40 text-[#FF8A3D] transition"
            >
              <Upload className="w-3 h-3" /> {t.publish}
            </button>
          )}
        </div>
      </div>
    </article>
  );
};
