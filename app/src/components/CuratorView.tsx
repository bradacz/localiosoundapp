import React, { useEffect, useState } from 'react';
import { Ban, Check, Loader2, Pause, Play, RefreshCw, ShieldCheck, Square, X } from 'lucide-react';
import type { CuratorPublishedTrack, CuratorQueueItem } from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine, type TransportSnapshot } from '../lib/audio-engine';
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
  const [tab, setTab] = useState<'queue' | 'published'>('queue');
  const [notesById, setNotesById] = useState<Record<string, string>>({});
  const [busyId, setBusyId] = useState<string | null>(null);
  const [playingId, setPlayingId] = useState<string | null>(null);
  const [transport, setTransport] = useState<TransportSnapshot>(() => audioEngine.snapshot());
  const [error, setError] = useState<string | null>(null);

  useEffect(() => audioEngine.subscribe(setTransport), []);
  const [recentItems, setRecentItems] = useState<CuratorPublishedTrack[]>([]);
  const [revokeReasons, setRevokeReasons] = useState<Record<string, string>>({});
  const [suspendById, setSuspendById] = useState<Record<string, boolean>>({});
  const [loadingRecent, setLoadingRecent] = useState(false);

  const loadRecent = async () => {
    setLoadingRecent(true);
    setError(null);
    try {
      const res = await desktopApi.fetchCuratorRecentTracks();
      setRecentItems(res.items || []);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoadingRecent(false);
    }
  };

  useEffect(() => {
    if (tab === 'published') void loadRecent();
  }, [tab]);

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
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1 bg-[#111318] border border-white/[0.08] rounded-lg p-1 text-[11.5px]">
            <button
              type="button"
              onClick={() => setTab('queue')}
              className={`px-2.5 py-1 rounded-md ${tab === 'queue' ? 'bg-[#FF5A36] text-white' : 'text-[#9AA3B2] hover:text-white'}`}
            >
              {lang === 'cs' ? `Fronta (${items.length})` : `Queue (${items.length})`}
            </button>
            <button
              type="button"
              onClick={() => setTab('published')}
              className={`px-2.5 py-1 rounded-md ${tab === 'published' ? 'bg-[#FF5A36] text-white' : 'text-[#9AA3B2] hover:text-white'}`}
            >
              {lang === 'cs' ? 'Publikované (odvolání)' : 'Published (Revoke)'}
            </button>
          </div>
          <button
            type="button"
            onClick={async () => {
              setError(null);
              try {
                if (tab === 'queue') await onRefresh();
                else await loadRecent();
              } catch (e) {
                setError(e instanceof Error ? e.message : String(e));
              }
            }}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#111318] border border-white/[0.08] text-[12px] text-white"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loadingRecent ? 'animate-spin' : ''}`} /> Refresh
          </button>
        </div>
      </header>

      {error && (
        <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[12px] text-rose-300">
          {error}
        </div>
      )}

      {tab === 'published' ? (
        <div className="space-y-3">
          {recentItems.map((item) => {
            const reason = revokeReasons[item.id] ?? '';
            return (
              <div key={item.id} className="bg-[#111318] border border-white/[0.08] rounded-xl p-4 space-y-2.5">
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2 flex-wrap">
                      <h2 className="text-[14px] font-semibold text-white">
                        {lang === 'cs' ? item.title_cs : item.title_en}
                      </h2>
                      {item.revision_of_track_id && (
                        <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300">
                          {lang === 'cs' ? 'Revize' : 'Revision'}
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] font-mono text-[#9AA3B2] mt-0.5">
                      {item.genre} · {item.bpm} BPM · {item.duration_sec}s · {item.provider_origin || '—'}
                    </div>
                    <div className="text-[11px] text-[#687283]">
                      {item.submitter_email || '—'} {item.reviewed_at ? `· ${new Date(item.reviewed_at).toLocaleString(lang === 'cs' ? 'cs-CZ' : 'en-US')}` : ''}
                    </div>
                  </div>
                  <span className="text-[10.5px] font-mono px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                    approved
                  </span>
                </div>
                <div className="flex items-center gap-2 flex-wrap">
                  <input
                    value={reason}
                    onChange={(e) => setRevokeReasons((prev) => ({ ...prev, [item.id]: e.target.value }))}
                    placeholder={lang === 'cs' ? 'Povinný důvod odvolání publikace…' : 'Required revocation reason…'}
                    className="flex-1 min-w-[200px] bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-1.5 text-[12px] text-white"
                  />
                  <label className="flex items-center gap-1.5 text-[11px] text-[#9AA3B2] cursor-pointer">
                    <input
                      type="checkbox"
                      checked={Boolean(suspendById[item.id])}
                      onChange={(e) => setSuspendById((prev) => ({ ...prev, [item.id]: e.target.checked }))}
                      className="accent-rose-500"
                    />
                    {lang === 'cs' ? 'Pozastavit důvěryhodnost' : 'Suspend trust'}
                  </label>
                  <button
                    type="button"
                    disabled={busyId === item.id || !reason.trim()}
                    onClick={async () => {
                      setBusyId(item.id);
                      setError(null);
                      try {
                        await desktopApi.curatorRevokeTrack(item.id, {
                          reason: reason.trim(),
                          suspendContributor: Boolean(suspendById[item.id]),
                        });
                        setRecentItems((prev) => prev.filter((x) => x.id !== item.id));
                      } catch (e) {
                        setError(e instanceof Error ? e.message : String(e));
                      } finally {
                        setBusyId(null);
                      }
                    }}
                    className="flex items-center gap-1 px-3 py-1.5 rounded-md bg-rose-500/20 hover:bg-rose-500/30 border border-rose-500/40 text-[12px] text-rose-300 disabled:opacity-40"
                  >
                    <Ban className="w-3.5 h-3.5" />
                    {lang === 'cs' ? 'Odvolat' : 'Revoke'}
                  </button>
                </div>
              </div>
            );
          })}
          {!loadingRecent && recentItems.length === 0 && (
            <div className="py-10 text-center text-[12.5px] text-[#687283] bg-[#111318] border border-white/[0.07] rounded-xl">
              {lang === 'cs' ? 'Žádné nedávno publikované skladby.' : 'No recently published tracks.'}
            </div>
          )}
        </div>
      ) : (
      <div className="space-y-3">
        {items.map((item) => (
          <div key={item.id} className="bg-[#111318] border border-white/[0.08] rounded-xl p-4 space-y-3">
            <div className="flex items-start justify-between gap-3">
              <div>
                <div className="flex items-center gap-2 flex-wrap">
                  <h2 className="text-[15px] font-semibold text-white">
                    {lang === 'cs' ? item.title_cs : item.title_en}
                  </h2>
                  {item.revision_of_track_id && (
                    <span className="text-[10.5px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 border border-amber-500/35 text-amber-300">
                      {lang === 'cs' ? 'Opravená verze' : 'Revision'}
                    </span>
                  )}
                </div>
                {item.revision_of_track_id && (
                  <div className="text-[11px] text-amber-300/90 mt-1">
                    {lang === 'cs' ? 'Navazuje na: ' : 'Revises: '}
                    <b>{item.revision_of_title || item.revision_of_track_id}</b>
                    {item.revision_of_review_note ? ` — „${item.revision_of_review_note}“` : ''}
                  </div>
                )}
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
              {(() => {
                const label = lang === 'cs' ? item.title_cs : item.title_en;
                const isItemLoaded = transport.slotLabels[transport.activeSlot] === label;
                const isItemPlaying = isItemLoaded && transport.isPlaying;
                return (
                  <>
                    <button
                      type="button"
                      onClick={() => {
                        if (isItemPlaying) audioEngine.pause();
                        else if (isItemLoaded && transport.hasAudio) void audioEngine.play();
                        else void handlePlayPreview(item);
                      }}
                      disabled={playingId === item.id}
                      title={
                        isItemPlaying
                          ? lang === 'cs'
                            ? 'Pozastavit'
                            : 'Pause'
                          : lang === 'cs'
                            ? 'Přehrát náhled'
                            : 'Play preview'
                      }
                      aria-label={
                        isItemPlaying
                          ? lang === 'cs'
                            ? 'Pozastavit'
                            : 'Pause'
                          : lang === 'cs'
                            ? 'Přehrát náhled'
                            : 'Play preview'
                      }
                      className="w-8 h-8 shrink-0 rounded-full bg-[#FF5A36] hover:bg-[#FF6E4E] disabled:opacity-50 text-white flex items-center justify-center transition"
                    >
                      {playingId === item.id ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : isItemPlaying ? (
                        <Pause className="w-3.5 h-3.5" />
                      ) : (
                        <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                      )}
                    </button>
                    {isItemLoaded && (isItemPlaying || transport.currentTime >= 0.05) && (
                      <button
                        type="button"
                        onClick={() => audioEngine.stop()}
                        title={lang === 'cs' ? 'Zastavit' : 'Stop'}
                        aria-label={lang === 'cs' ? 'Zastavit' : 'Stop'}
                        className="w-7 h-7 shrink-0 rounded-md bg-white/[0.06] hover:bg-white/[0.14] text-[#C4CBD6] hover:text-white flex items-center justify-center transition"
                      >
                        <Square className="w-3 h-3 fill-current" />
                      </button>
                    )}
                  </>
                );
              })()}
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
      )}
    </div>
  );
};
