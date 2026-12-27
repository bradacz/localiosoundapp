import React, { useState } from 'react';
import {
  AlertTriangle,
  ExternalLink,
  Layers,
  Pause,
  Play,
  RefreshCw,
  Trash2,
  UploadCloud,
  X,
} from 'lucide-react';
import type {
  GenerationJobRecord,
  SessionRecord,
  TakeCutRecord,
  TakeRecord,
  UploadQueueRecord,
} from '../types';
import {
  describePublishStatus,
  isCuratorMetadataOwnedByAccount,
  publishStatusBadgeClasses,
} from '../lib/publishStatus';
import type { Lang } from '../i18n/strings';

interface QueueViewProps {
  lang: Lang;
  items: UploadQueueRecord[];
  generationJobs?: GenerationJobRecord[];
  queuePaused?: boolean;
  onToggleQueuePaused?: () => void;
  onRunGenerationJob?: (jobId: string, confirmUnknownRetry?: boolean) => Promise<void>;
  onCancelGenerationJob?: (jobId: string) => Promise<void>;
  onClearFinishedGenerationJobs?: () => Promise<void>;
  takes?: TakeRecord[];
  cuts?: TakeCutRecord[];
  sessions?: SessionRecord[];
  currentAccountId?: string | null;
  isTrackUnverified?: (trackId: string | null | undefined) => boolean;
  onOpenTake?: (takeId: string, sessionId?: string) => void;
  onVerifyStatuses?: () => Promise<void>;
  onRetry?: (id: string) => Promise<void>;
}

function formatCost(job: GenerationJobRecord, cs: boolean): string {
  if (job.estimated_cost_unit === 'local_free') {
    return cs ? '0 kr. · lokální' : '0 cr. · local';
  }
  if (job.estimated_cost_unit === 'credits') {
    const amt = job.estimated_cost_amount ?? 0;
    return `≈ ${amt} ${cs ? 'kr.' : 'cr.'}`;
  }
  return cs ? 'cena neznámá (BYOK)' : 'price unknown (BYOK)';
}

function genStatusClasses(status: string): string {
  switch (status) {
    case 'completed':
      return 'bg-emerald-500/15 text-emerald-300';
    case 'running':
      return 'bg-sky-500/15 text-sky-300';
    case 'queued':
      return 'bg-white/[0.08] text-[#C4CBD6]';
    case 'unknown_outcome':
      return 'bg-amber-500/20 border border-amber-500/40 text-amber-300';
    case 'cancelled':
      return 'bg-white/[0.05] text-[#687283]';
    default:
      return 'bg-rose-500/15 text-rose-300';
  }
}

export const QueueView: React.FC<QueueViewProps> = ({
  lang,
  items,
  generationJobs = [],
  queuePaused = false,
  onToggleQueuePaused,
  onRunGenerationJob,
  onCancelGenerationJob,
  onClearFinishedGenerationJobs,
  takes = [],
  cuts = [],
  sessions = [],
  currentAccountId = null,
  isTrackUnverified,
  onOpenTake,
  onVerifyStatuses,
  onRetry,
}) => {
  const cs = lang === 'cs';
  const hasActiveGen = generationJobs.some((j) =>
    ['queued', 'running', 'failed', 'unknown_outcome'].includes(j.status),
  );
  const [tab, setTab] = useState<'generation' | 'upload'>(hasActiveGen ? 'generation' : 'upload');
  const [busyId, setBusyId] = useState<string | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [confirmUnknownJob, setConfirmUnknownJob] = useState<GenerationJobRecord | null>(null);

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-4 max-w-5xl">
      <div className="flex items-center justify-between gap-3 flex-wrap">
        <div className="flex items-center gap-3 flex-wrap">
          <h1 className="text-[22px] font-bold text-white font-display flex items-center gap-2">
            {tab === 'generation' ? (
              <Layers className="w-5 h-5 text-[#FF5A36]" />
            ) : (
              <UploadCloud className="w-5 h-5 text-[#FF5A36]" />
            )}
            {cs ? 'Fronty úloh' : 'Job Queues'}
          </h1>
          <div className="flex items-center gap-1 bg-[#111318] border border-white/[0.08] rounded-lg p-1 text-[12px]">
            <button
              type="button"
              onClick={() => setTab('generation')}
              className={`px-3 py-1 rounded-md font-medium transition ${
                tab === 'generation' ? 'bg-[#FF5A36] text-white' : 'text-[#9AA3B2] hover:text-white'
              }`}
            >
              {cs ? `Generování (${generationJobs.length})` : `Generation (${generationJobs.length})`}
            </button>
            <button
              type="button"
              onClick={() => setTab('upload')}
              className={`px-3 py-1 rounded-md font-medium transition ${
                tab === 'upload' ? 'bg-[#FF5A36] text-white' : 'text-[#9AA3B2] hover:text-white'
              }`}
            >
              {cs ? `Publikace (${items.length})` : `Uploads (${items.length})`}
            </button>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {tab === 'generation' && onToggleQueuePaused && (
            <button
              type="button"
              onClick={onToggleQueuePaused}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-white"
            >
              {queuePaused ? <Play className="w-3.5 h-3.5" /> : <Pause className="w-3.5 h-3.5" />}
              {queuePaused ? (cs ? 'Obnovit frontu' : 'Resume queue') : (cs ? 'Pozastavit další' : 'Pause queue')}
            </button>
          )}
          {tab === 'generation' && onClearFinishedGenerationJobs && (
            <button
              type="button"
              onClick={() => void onClearFinishedGenerationJobs()}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-[#C4CBD6]"
            >
              <Trash2 className="w-3.5 h-3.5" />
              {cs ? 'Vyčistit hotové' : 'Clear finished'}
            </button>
          )}
          {tab === 'upload' && onVerifyStatuses && (
            <button
              type="button"
              disabled={verifying}
              onClick={async () => {
                setVerifying(true);
                try {
                  await onVerifyStatuses();
                } finally {
                  setVerifying(false);
                }
              }}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-white"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${verifying ? 'animate-spin' : ''}`} />
              {cs ? 'Ověřit stavy nyní' : 'Verify statuses now'}
            </button>
          )}
        </div>
      </div>

      {tab === 'generation' ? (
        <div className="space-y-2">
          {generationJobs.map((job) => {
            const session = sessions.find((s) => s.id === job.session_id);
            const resultTake = job.result_take_id ? takes.find((t) => t.id === job.result_take_id) : undefined;
            return (
              <div
                key={job.id}
                className="flex items-center justify-between gap-3 px-4 py-3 rounded-xl bg-[#111318] border border-white/[0.07] flex-wrap"
              >
                <div className="min-w-0 flex-1 space-y-0.5">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-[13px] font-medium text-white truncate max-w-md">{job.prompt}</span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">
                      {job.variant_index}/{job.variant_total}
                    </span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">
                      seed {job.seed}
                    </span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-sky-300">
                      {formatCost(job, cs)}
                    </span>
                  </div>
                  <div className="text-[11px] text-[#687283]">
                    {session ? `${session.title} · ` : ''}
                    {job.provider_kind}
                    {job.model_revision ? ` (${job.model_revision})` : ''}
                    {job.duration_ms != null ? ` · ${(job.duration_ms / 1000).toFixed(1)}s` : ''}
                    {' · '}
                    {new Date(job.estimated_at).toLocaleTimeString(cs ? 'cs-CZ' : 'en-US')}
                  </div>
                  {job.error_message && (
                    <div
                      className={`text-[11px] mt-1 break-words ${
                        job.status === 'unknown_outcome' ? 'text-amber-300' : 'text-rose-400'
                      }`}
                    >
                      {job.error_message}
                    </div>
                  )}
                </div>

                <div className="flex items-center gap-2 shrink-0 flex-wrap">
                  {resultTake && onOpenTake && (
                    <button
                      type="button"
                      onClick={() => onOpenTake(resultTake.id, resultTake.session_id)}
                      className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[11px] text-[#C4CBD6]"
                    >
                      <ExternalLink className="w-3 h-3" />
                      {cs ? 'Otevřít' : 'Open'}
                    </button>
                  )}
                  {onCancelGenerationJob && ['queued', 'failed', 'unknown_outcome'].includes(job.status) && (
                    <button
                      type="button"
                      disabled={busyId === job.id}
                      onClick={async () => {
                        setBusyId(job.id);
                        try {
                          await onCancelGenerationJob(job.id);
                        } finally {
                          setBusyId(null);
                        }
                      }}
                      className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.05] hover:bg-white/[0.12] text-[11px] text-[#9AA3B2]"
                    >
                      <X className="w-3 h-3" />
                      {cs ? 'Zrušit' : 'Cancel'}
                    </button>
                  )}
                  {onRunGenerationJob && (job.status === 'failed' || job.status === 'queued') && (
                    <button
                      type="button"
                      disabled={busyId === job.id}
                      onClick={async () => {
                        setBusyId(job.id);
                        try {
                          await onRunGenerationJob(job.id, false);
                        } finally {
                          setBusyId(null);
                        }
                      }}
                      className="flex items-center gap-1 px-2.5 py-1 rounded bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 text-[11px] text-[#FF8A3D]"
                    >
                      <RefreshCw className={`w-3 h-3 ${busyId === job.id ? 'animate-spin' : ''}`} />
                      {job.status === 'queued' ? (cs ? 'Spustit' : 'Run') : (cs ? 'Opakovat' : 'Retry')}
                    </button>
                  )}
                  {onRunGenerationJob && job.status === 'unknown_outcome' && (
                    <button
                      type="button"
                      disabled={busyId === job.id}
                      onClick={() => setConfirmUnknownJob(job)}
                      className="flex items-center gap-1 px-2.5 py-1 rounded bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/40 text-[11px] text-amber-300"
                    >
                      <AlertTriangle className="w-3 h-3" />
                      {cs ? 'Znovu spustit…' : 'Retry…'}
                    </button>
                  )}
                  <span className={`text-[10.5px] font-mono px-2 py-0.5 rounded ${genStatusClasses(job.status)}`}>
                    {job.status === 'unknown_outcome'
                      ? (cs ? 'Výsledek neznámý' : 'Unknown outcome')
                      : job.status}
                  </span>
                </div>
              </div>
            );
          })}
          {generationJobs.length === 0 && (
            <div className="py-12 text-center text-[13px] text-[#687283] bg-[#111318] border border-white/[0.07] rounded-xl">
              {cs ? 'Fronta generování je prázdná.' : 'Generation queue is empty.'}
            </div>
          )}
        </div>
      ) : (
        <div className="space-y-2">
          {items.map((item) => {
            const take = takes.find((t) => t.id === item.take_id);
            const cut = item.cut_id ? cuts.find((c) => c.id === item.cut_id) : undefined;
            const session = take ? sessions.find((s) => s.id === take.session_id) : undefined;
            const baseTitle = take ? (cs ? take.title_cs : take.title_en) : item.track_id || item.take_id;
            const title = cut ? `${baseTitle} — ${cut.label}` : baseTitle;
            const itemType = item.cut_id ? (cs ? 'Výřez' : 'Cut') : (cs ? 'Skladba' : 'Take');
            // For cut uploads, read status strictly from the cut record (never fall back to parent take!)
            const targetEntity = item.cut_id ? cut : take;
            const entityTrackId = item.cut_id
              ? (cut?.published_track_id ?? item.track_id)
              : (take?.published_track_id ?? item.track_id);
            const entityUnverified =
              Boolean(item.cut_id && !cut) ||
              (isTrackUnverified?.(entityTrackId) ?? false);
            const entityOwned = isCuratorMetadataOwnedByAccount(
              targetEntity,
              currentAccountId,
              entityUnverified,
            );
            const entityReviewStatus = entityOwned ? targetEntity?.review_status : null;
            const entityVisibility = entityOwned ? targetEntity?.published_visibility : null;
            const entityReviewNote = entityOwned ? targetEntity?.review_note : null;
            const reviewBadge =
              item.status === 'completed' && entityTrackId
                ? describePublishStatus({
                    review_status: entityReviewStatus,
                    published_visibility: entityVisibility,
                    lang,
                    unverified: entityOwned ? entityUnverified : true,
                  })
                : null;

            return (
              <div
                key={item.id}
                className="flex items-center justify-between gap-3 px-4 py-3 rounded-xl bg-[#111318] border border-white/[0.07] flex-wrap"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-[13px] font-medium text-white truncate">{title}</span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">
                      {itemType}
                    </span>
                  </div>
                  <div className="text-[11px] text-[#687283] mt-0.5">
                    {session ? `${session.title} · ` : ''}
                    {item.target_visibility} · {cs ? 'pokusy' : 'attempts'}: {item.attempts}
                  </div>
                  {entityReviewNote && (entityReviewStatus === 'rejected' || entityReviewStatus === 'revoked') && (
                    <div className="text-[11px] text-amber-300 mt-1 break-words">{entityReviewNote}</div>
                  )}
                  {item.error_message && (
                    <div className="text-[11px] text-rose-400 mt-1 break-all">{item.error_message}</div>
                  )}
                </div>

                <div className="flex items-center gap-2 shrink-0 flex-wrap">
                  {take && onOpenTake && (
                    <button
                      type="button"
                      onClick={() => onOpenTake(take.id, take.session_id)}
                      className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[11px] text-[#C4CBD6]"
                    >
                      <ExternalLink className="w-3 h-3" />
                      {cs ? 'Otevřít' : 'Open'}
                    </button>
                  )}
                  {item.status === 'failed' && onRetry && (
                    <button
                      type="button"
                      disabled={busyId === item.id}
                      onClick={async () => {
                        setBusyId(item.id);
                        try {
                          await onRetry(item.id);
                        } finally {
                          setBusyId(null);
                        }
                      }}
                      className="flex items-center gap-1 px-2.5 py-1 rounded bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 text-[11px] text-[#FF8A3D]"
                    >
                      <RefreshCw className={`w-3 h-3 ${busyId === item.id ? 'animate-spin' : ''}`} />
                      {cs ? 'Opakovat přenos' : 'Retry upload'}
                    </button>
                  )}
                  <span
                    className={`text-[10.5px] font-mono px-2 py-0.5 rounded ${
                      item.status === 'completed'
                        ? 'bg-emerald-500/15 text-emerald-300'
                        : item.status === 'failed'
                          ? 'bg-rose-500/15 text-rose-300'
                          : 'bg-sky-500/15 text-sky-300'
                    }`}
                  >
                    {item.status}
                  </span>
                  {reviewBadge && (
                    <span
                      className={`text-[10.5px] font-medium px-2 py-0.5 rounded ${publishStatusBadgeClasses(reviewBadge.tone)}`}
                    >
                      {reviewBadge.label}
                    </span>
                  )}
                </div>
              </div>
            );
          })}
          {items.length === 0 && (
            <div className="py-12 text-center text-[13px] text-[#687283] bg-[#111318] border border-white/[0.07] rounded-xl">
              {cs ? 'Fronta uploadů je prázdná.' : 'Upload queue is empty.'}
            </div>
          )}
        </div>
      )}

      {/* Explicit double-billing warning modal for unknown_outcome paid jobs */}
      {confirmUnknownJob && onRunGenerationJob && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
          role="dialog"
          aria-modal="true"
        >
          <div className="w-full max-w-md rounded-xl bg-[#111318] border border-amber-500/40 p-5 space-y-3">
            <div className="flex items-center gap-2 text-amber-300 font-semibold text-[15px]">
              <AlertTriangle className="w-5 h-5 shrink-0" />
              {cs ? 'Výsledek generování je neznámý' : 'Generation outcome is unknown'}
            </div>
            <p className="text-[12.5px] text-[#C4CBD6] leading-relaxed">
              {cs
                ? 'Poskytovatel mohl požadavek přijmout. Před opakováním zkontrolujte historii u poskytovatele, pokud je dostupná. Další pokus může vytvořit novou úlohu a u placené služby znamenat další poplatek.'
                : 'The provider may have accepted the request. Check the provider history before retrying if available. A retry may create a new job and incur another charge on a paid service.'}
            </p>
            <div className="text-[11px] font-mono text-[#9AA3B2] bg-[#090A0D] rounded p-2 break-all">
              {confirmUnknownJob.provider_kind} · seed {confirmUnknownJob.seed} · {formatCost(confirmUnknownJob, cs)}
            </div>
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setConfirmUnknownJob(null)}
                className="px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] text-[12px] text-white"
              >
                {cs ? 'Zrušit' : 'Cancel'}
              </button>
              <button
                type="button"
                onClick={async () => {
                  const target = confirmUnknownJob;
                  setConfirmUnknownJob(null);
                  setBusyId(target.id);
                  try {
                    await onRunGenerationJob(target.id, true);
                  } finally {
                    setBusyId(null);
                  }
                }}
                className="px-3 py-1.5 rounded-md bg-amber-500 hover:bg-amber-400 text-[12px] font-semibold text-black"
              >
                {cs ? 'Rozumím, spustit znovu' : 'I understand, retry'}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
