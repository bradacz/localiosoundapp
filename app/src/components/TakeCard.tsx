import React from 'react';
import { Anchor, GitFork, Pause, Play, Sparkles, Square, Star } from 'lucide-react';
import type { AudioQaReport, SlotId, StyleMatchReport, TakeRecord } from '../types';
import { WaveformCanvas, type WaveformStyle } from './WaveformCanvas';
import {
  describePublishStatus,
  isCuratorMetadataOwnedByAccount,
  publishStatusBadgeClasses,
} from '../lib/publishStatus';
import { STRINGS, type Lang } from '../i18n/strings';

interface TakeCardProps {
  lang: Lang;
  index: number;
  take: TakeRecord;
  parentTake: TakeRecord | null;
  selected: boolean;
  currentAccountId?: string | null;
  cloudStatusUnverified?: boolean;
  isAnchor: boolean;
  assignedSlot: SlotId | null;
  progress: number;
  currentTime?: number;
  totalDuration?: number;
  waveformStyle?: WaveformStyle;
  isPlaying?: boolean;
  isLoadedActive?: boolean;
  onSelect: () => void;
  onPlay: (seekRatio?: number) => void;
  onSeek?: (ratio: number) => void;
  onPause?: () => void;
  onStop?: () => void;
  onAssignSlot: (slot: SlotId) => void;
  onFork: () => void;
  onGenerateSimilar?: () => void;
  onToggleApprove: () => void;
  onOpenPublishHelp?: () => void;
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
  currentAccountId = null,
  cloudStatusUnverified = false,
  isAnchor,
  assignedSlot,
  progress,
  currentTime = 0,
  totalDuration,
  waveformStyle = 'ribbon',
  isPlaying = false,
  isLoadedActive = false,
  onSelect,
  onPlay,
  onSeek,
  onPause,
  onStop,
  onAssignSlot,
  onFork,
  onGenerateSimilar,
  onToggleApprove,
  onOpenPublishHelp,
}) => {
  const t = STRINGS[lang];
  const cs = lang === 'cs';
  const isImported =
    take.source_origin_kind === 'imported' || take.provider_origin.startsWith('import:');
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

  const title = cs ? take.title_cs : take.title_en;
  const isDemo =
    take.provider_origin.startsWith('demo:') || take.model_revision.toLowerCase().endsWith('-demo');
  const isDspSynth =
    take.provider_origin.startsWith('dsp:') || take.model_revision.toLowerCase().includes('+dsp-synth');
  const durMismatch =
    typeof take.requested_duration_sec === 'number' &&
    take.requested_duration_sec > 0 &&
    Math.abs(take.requested_duration_sec - take.duration_sec) > 1;
  const showRoleBadge =
    Boolean(take.take_role) &&
    take.take_role !== 'main' &&
    !(isImported && (take.take_role ?? '').toLowerCase() === 'import');

  return (
    <article
      onClick={onSelect}
      className={`group rounded-xl p-3.5 border transition cursor-pointer ${
        selected
          ? isImported
            ? 'bg-[#151821] border-sky-400/60 shadow-[0_0_24px_-12px_rgba(56,189,248,0.4)]'
            : 'bg-[#151821] border-[#FF5A36]/60 shadow-[0_0_24px_-12px_rgba(255,90,54,0.45)]'
          : 'bg-[#111318] border-white/[0.07] hover:border-white/[0.15]'
      }`}
    >
      {/* Header row — clean max-3 visual hierarchy */}
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 flex-wrap">
            <span
              className={`text-[11px] font-mono font-semibold px-1.5 py-0.5 rounded ${
                isImported
                  ? 'text-sky-300 bg-sky-500/15'
                  : 'text-[#FF8A3D] bg-[#FF5A36]/15'
              }`}
            >
              #{index + 1}
            </span>

            {take.color_label && (
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  take.color_label === 'red'
                    ? 'bg-rose-400'
                    : take.color_label === 'amber'
                      ? 'bg-amber-400'
                      : take.color_label === 'green'
                        ? 'bg-emerald-400'
                        : take.color_label === 'blue'
                          ? 'bg-sky-400'
                          : take.color_label === 'purple'
                            ? 'bg-purple-400'
                            : 'bg-pink-400'
                }`}
                title={take.color_label}
              />
            )}

            <h3 className="text-[14px] font-semibold text-white truncate">{title}</h3>

            {/* Single calm mono readout: duration · BPM */}
            <span className="text-[11.5px] font-mono text-[#9AA3B2] whitespace-nowrap">
              {formatDuration(take.duration_sec)}
              {durMismatch ? ` (req ${formatDuration(take.requested_duration_sec!)})` : ''} · {take.bpm} BPM
            </span>

            {/* At most one origin/type pill */}
            {isImported ? (
              <span className="text-[10.5px] font-medium px-2 py-0.5 rounded-full bg-sky-500/15 text-sky-300 whitespace-nowrap">
                {cs ? 'Import' : 'Imported'}
              </span>
            ) : isDemo ? (
              <span className="text-[10.5px] font-mono font-semibold px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-300 whitespace-nowrap">
                DEMO
              </span>
            ) : isDspSynth ? (
              <span className="text-[10.5px] font-mono font-semibold px-2 py-0.5 rounded-full bg-sky-500/15 text-sky-300 whitespace-nowrap">
                DSP
              </span>
            ) : showRoleBadge ? (
              <span className="text-[10.5px] font-mono px-2 py-0.5 rounded-full bg-[#FF5A36]/12 text-[#FF8A3D] uppercase whitespace-nowrap">
                {take.take_role}
              </span>
            ) : null}

            {/* Unified Style Match + Anchor pill */}
            {styleMatch ? (
              <span
                title={
                  styleMatch.warnings.length > 0
                    ? styleMatch.warnings.join('\n')
                    : `${styleMatch.estimated_key} · match OK`
                }
                className={`inline-flex items-center gap-1 text-[10.5px] font-mono px-2 py-0.5 rounded-full border whitespace-nowrap ${
                  styleMatch.status === 'locked'
                    ? 'bg-emerald-500/12 border-emerald-500/30 text-emerald-300'
                    : styleMatch.status === 'drift'
                      ? 'bg-amber-500/12 border-amber-500/30 text-amber-300'
                      : 'bg-rose-500/12 border-rose-500/30 text-rose-300'
                }`}
              >
                {isAnchor && <Anchor className="w-2.5 h-2.5" />}
                {cs ? `Shoda ${styleMatch.score_pct}%` : `Style ${styleMatch.score_pct}%`}
              </span>
            ) : isAnchor ? (
              <span className="inline-flex items-center gap-1 text-[10.5px] font-medium px-2 py-0.5 rounded-full bg-emerald-500/12 text-emerald-300 whitespace-nowrap">
                <Anchor className="w-2.5 h-2.5" /> Anchor
              </span>
            ) : null}

            {take.branch_name && (
              <span className="text-[10.5px] font-mono px-2 py-0.5 rounded-full bg-purple-500/15 text-purple-300 whitespace-nowrap">
                {take.branch_name}
              </span>
            )}

            {take.revision_of_track_id && (
              <span className="text-[10.5px] font-mono px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-300 whitespace-nowrap">
                {cs ? 'revize' : 'revision'}
              </span>
            )}

            {typeof take.rating === 'number' && take.rating >= 1 && (
              <span
                className="text-[10.5px] font-mono px-1.5 py-0.5 rounded-full bg-amber-500/12 text-amber-300 whitespace-nowrap"
                title={cs ? 'Hodnocení kvality' : 'Quality rating'}
              >
                {take.rating}/5
              </span>
            )}

            {take.published_track_id && (() => {
              const owned = isCuratorMetadataOwnedByAccount(
                take,
                currentAccountId,
                cloudStatusUnverified,
              );
              const st = describePublishStatus({
                review_status: owned ? take.review_status : null,
                published_visibility: owned ? take.published_visibility : null,
                lang,
                unverified: owned ? cloudStatusUnverified : true,
              });
              return (
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpenPublishHelp?.();
                  }}
                  className={`text-[10.5px] font-medium px-2 py-0.5 rounded-full hover:brightness-125 transition whitespace-nowrap ${publishStatusBadgeClasses(st.tone)}`}
                  title={cs ? `${st.label} — kliknutím otevřete nápovědu` : `${st.label} — click for help`}
                >
                  ↑ {st.label}
                </button>
              );
            })()}
          </div>

          <p className="text-[12px] text-[#9AA3B2] mt-1 line-clamp-1">{take.prompt}</p>
        </div>

        {/* Transport buttons */}
        <div className="flex items-center gap-1 shrink-0">
          <button
            type="button"
            disabled={isPlaying}
            onClick={(e) => {
              e.stopPropagation();
              onPlay();
            }}
            className={`w-7 h-7 rounded-full disabled:opacity-45 text-white flex items-center justify-center transition ${
              isImported
                ? 'bg-sky-500 hover:bg-sky-400'
                : 'bg-[#FF5A36] hover:bg-[#FF6E4E]'
            }`}
            title={cs ? 'Přehrát (Mezerník)' : 'Play (Space)'}
            aria-label={cs ? 'Přehrát' : 'Play'}
          >
            <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
          </button>
          <button
            type="button"
            disabled={!isPlaying || !onPause}
            onClick={(e) => {
              e.stopPropagation();
              onPause?.();
            }}
            className={`w-7 h-7 rounded-md border flex items-center justify-center transition disabled:opacity-40 ${
              isPlaying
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
            disabled={!onStop || (!isPlaying && !isLoadedActive)}
            onClick={(e) => {
              e.stopPropagation();
              onStop?.();
            }}
            className="w-7 h-7 rounded-md bg-white/[0.06] hover:bg-white/[0.14] border border-white/[0.08] text-[#C4CBD6] hover:text-white disabled:opacity-35 flex items-center justify-center transition"
            title={cs ? 'Zastavit (Stop)' : 'Stop'}
            aria-label={cs ? 'Zastavit' : 'Stop'}
          >
            <Square className="w-3 h-3 fill-current" />
          </button>
        </div>
      </div>

      {/* Diff pills vs parent */}
      {diffs.length > 0 && (
        <div className="flex items-center gap-1.5 mt-2 flex-wrap">
          {diffs.map((d) => (
            <span
              key={d}
              className="text-[10.5px] font-mono px-1.5 py-0.5 rounded bg-amber-500/12 text-amber-300 border border-amber-500/20"
            >
              {d}
            </span>
          ))}
        </div>
      )}

      {/* Waveform + live time readout */}
      <div className="mt-2.5 bg-[#090A0D] border border-white/[0.05] rounded-lg px-2 py-1.5 space-y-1">
        <WaveformCanvas
          peaksHex={take.peaks_hex}
          progress={progress}
          height={42}
          variant={isImported ? 'imported' : 'default'}
          styleMode={waveformStyle}
          onSeek={(ratio) => (onSeek ? onSeek(ratio) : onPlay(ratio))}
        />
        <div className="flex items-center justify-between text-[10.5px] font-mono tabular-nums px-0.5">
          <span
            className={
              isPlaying || (isLoadedActive && currentTime > 0)
                ? isImported
                  ? 'text-sky-400'
                  : 'text-[#FF8A3D]'
                : 'text-[#687283]'
            }
          >
            {formatDuration(isLoadedActive ? currentTime : 0)}
          </span>
          <span className="text-[#687283]">
            {formatDuration(totalDuration && totalDuration > 0 ? totalDuration : take.duration_sec)}
          </span>
        </div>
      </div>

      {/* Calm Footer: Essential QA + Clean Actions */}
      <div className="mt-2.5 flex items-center justify-between gap-2 flex-wrap">
        <div
          className="flex items-center gap-2 text-[11px] font-mono text-[#687283]"
          title={`seed ${take.seed} · ${take.audio_format.toUpperCase()}`}
        >
          {qa && (
            <span className={qa.passed ? 'text-emerald-400' : 'text-amber-400'}>
              {qa.passed ? '✓' : '⚠'} {qa.estimated_lufs.toFixed(1)} LUFS
            </span>
          )}
          {qa?.has_ai_act_marker && <span>· AI Act Art.50</span>}
          {isImported && <span>· {cs ? 'Soukromý lokální soubor' : 'Private local'}</span>}
        </div>

        <div className="flex items-center gap-1.5 flex-wrap" onClick={(e) => e.stopPropagation()}>
          {/* A/B/C/D slots + Fork gently dimmed until card is hovered, selected, or assigned */}
          <div
            className={`flex items-center gap-1 transition-opacity ${
              selected || assignedSlot ? 'opacity-100' : 'opacity-55 group-hover:opacity-100'
            }`}
          >
            <div className="flex items-center gap-0.5">
              {(['A', 'B', 'C', 'D'] as SlotId[]).map((slot) => (
                <button
                  key={slot}
                  type="button"
                  onClick={() => onAssignSlot(slot)}
                  className={`px-1.5 py-0.5 rounded text-[10.5px] font-mono border transition ${
                    assignedSlot === slot
                      ? 'bg-[#FF5A36]/20 border-[#FF5A36]/50 text-[#FF8A3D]'
                      : 'bg-white/[0.03] border-white/[0.07] text-[#9AA3B2] hover:text-white'
                  }`}
                >
                  {slot}
                </button>
              ))}
            </div>
            {!isImported && (
              <button
                type="button"
                onClick={onFork}
                className="flex items-center gap-1 px-2 py-1 rounded-md text-[11px] bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] text-[#C4CBD6] transition"
              >
                <GitFork className="w-3 h-3" /> {t.fork}
              </button>
            )}
          </div>

          {onGenerateSimilar && take.status === 'ready' && (
            <button
              type="button"
              onClick={onGenerateSimilar}
              title={
                cs
                  ? 'Vygenerovat novou skladbu v podobném stylu (zvolená délka a tempo)'
                  : 'Generate a new track in a similar style (custom length & tempo)'
              }
              className={`flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] border transition ${
                isImported
                  ? 'bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 border-[#FF5A36]/40 text-[#FF8A3D] font-medium'
                  : 'bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.07] text-[#C4CBD6]'
              }`}
            >
              <Sparkles className="w-3 h-3" /> {cs ? 'Podobná' : 'Similar'}
            </button>
          )}

          <button
            type="button"
            onClick={onToggleApprove}
            title={
              cs
                ? 'Označit jako vybranou verzi (chráněno před úklidem)'
                : 'Mark as kept version (protected from cleanup)'
            }
            className={`flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-medium border transition ${
              take.approved
                ? 'bg-emerald-500/20 border-emerald-500/40 text-emerald-300'
                : 'bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.07] text-white'
            }`}
          >
            <Star className={`w-3 h-3 ${take.approved ? 'fill-emerald-300' : ''}`} />{' '}
            {take.approved ? t.approved : t.approve}
          </button>
        </div>
      </div>
    </article>
  );
};
