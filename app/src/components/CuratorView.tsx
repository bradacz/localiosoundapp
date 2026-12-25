import React, { useState } from 'react';
import { Check, Loader2, Play, RefreshCw, ShieldCheck, X } from 'lucide-react';
import type { CuratorQueueItem } from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine } from '../lib/audio-engine';
import { WaveformCanvas } from './WaveformCanvas';
import type { Lang } from '../i18n/strings';

interface CuratorViewProps {
  lang: Lang;
  items: CuratorQueueItem[];
  onRefresh: () => Promise<void>;
  onReview: (trackId: string, decision: 'approve' | 'reject', note?: string) => Promise<void>;
  embedded?: boolean;
}

export const CuratorView: React.FC<CuratorViewProps> = ({ lang, items, onRefresh, onReview, embedded = false }) => {
  const [notesById, setNotesById] = useState<Record<string, string>>({});
  const [busyId, setBusyId] = useState<string | null>(null);
  const [playingId, setPlayingId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handlePlayPreview = async (item: CuratorQueueItem) => {
    setError(null);
    setPlayingId(item.id);
    try {
      const localPath = await desktopApi.downloadAuthedAudio(`curator_${item.id}`, item.preview_url);
      const url = mediaUrlFromPath(localPath);
      audioEngine.loadSlot('A', url, lang === 'cs' ? item.title_cs : item.title_en, item.duration_sec);
      audioEngine.selectSlot('A');
      await audioEngine.play();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setPlayingId(null);
    }
  };

  return (
    <div className={embedded ? 'space-y-4' : 'flex-1 overflow-y-auto p-6 space-y-5 max-w-5xl'}>
      <header className="flex items-center justify-between">
        <div>
          {embedded ? (
            <h3 className="text-[14px] font-semibold text-white flex items-center gap-2">
              <ShieldCheck className="w-4 h-4 text-[#FF5A36]" />
              {lang === 'cs' ? 'Kurátorská fronta (Review Queue)' : 'Curator Review Queue'}
            </h3>
          ) : (
            <h1 className="text-[22px] font-bold text-white font-display flex items-center gap-2">
              <ShieldCheck className="w-5 h-5 text-[#FF5A36]" />
              {lang === 'cs' ? 'Kurátorská fronta (Review Queue)' : 'Curator Review Queue'}
            </h1>
          )}
          <p className="text-[12.5px] text-[#9AA3B2] mt-1">
            {lang === 'cs'
              ? 'Vyžaduje kurátorskou roli s MFA. Po 10. unikátním schválení získá autor přímé nahrávání.'
              : 'Requires MFA-verified curator role. Authors unlock direct publishing at 10 unique approvals.'}
          </p>
        </div>
        <button
          type="button"
          onClick={async () => {
            setError(null);
            try {
              await onRefresh();
            } catch (e) {
              setError(e instanceof Error ? e.message : String(e));
            }
          }}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#111318] border border-white/[0.08] text-[12px] text-white"
        >
          <RefreshCw className="w-3.5 h-3.5" /> Refresh
        </button>
      </header>

      {error && (
        <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[12px] text-rose-300">
          {error}
        </div>
      )}

      <div className="space-y-3">
        {items.map((item) => (
          <div key={item.id} className="bg-[#111318] border border-white/[0.08] rounded-xl p-4 space-y-3">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="text-[15px] font-semibold text-white">
                  {lang === 'cs' ? item.title_cs : item.title_en}
                </h2>
                <div className="text-[11px] font-mono text-[#9AA3B2] mt-0.5">
                  {item.genre} · {item.bpm} BPM · {item.duration_sec}s ({item.duration_bucket}) · {item.provider_origin}
                </div>
                <div className="text-[11px] text-[#687283] mt-1">
                  {lang === 'cs' ? 'Autor: ' : 'Author: '}
                  <b className="text-white">{item.submitter_email || item.submitted_by_user_id}</b> ·{' '}
                  {lang === 'cs' ? 'Schváleno: ' : 'Approved: '}
                  <span className="font-mono text-[#FF8A3D]">{item.submitter_approved_count} / 10</span>
                </div>
              </div>
              <span className="text-[10.5px] font-mono px-2 py-0.5 rounded bg-amber-500/15 text-amber-300">
                pending_review
              </span>
            </div>

            <div className="bg-[#090A0D] border border-white/[0.05] rounded-lg p-2 flex items-center gap-2.5">
              <button
                type="button"
                onClick={() => void handlePlayPreview(item)}
                disabled={playingId === item.id}
                title={lang === 'cs' ? 'Přehrát náhled' : 'Play preview'}
                className="w-8 h-8 shrink-0 rounded-full bg-[#FF5A36] hover:bg-[#FF6E4E] disabled:opacity-50 text-white flex items-center justify-center transition"
              >
                {playingId === item.id ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                )}
              </button>
              <div className="flex-1 min-w-0">
                <WaveformCanvas peaksHex={item.peaks_hex} height={36} />
              </div>
            </div>

            {item.recent_submitter_tracks.length > 0 && (
              <div className="text-[11px] text-[#687283]">
                {lang === 'cs' ? 'Předchozí schválené autora: ' : 'Author’s recent approved: '}
                {item.recent_submitter_tracks.map((rt) => `${rt.title_en} (${rt.genre})`).join(', ')}
              </div>
            )}

            <div className="flex items-center gap-2">
              <input
                value={notesById[item.id] ?? ''}
                onChange={(e) =>
                  setNotesById((prev) => ({ ...prev, [item.id]: e.target.value }))
                }
                placeholder={lang === 'cs' ? 'Poznámka / důvod zamítnutí…' : 'Review note / rejection reason…'}
                className="flex-1 bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12px] text-white"
              />
              <button
                type="button"
                disabled={busyId === item.id}
                onClick={async () => {
                  setBusyId(item.id);
                  try {
                    await onReview(item.id, 'approve', notesById[item.id] ?? '');
                    setNotesById((prev) => {
                      const next = { ...prev };
                      delete next[item.id];
                      return next;
                    });
                  } catch (e) {
                    setError(e instanceof Error ? e.message : String(e));
                  } finally {
                    setBusyId(null);
                  }
                }}
                className="flex items-center gap-1 px-3 py-1.5 rounded-md bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-500/40 text-[12px] font-medium text-emerald-300"
              >
                <Check className="w-3.5 h-3.5" /> {lang === 'cs' ? 'Schválit' : 'Approve'}
              </button>
              <button
                type="button"
                disabled={busyId === item.id}
                onClick={async () => {
                  setBusyId(item.id);
                  try {
                    await onReview(item.id, 'reject', notesById[item.id] ?? '');
                    setNotesById((prev) => {
                      const next = { ...prev };
                      delete next[item.id];
                      return next;
                    });
                  } catch (e) {
                    setError(e instanceof Error ? e.message : String(e));
                  } finally {
                    setBusyId(null);
                  }
                }}
                className="flex items-center gap-1 px-3 py-1.5 rounded-md bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/35 text-[12px] font-medium text-rose-300"
              >
                <X className="w-3.5 h-3.5" /> {lang === 'cs' ? 'Zamítnout' : 'Reject'}
              </button>
            </div>
          </div>
        ))}
        {items.length === 0 && (
          <div className="py-12 text-center text-[13px] text-[#687283] bg-[#111318] border border-white/[0.07] rounded-xl">
            {lang === 'cs' ? 'Žádné skladby nečekají na schválení.' : 'No tracks waiting for curator review.'}
          </div>
        )}
      </div>
    </div>
  );
};
