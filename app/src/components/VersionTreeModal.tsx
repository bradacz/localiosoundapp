import React, { useMemo, useState } from 'react';
import { GitBranch, GitFork, Scissors, Star, X } from 'lucide-react';
import type { TakeCutRecord, TakeRecord } from '../types';
import {
  describePublishStatus,
  isCuratorMetadataOwnedByAccount,
  publishStatusBadgeClasses,
} from '../lib/publishStatus';
import type { Lang } from '../i18n/strings';

interface VersionTreeModalProps {
  open: boolean;
  lang: Lang;
  sessionTitle: string;
  takes: TakeRecord[];
  cuts: TakeCutRecord[];
  selectedTakeId: string | null;
  currentAccountId?: string | null;
  isTrackUnverified?: (trackId: string | null | undefined) => boolean;
  onClose: () => void;
  onSelectTake: (take: TakeRecord) => void;
  onForkTake: (take: TakeRecord) => void;
  onSaveAnnotations: (args: {
    id: string;
    branch_name?: string | null;
    user_notes?: string | null;
    rating?: number | null;
    color_label?: string | null;
  }) => Promise<void>;
}

interface TreeNode {
  take: TakeRecord;
  children: TreeNode[];
  parent: TakeRecord | null;
}

export const VersionTreeModal: React.FC<VersionTreeModalProps> = ({
  open,
  lang,
  sessionTitle,
  takes,
  cuts,
  selectedTakeId,
  currentAccountId = null,
  isTrackUnverified,
  onClose,
  onSelectTake,
  onForkTake,
  onSaveAnnotations,
}) => {
  const cs = lang === 'cs';
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftBranch, setDraftBranch] = useState('');
  const [draftNotes, setDraftNotes] = useState('');
  const [savingId, setSavingId] = useState<string | null>(null);

  const roots = useMemo(() => {
    const byId = new Map<string, TakeRecord>();
    for (const t of takes) byId.set(t.id, t);
    const childrenByParent = new Map<string, TakeRecord[]>();
    const rootTakes: TakeRecord[] = [];
    for (const t of takes) {
      if (t.parent_take_id && byId.has(t.parent_take_id)) {
        const list = childrenByParent.get(t.parent_take_id) ?? [];
        list.push(t);
        childrenByParent.set(t.parent_take_id, list);
      } else {
        rootTakes.push(t);
      }
    }
    const build = (take: TakeRecord, parent: TakeRecord | null): TreeNode => ({
      take,
      parent,
      children: (childrenByParent.get(take.id) ?? []).map((c) => build(c, take)),
    });
    return rootTakes.map((r) => build(r, null));
  }, [takes]);

  if (!open) return null;

  const renderNode = (node: TreeNode, depth: number) => {
    const { take, parent } = node;
    const isEditing = editingId === take.id;
    const takeCuts = cuts.filter((c) => c.parent_take_id === take.id);
    const diffs: string[] = [];
    if (parent) {
      if (parent.bpm !== take.bpm) diffs.push(`BPM ${parent.bpm}→${take.bpm}`);
      if (parent.genre !== take.genre) diffs.push(`${parent.genre}→${take.genre}`);
      if (parent.mood !== take.mood) diffs.push(`${parent.mood}→${take.mood}`);
      if (parent.duration_sec !== take.duration_sec) diffs.push(`${parent.duration_sec}s→${take.duration_sec}s`);
      if (parent.provider_id !== take.provider_id) diffs.push(cs ? 'jiný model' : 'model');
      if (parent.prompt !== take.prompt) diffs.push('prompt');
    }

    const unv = isTrackUnverified?.(take.published_track_id) ?? false;
    const owned = isCuratorMetadataOwnedByAccount(take, currentAccountId, unv);
    const review = take.published_track_id
      ? describePublishStatus({
          review_status: owned ? take.review_status : null,
          published_visibility: owned ? take.published_visibility : null,
          lang,
          unverified: owned ? unv : true,
        })
      : null;

    return (
      <div key={take.id} className={depth > 0 ? 'pl-6 border-l border-white/[0.1] ml-3 space-y-2' : 'space-y-2'}>
        <div
          className={`rounded-xl p-3 border transition ${
            selectedTakeId === take.id
              ? 'bg-[#171B26] border-[#FF5A36]/60'
              : 'bg-[#111318] border-white/[0.08] hover:border-white/[0.18]'
          }`}
        >
          <div className="flex items-start justify-between gap-3 flex-wrap">
            <div className="min-w-0 flex-1 space-y-1">
              <div className="flex items-center gap-2 flex-wrap">
                <span className="text-[13px] font-semibold text-white">
                  {take.branch_name || (cs ? take.title_cs : take.title_en)}
                </span>
                {take.branch_name && (
                  <span className="text-[11px] text-[#9AA3B2]">({cs ? take.title_cs : take.title_en})</span>
                )}
                <span className="text-[10.5px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">
                  {take.bpm} BPM · {take.duration_sec}s · {take.model_revision}
                </span>
                {take.approved && (
                  <span className="text-[10px] font-medium px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-400">
                    ★ {cs ? 'Vybráno' : 'Kept'}
                  </span>
                )}
                {typeof take.rating === 'number' && (
                  <span className="flex items-center gap-0.5 text-[10px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300">
                    <Star className="w-2.5 h-2.5 fill-amber-300" /> {take.rating}/5
                  </span>
                )}
                {takeCuts.length > 0 && (
                  <span className="flex items-center gap-1 text-[10px] font-mono px-1.5 py-0.5 rounded bg-sky-500/12 text-sky-300">
                    <Scissors className="w-2.5 h-2.5" /> {takeCuts.length}
                  </span>
                )}
                {review && (
                  <span className={`text-[10px] font-medium px-1.5 py-0.5 rounded ${publishStatusBadgeClasses(review.tone)}`}>
                    {review.label}
                  </span>
                )}
              </div>
              {diffs.length > 0 && (
                <div className="flex items-center gap-1.5 flex-wrap">
                  {diffs.map((d) => (
                    <span
                      key={d}
                      className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-purple-500/15 text-purple-300"
                    >
                      Δ {d}
                    </span>
                  ))}
                </div>
              )}
              <div className="text-[11px] text-[#687283] line-clamp-1">{take.prompt}</div>
              {take.user_notes && !isEditing && (
                <div className="text-[11.5px] text-[#C4CBD6] italic">{take.user_notes}</div>
              )}
            </div>

            <div className="flex items-center gap-1.5 shrink-0 flex-wrap">
              <button
                type="button"
                onClick={() => {
                  onSelectTake(take);
                  onClose();
                }}
                className="px-2.5 py-1 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[11px] text-white"
              >
                {cs ? 'Otevřít' : 'Open'}
              </button>
              <button
                type="button"
                onClick={() => {
                  onForkTake(take);
                  onClose();
                }}
                className="flex items-center gap-1 px-2.5 py-1 rounded bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 text-[11px] text-[#FF8A3D]"
              >
                <GitFork className="w-3 h-3" />
                {cs ? 'Nová větev' : 'New branch'}
              </button>
              <button
                type="button"
                onClick={() => {
                  if (isEditing) {
                    setEditingId(null);
                  } else {
                    setEditingId(take.id);
                    setDraftBranch(take.branch_name ?? '');
                    setDraftNotes(take.user_notes ?? '');
                  }
                }}
                className="px-2.5 py-1 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[11px] text-[#C4CBD6]"
              >
                {isEditing ? (cs ? 'Zavřít' : 'Close') : (cs ? 'Přejmenovat / Pozn.' : 'Rename / Note')}
              </button>
            </div>
          </div>

          {isEditing && (
            <div className="mt-2.5 pt-2.5 border-t border-white/[0.07] space-y-2">
              <input
                value={draftBranch}
                onChange={(e) => setDraftBranch(e.target.value)}
                placeholder={cs ? 'Název větve…' : 'Branch name…'}
                className="w-full bg-[#090A0D] border border-white/[0.1] rounded px-2.5 py-1.5 text-[12px] text-white"
              />
              <textarea
                value={draftNotes}
                onChange={(e) => setDraftNotes(e.target.value)}
                rows={2}
                placeholder={cs ? 'Poznámky k větvi…' : 'Branch notes…'}
                className="w-full bg-[#090A0D] border border-white/[0.1] rounded px-2.5 py-1.5 text-[12px] text-white"
              />
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setEditingId(null)}
                  className="px-2.5 py-1 rounded bg-white/[0.06] text-[11px] text-[#C4CBD6]"
                >
                  {cs ? 'Zrušit' : 'Cancel'}
                </button>
                <button
                  type="button"
                  disabled={savingId === take.id}
                  onClick={async () => {
                    setSavingId(take.id);
                    try {
                      await onSaveAnnotations({
                        id: take.id,
                        branch_name: draftBranch.trim() || null,
                        user_notes: draftNotes.trim() || null,
                        rating: take.rating ?? null,
                        color_label: take.color_label ?? null,
                      });
                      setEditingId(null);
                    } finally {
                      setSavingId(null);
                    }
                  }}
                  className="px-3 py-1 rounded bg-[#FF5A36] text-[11px] font-medium text-white disabled:opacity-40"
                >
                  {cs ? 'Uložit' : 'Save'}
                </button>
              </div>
            </div>
          )}
        </div>
        {node.children.length > 0 && (
          <div className="space-y-2 pt-1">{node.children.map((ch) => renderNode(ch, depth + 1))}</div>
        )}
      </div>
    );
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Strom verzí' : 'Version Tree'}
    >
      <div className="w-full max-w-4xl max-h-[85vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3.5 border-b border-white/[0.07] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <GitBranch className="w-4 h-4 text-[#FF5A36]" />
            <h2 className="text-[15px] font-semibold text-white">
              {cs ? `Strom verzí — ${sessionTitle}` : `Version Tree — ${sessionTitle}`}
            </h2>
            <span className="text-[11px] font-mono text-[#687283]">({takes.length})</span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </header>

        <div className="flex-1 overflow-y-auto p-5 space-y-3">
          {roots.length === 0 ? (
            <div className="py-12 text-center text-[13px] text-[#687283]">
              {cs ? 'Tento projekt zatím neobsahuje žádné skladby.' : 'This project has no takes yet.'}
            </div>
          ) : (
            roots.map((r) => renderNode(r, 0))
          )}
        </div>
      </div>
    </div>
  );
};
