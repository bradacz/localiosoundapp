import React, { useEffect, useMemo, useState } from 'react';
import {
  BookmarkPlus,
  Copy,
  ExternalLink,
  FolderPlus,
  Library,
  Loader2,
  Pause,
  Play,
  RefreshCw,
  Search,
  Square,
  Tag,
  Trash2,
} from 'lucide-react';
import type {
  AudioQaReport,
  CloudLibraryTrack,
  CollectionRecord,
  DuplicateGroupRecord,
  SavedFilterRecord,
  SessionRecord,
  SmartLibraryFilter,
  TakeRecord,
} from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine, type TransportSnapshot } from '../lib/audio-engine';
import {
  describePublishStatus,
  isCuratorMetadataOwnedByAccount,
  publishStatusBadgeClasses,
} from '../lib/publishStatus';
import { AnalyticsView } from './AnalyticsView';
import type { Lang } from '../i18n/strings';

interface LibraryViewProps {
  lang: Lang;
  allTakes: TakeRecord[];
  sessions?: SessionRecord[];
  collections?: CollectionRecord[];
  savedFilters?: SavedFilterRecord[];
  onRefreshLibraryMeta?: () => Promise<void>;
  onRefreshTakes?: () => Promise<void>;
  onOpenTakeInSession?: (takeId: string, sessionId: string) => void;
  currentAccountId?: string | null;
  isTrackUnverified?: (trackId: string | null | undefined) => boolean;
  onTracksSynced?: (syncedIds: string[]) => Promise<void>;
  onTracksSyncFailed?: () => void;
  onSyncStatuses?: () => Promise<void>;
  onPlayTake: (take: TakeRecord) => void;
}

export const LibraryView: React.FC<LibraryViewProps> = ({
  lang,
  allTakes,
  sessions = [],
  collections = [],
  savedFilters = [],
  onRefreshLibraryMeta,
  onRefreshTakes,
  onOpenTakeInSession,
  currentAccountId = null,
  isTrackUnverified,
  onTracksSynced,
  onTracksSyncFailed,
  onSyncStatuses,
  onPlayTake,
}) => {
  const cs = lang === 'cs';
  const [source, setSource] = useState<'local' | 'approved' | 'cloud' | 'analytics'>('local');
  const [bucket, setBucket] = useState('all');
  const [sessionFilter, setSessionFilter] = useState('');
  const [vocalFilter, setVocalFilter] = useState('all');
  const [voSafeOnly, setVoSafeOnly] = useState(false);
  const [qaFilter, setQaFilter] = useState<'all' | 'passed' | 'issues'>('all');
  const [reviewFilter, setReviewFilter] = useState('all');
  const [minRating, setMinRating] = useState<number>(0);
  const [colorFilter, setColorFilter] = useState('');
  const [bpmMin, setBpmMin] = useState('');
  const [bpmMax, setBpmMax] = useState('');
  const [collectionFilter, setCollectionFilter] = useState('');
  const [query, setQuery] = useState('');
  const [showFilters, setShowFilters] = useState(false);
  const [newCollectionName, setNewCollectionName] = useState('');
  const [newFilterName, setNewFilterName] = useState('');
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [bulkAddTag, setBulkAddTag] = useState('');
  const [bulkRemoveTag, setBulkRemoveTag] = useState('');
  const [bulkCollectionId, setBulkCollectionId] = useState('');
  const [duplicatesOnly, setDuplicatesOnly] = useState(false);
  const [duplicateGroups, setDuplicateGroups] = useState<DuplicateGroupRecord[]>([]);

  const [cloudItems, setCloudItems] = useState<CloudLibraryTrack[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [playingCloudId, setPlayingCloudId] = useState<string | null>(null);
  const [transport, setTransport] = useState<TransportSnapshot>(() => audioEngine.snapshot());

  useEffect(() => audioEngine.subscribe(setTransport), []);
  const [cloudError, setCloudError] = useState<string | null>(null);

  const playCloudTrack = async (item: CloudLibraryTrack) => {
    const previewPath = item.preview_url || `/api/v1/library/tracks/${encodeURIComponent(item.id)}/audio?preview=1`;
    setPlayingCloudId(item.id);
    setCloudError(null);
    try {
      const localPath = await desktopApi.downloadAuthedAudio(`cloud_${item.id}`, previewPath);
      const url = mediaUrlFromPath(localPath);
      audioEngine.loadSlot('A', url, item.title[lang] || item.title.en, item.duration_sec);
      audioEngine.selectSlot('A');
      await audioEngine.play();
    } catch (e) {
      setCloudError(e instanceof Error ? e.message : String(e));
    } finally {
      setPlayingCloudId(null);
    }
  };

  const loadCloud = async (cursor?: string) => {
    setLoading(true);
    setCloudError(null);
    if (!cursor) {
      if (onSyncStatuses) {
        void onSyncStatuses().catch(() => {
          onTracksSyncFailed?.();
          setCloudError(
            cs
              ? 'Nepodařilo se ověřit stav nahraných skladeb na serveru.'
              : 'Could not verify uploaded track statuses with the server.',
          );
        });
      } else {
        void desktopApi
          .fetchMyDesktopTracks()
          .then((syncRes) =>
            onTracksSynced?.(syncRes.synced_track_ids ?? (syncRes.items || []).map((i) => i.id)),
          )
          .catch(() => {
            onTracksSyncFailed?.();
            setCloudError(
              cs
                ? 'Nepodařilo se ověřit stav nahraných skladeb na serveru.'
                : 'Could not verify uploaded track statuses with the server.',
            );
          });
      }
    }
    try {
      const res = await desktopApi.fetchCloudLibrary({
        duration_bucket: bucket === 'all' ? undefined : bucket,
        q: query || undefined,
        cursor,
      });
      setCloudItems((prev) => (cursor ? [...prev, ...(res.items || [])] : res.items || []));
      setNextCursor(res.next_cursor ?? null);
    } catch (e) {
      setCloudError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (source === 'cloud') void loadCloud();
  }, [source, bucket]);

  useEffect(() => {
    if (duplicatesOnly) {
      void desktopApi.findDuplicateTakes().then(setDuplicateGroups).catch(() => setDuplicateGroups([]));
    }
  }, [duplicatesOnly, allTakes.length]);

  const dupTakeIdSet = useMemo(() => {
    const s = new Set<string>();
    for (const g of duplicateGroups) for (const id of g.take_ids) s.add(id);
    return s;
  }, [duplicateGroups]);

  const activeCollection = useMemo(
    () => collections.find((c) => c.id === collectionFilter) ?? null,
    [collections, collectionFilter],
  );

  const localFiltered = allTakes.filter((t) => {
    if (source === 'approved' && !t.approved) return false;
    if (bucket !== 'all' && t.duration_bucket !== bucket) return false;
    if (sessionFilter && t.session_id !== sessionFilter) return false;
    if (vocalFilter !== 'all' && t.vocal_mode !== vocalFilter) return false;
    if (voSafeOnly && !t.voiceover_safe) return false;
    if (reviewFilter !== 'all') {
      if (reviewFilter === 'none' && t.published_track_id) return false;
      if (reviewFilter !== 'none' && t.review_status !== reviewFilter) return false;
    }
    if (minRating > 0 && (t.rating ?? 0) < minRating) return false;
    if (colorFilter && t.color_label !== colorFilter) return false;
    const minB = bpmMin.trim() ? Number(bpmMin) : null;
    const maxB = bpmMax.trim() ? Number(bpmMax) : null;
    if (minB !== null && Number.isFinite(minB) && t.bpm < minB) return false;
    if (maxB !== null && Number.isFinite(maxB) && t.bpm > maxB) return false;
    if (activeCollection && !activeCollection.take_ids.includes(t.id)) return false;
    if (duplicatesOnly && !dupTakeIdSet.has(t.id)) return false;
    if (qaFilter !== 'all') {
      try {
        const qa = t.qa_json ? (JSON.parse(t.qa_json) as AudioQaReport) : null;
        if (qaFilter === 'passed' && !qa?.passed) return false;
        if (qaFilter === 'issues' && (qa === null || qa.passed)) return false;
      } catch {
        return false;
      }
    }
    if (query.trim()) {
      const hay = `${t.title_en} ${t.title_cs} ${t.genre} ${t.mood} ${t.prompt} ${t.tags.join(' ')} ${t.branch_name ?? ''}`.toLowerCase();
      if (!hay.includes(query.trim().toLowerCase())) return false;
    }
    return true;
  });

  const applySavedFilter = (raw: string) => {
    try {
      const f = JSON.parse(raw) as SmartLibraryFilter;
      setBucket(f.bucket ?? 'all');
      setSessionFilter(f.sessionId ?? '');
      setVocalFilter(f.vocalMode ?? 'all');
      setVoSafeOnly(Boolean(f.voSafeOnly));
      setQaFilter(f.qaStatus ?? 'all');
      setReviewFilter(f.reviewStatus ?? 'all');
      setMinRating(f.minRating ?? 0);
      setColorFilter(f.colorLabel ?? '');
      setBpmMin(f.bpmMin ?? '');
      setBpmMax(f.bpmMax ?? '');
      setCollectionFilter(f.collectionId ?? '');
      setQuery(f.query ?? '');
    } catch {
      // ignore invalid filter JSON
    }
  };

  const toggleSelected = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-5">
      <header className="flex items-center justify-between gap-3 flex-wrap">
        <h1 className="text-[22px] font-bold text-white font-display flex items-center gap-2">
          <Library className="w-5 h-5 text-[#FF5A36]" />
          {cs ? 'Knihovna skladeb' : 'Track Library'}
        </h1>

        <div className="flex items-center gap-1 bg-[#111318] border border-white/[0.08] rounded-lg p-1 flex-wrap">
          {(
            [
              ['local', cs ? `Lokální (${allTakes.length})` : `Local (${allTakes.length})`],
              ['approved', cs ? `Vybrané (${allTakes.filter((t) => t.approved).length})` : `Kept (${allTakes.filter((t) => t.approved).length})`],
              ['cloud', 'Cloud Social Library'],
              ['analytics', cs ? 'Přehled tvorby' : 'Analytics'],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setSource(id)}
              className={`px-3 py-1 rounded-md text-[12px] font-medium transition ${
                source === id ? 'bg-[#FF5A36] text-white' : 'text-[#9AA3B2] hover:text-white'
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </header>

      {source === 'analytics' ? (
        <AnalyticsView lang={lang} sessions={sessions} />
      ) : (
        <>
          <div className="flex items-center gap-2.5 flex-wrap">
            <div className="relative flex-1 min-w-[220px] max-w-md">
              <Search className="w-3.5 h-3.5 text-[#687283] absolute left-3 top-2.5" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && source === 'cloud') void loadCloud();
                }}
                placeholder={cs ? 'Hledat název, žánr, tag, větev…' : 'Search title, genre, tag, branch…'}
                className="w-full bg-[#111318] border border-white/[0.08] rounded-lg pl-9 pr-3 py-2 text-[12.5px] text-white placeholder-[#687283] focus:outline-none focus:border-[#FF5A36]/60"
              />
            </div>

            <div className="flex items-center gap-1 bg-[#111318] border border-white/[0.08] rounded-lg p-1 text-[11.5px] font-mono">
              {['all', 'short_15', 'short_30', 'medium_60', 'full'].map((b) => (
                <button
                  key={b}
                  type="button"
                  onClick={() => setBucket(b)}
                  className={`px-2 py-1 rounded ${bucket === b ? 'bg-white/[0.12] text-white' : 'text-[#687283] hover:text-white'}`}
                >
                  {b === 'all' ? 'All' : b}
                </button>
              ))}
            </div>

            {source !== 'cloud' && (
              <>
                <button
                  type="button"
                  onClick={() => setShowFilters((v) => !v)}
                  className={`px-2.5 py-1.5 rounded-lg border text-[12px] ${
                    showFilters
                      ? 'bg-[#FF5A36]/15 border-[#FF5A36]/40 text-[#FF8A3D]'
                      : 'bg-[#111318] border-white/[0.08] text-[#C4CBD6] hover:text-white'
                  }`}
                >
                  {cs ? 'Filtry & Kolekce' : 'Filters & Collections'}
                </button>
                <button
                  type="button"
                  onClick={() => setDuplicatesOnly((v) => !v)}
                  className={`flex items-center gap-1 px-2.5 py-1.5 rounded-lg border text-[12px] ${
                    duplicatesOnly
                      ? 'bg-amber-500/15 border-amber-500/40 text-amber-300'
                      : 'bg-[#111318] border-white/[0.08] text-[#C4CBD6] hover:text-white'
                  }`}
                >
                  <Copy className="w-3.5 h-3.5" />
                  {cs ? 'Duplicity' : 'Duplicates'}
                </button>
              </>
            )}

            {source === 'cloud' && (
              <button
                type="button"
                onClick={() => void loadCloud()}
                className="p-2 rounded-lg bg-[#111318] border border-white/[0.08] text-[#9AA3B2] hover:text-white"
              >
                <RefreshCw className={`w-4 h-4 ${loading ? 'animate-spin' : ''}`} />
              </button>
            )}
          </div>

          {source !== 'cloud' && showFilters && (
            <div className="rounded-xl bg-[#111318] border border-white/[0.08] p-4 space-y-3 text-[12px]">
              <div className="grid grid-cols-2 md:grid-cols-4 gap-2.5">
                <select
                  value={sessionFilter}
                  onChange={(e) => setSessionFilter(e.target.value)}
                  className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white"
                >
                  <option value="">{cs ? 'Všechny projekty' : 'All projects'}</option>
                  {sessions.map((s) => (
                    <option key={s.id} value={s.id}>{s.title}</option>
                  ))}
                </select>
                <select
                  value={vocalFilter}
                  onChange={(e) => setVocalFilter(e.target.value)}
                  className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white"
                >
                  <option value="all">{cs ? 'Vokál: vše' : 'Vocal: all'}</option>
                  <option value="instrumental">Instrumental</option>
                  <option value="vocals">Vocals</option>
                </select>
                <select
                  value={qaFilter}
                  onChange={(e) => setQaFilter(e.target.value as 'all' | 'passed' | 'issues')}
                  className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white"
                >
                  <option value="all">{cs ? 'QA: vše' : 'QA: all'}</option>
                  <option value="passed">QA Passed</option>
                  <option value="issues">{cs ? 'QA varování' : 'QA Issues'}</option>
                </select>
                <select
                  value={reviewFilter}
                  onChange={(e) => setReviewFilter(e.target.value)}
                  className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white"
                >
                  <option value="all">{cs ? 'Kurátor: vše' : 'Curator: all'}</option>
                  <option value="none">{cs ? 'Nepublikováno' : 'Unpublished'}</option>
                  <option value="approved">{cs ? 'Schváleno' : 'Approved'}</option>
                  <option value="pending_review">{cs ? 'Čeká' : 'Pending'}</option>
                  <option value="rejected">{cs ? 'Zamítnuto' : 'Rejected'}</option>
                  <option value="revoked">{cs ? 'Odvoláno' : 'Revoked'}</option>
                </select>
                <select
                  value={minRating}
                  onChange={(e) => setMinRating(Number(e.target.value))}
                  className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white"
                >
                  <option value={0}>{cs ? 'Hodnocení: vše' : 'Rating: any'}</option>
                  {[5, 4, 3, 2, 1].map((r) => (
                    <option key={r} value={r}>≥ {r}/5</option>
                  ))}
                </select>
                <select
                  value={colorFilter}
                  onChange={(e) => setColorFilter(e.target.value)}
                  className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white"
                >
                  <option value="">{cs ? 'Barva: vše' : 'Label: all'}</option>
                  <option value="red">{cs ? 'Priorita' : 'Priority'}</option>
                  <option value="amber">{cs ? 'Rozprac.' : 'WIP'}</option>
                  <option value="green">{cs ? 'Finál' : 'Final'}</option>
                  <option value="blue">{cs ? 'Podklad' : 'Bed'}</option>
                  <option value="purple">{cs ? 'Nápad' : 'Idea'}</option>
                </select>
                <div className="flex items-center gap-1.5">
                  <input
                    value={bpmMin}
                    onChange={(e) => setBpmMin(e.target.value)}
                    placeholder="BPM min"
                    className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white font-mono"
                  />
                  <input
                    value={bpmMax}
                    onChange={(e) => setBpmMax(e.target.value)}
                    placeholder="max"
                    className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white font-mono"
                  />
                </div>
                <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer px-1">
                  <input
                    type="checkbox"
                    checked={voSafeOnly}
                    onChange={(e) => setVoSafeOnly(e.target.checked)}
                    className="accent-[#FF5A36]"
                  />
                  Voice-over safe
                </label>
              </div>

              {/* Collections strip */}
              <div className="pt-2 border-t border-white/[0.06] flex items-center gap-2 flex-wrap">
                <span className="text-[11px] text-[#687283] uppercase tracking-wider">{cs ? 'Kolekce:' : 'Collections:'}</span>
                <button
                  type="button"
                  onClick={() => setCollectionFilter('')}
                  className={`px-2 py-0.5 rounded text-[11px] ${!collectionFilter ? 'bg-white/[0.15] text-white' : 'bg-[#090A0D] text-[#9AA3B2]'}`}
                >
                  {cs ? 'Vše' : 'All'}
                </button>
                {collections.map((c) => (
                  <span key={c.id} className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-[#090A0D] border border-white/[0.08]">
                    <button
                      type="button"
                      onClick={() => setCollectionFilter(c.id)}
                      className={`text-[11px] ${collectionFilter === c.id ? 'text-[#FF8A3D] font-semibold' : 'text-[#C4CBD6]'}`}
                    >
                      {c.name} ({c.take_ids.length})
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        await desktopApi.deleteCollection(c.id);
                        if (collectionFilter === c.id) setCollectionFilter('');
                        await onRefreshLibraryMeta?.();
                      }}
                      className="text-[#687283] hover:text-rose-400"
                    >
                      <Trash2 className="w-2.5 h-2.5" />
                    </button>
                  </span>
                ))}
                <div className="flex items-center gap-1 ml-auto">
                  <input
                    value={newCollectionName}
                    onChange={(e) => setNewCollectionName(e.target.value)}
                    placeholder={cs ? 'Nová kolekce…' : 'New collection…'}
                    className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-[11px] text-white w-36"
                  />
                  <button
                    type="button"
                    disabled={!newCollectionName.trim()}
                    onClick={async () => {
                      await desktopApi.createCollection(newCollectionName.trim());
                      setNewCollectionName('');
                      await onRefreshLibraryMeta?.();
                    }}
                    className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.08] hover:bg-white/[0.15] text-[11px] text-white disabled:opacity-40"
                  >
                    <FolderPlus className="w-3 h-3" /> {cs ? 'Přidat' : 'Add'}
                  </button>
                </div>
              </div>

              {/* Saved filters strip */}
              <div className="pt-2 border-t border-white/[0.06] flex items-center gap-2 flex-wrap">
                <span className="text-[11px] text-[#687283] uppercase tracking-wider">{cs ? 'Uložené filtry:' : 'Saved filters:'}</span>
                {savedFilters.map((sf) => (
                  <span key={sf.id} className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-[#090A0D] border border-white/[0.08]">
                    <button
                      type="button"
                      onClick={() => applySavedFilter(sf.filter_json)}
                      className="text-[11px] text-[#C4CBD6] hover:text-white"
                    >
                      {sf.name}
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        await desktopApi.deleteSavedFilter(sf.id);
                        await onRefreshLibraryMeta?.();
                      }}
                      className="text-[#687283] hover:text-rose-400"
                    >
                      <Trash2 className="w-2.5 h-2.5" />
                    </button>
                  </span>
                ))}
                <div className="flex items-center gap-1 ml-auto">
                  <input
                    value={newFilterName}
                    onChange={(e) => setNewFilterName(e.target.value)}
                    placeholder={cs ? 'Uložit filtr jako…' : 'Save filter as…'}
                    className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 text-[11px] text-white w-36"
                  />
                  <button
                    type="button"
                    disabled={!newFilterName.trim()}
                    onClick={async () => {
                      const payload: SmartLibraryFilter = {
                        bucket,
                        sessionId: sessionFilter || undefined,
                        vocalMode: vocalFilter,
                        voSafeOnly,
                        qaStatus: qaFilter,
                        reviewStatus: reviewFilter,
                        minRating,
                        colorLabel: colorFilter || undefined,
                        bpmMin: bpmMin || undefined,
                        bpmMax: bpmMax || undefined,
                        collectionId: collectionFilter || undefined,
                        query: query || undefined,
                      };
                      await desktopApi.saveFilter(newFilterName.trim(), JSON.stringify(payload));
                      setNewFilterName('');
                      await onRefreshLibraryMeta?.();
                    }}
                    className="flex items-center gap-1 px-2 py-1 rounded bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 text-[11px] text-[#FF8A3D] disabled:opacity-40"
                  >
                    <BookmarkPlus className="w-3 h-3" /> {cs ? 'Uložit' : 'Save'}
                  </button>
                </div>
              </div>
            </div>
          )}

          {/* Bulk actions bar */}
          {source !== 'cloud' && selectedIds.size > 0 && (
            <div className="rounded-xl bg-[#161A24] border border-[#FF5A36]/40 px-4 py-2.5 flex items-center gap-2.5 flex-wrap text-[12px]">
              <span className="font-mono text-[#FF8A3D]">
                {cs ? `Vybráno: ${selectedIds.size}` : `Selected: ${selectedIds.size}`}
              </span>
              <input
                value={bulkAddTag}
                onChange={(e) => setBulkAddTag(e.target.value)}
                placeholder={cs ? '+ přidat tagy (čárkou)' : '+ add tags (comma)'}
                className="bg-[#090A0D] border border-white/[0.1] rounded px-2 py-1 text-[11.5px] text-white w-40"
              />
              <input
                value={bulkRemoveTag}
                onChange={(e) => setBulkRemoveTag(e.target.value)}
                placeholder={cs ? '− odebrat tagy' : '− remove tags'}
                className="bg-[#090A0D] border border-white/[0.1] rounded px-2 py-1 text-[11.5px] text-white w-36"
              />
              <button
                type="button"
                onClick={async () => {
                  const add = bulkAddTag.split(',').map((s) => s.trim()).filter(Boolean);
                  const rem = bulkRemoveTag.split(',').map((s) => s.trim()).filter(Boolean);
                  if (!add.length && !rem.length) return;
                  await desktopApi.bulkUpdateTakeTags([...selectedIds], add, rem);
                  setBulkAddTag('');
                  setBulkRemoveTag('');
                  await onRefreshTakes?.();
                }}
                className="flex items-center gap-1 px-2.5 py-1 rounded bg-[#FF5A36] text-white text-[11.5px]"
              >
                <Tag className="w-3 h-3" /> {cs ? 'Upravit tagy' : 'Apply tags'}
              </button>
              {collections.length > 0 && (
                <div className="flex items-center gap-1">
                  <select
                    value={bulkCollectionId}
                    onChange={(e) => setBulkCollectionId(e.target.value)}
                    className="bg-[#090A0D] border border-white/[0.1] rounded px-2 py-1 text-[11.5px] text-white"
                  >
                    <option value="">{cs ? 'Do kolekce…' : 'To collection…'}</option>
                    {collections.map((c) => (
                      <option key={c.id} value={c.id}>{c.name}</option>
                    ))}
                  </select>
                  <button
                    type="button"
                    disabled={!bulkCollectionId}
                    onClick={async () => {
                      for (const id of selectedIds) {
                        await desktopApi.toggleTakeCollection(bulkCollectionId, id, true);
                      }
                      await onRefreshLibraryMeta?.();
                    }}
                    className="px-2 py-1 rounded bg-white/[0.1] text-white text-[11px] disabled:opacity-40"
                  >
                    {cs ? 'Přidat' : 'Add'}
                  </button>
                </div>
              )}
              <button
                type="button"
                onClick={() => setSelectedIds(new Set())}
                className="ml-auto text-[11px] text-[#9AA3B2] hover:text-white"
              >
                {cs ? 'Zrušit výběr' : 'Clear'}
              </button>
            </div>
          )}

          {source === 'cloud' ? (
            <div className="space-y-2">
              {cloudError && (
                <div className="p-2.5 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[12px] text-rose-300">
                  {cloudError}
                </div>
              )}
              {cloudItems.map((item) => {
                const cloudLabel = item.title[lang] || item.title.en;
                const isCloudLoaded = transport.slotLabels[transport.activeSlot] === cloudLabel;
                const isCloudPlaying = isCloudLoaded && transport.isPlaying;
                return (
                <div
                  key={item.id}
                  className="flex items-center justify-between px-4 py-3 rounded-xl bg-[#111318] border border-white/[0.07]"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <button
                      type="button"
                      disabled={playingCloudId === item.id}
                      onClick={() => {
                        if (isCloudPlaying) audioEngine.pause();
                        else if (isCloudLoaded && transport.hasAudio) void audioEngine.play();
                        else void playCloudTrack(item);
                      }}
                      className="w-8 h-8 rounded-full bg-[#FF5A36] disabled:opacity-50 text-white flex items-center justify-center shrink-0"
                      title={
                        isCloudPlaying
                          ? cs
                            ? 'Pozastavit'
                            : 'Pause'
                          : cs
                            ? 'Přehrát náhled (vyžaduje přihlášení)'
                            : 'Play preview (sign-in required)'
                      }
                      aria-label={isCloudPlaying ? (cs ? 'Pozastavit' : 'Pause') : cs ? 'Přehrát' : 'Play'}
                    >
                      {playingCloudId === item.id ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : isCloudPlaying ? (
                        <Pause className="w-3.5 h-3.5" />
                      ) : (
                        <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                      )}
                    </button>
                    {isCloudLoaded && (isCloudPlaying || transport.currentTime >= 0.05) && (
                      <button
                        type="button"
                        onClick={() => audioEngine.stop()}
                        className="w-7 h-7 rounded-md bg-white/[0.06] hover:bg-white/[0.14] text-[#C4CBD6] hover:text-white flex items-center justify-center shrink-0"
                        title={cs ? 'Zastavit (Stop)' : 'Stop'}
                        aria-label={cs ? 'Zastavit' : 'Stop'}
                      >
                        <Square className="w-3 h-3 fill-current" />
                      </button>
                    )}
                    <div className="min-w-0">
                      <div className="text-[13.5px] font-medium text-white truncate">{cloudLabel}</div>
                      <div className="text-[11px] font-mono text-[#687283]">
                        {item.genre} · {item.bpm} BPM · {item.duration_sec}s · {item.duration_bucket || 'short_30'}
                      </div>
                    </div>
                  </div>
                  <span className="text-[11px] font-mono text-[#9AA3B2]">{item.vocal_mode}</span>
                </div>
                );
              })}
              {!loading && cloudItems.length === 0 && (
                <div className="py-12 text-center text-[13px] text-[#687283]">
                  {cs ? 'V cloudu nebyly nalezeny žádné odpovídající skladby.' : 'No matching cloud tracks.'}
                </div>
              )}
              {nextCursor && (
                <div className="pt-2 flex justify-center">
                  <button
                    type="button"
                    disabled={loading}
                    onClick={() => void loadCloud(nextCursor)}
                    className="px-4 py-2 rounded-lg bg-[#111318] border border-white/[0.1] hover:border-white/[0.2] text-[12px] text-white disabled:opacity-40"
                  >
                    {loading ? (cs ? 'Načítám…' : 'Loading…') : cs ? 'Načíst další' : 'Load more'}
                  </button>
                </div>
              )}
            </div>
          ) : (
            <div className="space-y-2">
              {duplicatesOnly && (
                <div className="text-[12px] text-amber-300 bg-amber-500/10 border border-amber-500/25 rounded-lg px-3 py-2">
                  {cs
                    ? `Nalezeno ${duplicateGroups.length} skupin přesných duplicit (podle SHA-256).`
                    : `Found ${duplicateGroups.length} exact duplicate group(s) (by SHA-256).`}
                </div>
              )}
              {localFiltered.map((t) => {
                const url = mediaUrlFromPath(t.file_path);
                const isLoaded = Boolean(url) && transport.activeUrl === url;
                const isPlaying = isLoaded && transport.isPlaying;
                return (
                <div
                  key={t.id}
                  className="flex items-center justify-between gap-3 px-4 py-3 rounded-xl bg-[#111318] border border-white/[0.07] hover:border-white/[0.15]"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <input
                      type="checkbox"
                      checked={selectedIds.has(t.id)}
                      onChange={() => toggleSelected(t.id)}
                      className="accent-[#FF5A36] shrink-0"
                    />
                    <div className="flex items-center gap-1 shrink-0">
                      <button
                        type="button"
                        disabled={isPlaying}
                        onClick={() => {
                          if (isLoaded && transport.hasAudio) void audioEngine.play();
                          else onPlayTake(t);
                        }}
                        className="w-7 h-7 rounded-full bg-[#FF5A36] hover:bg-[#FF6E4E] disabled:opacity-45 text-white flex items-center justify-center shrink-0 transition"
                        title={cs ? 'Přehrát' : 'Play'}
                        aria-label={cs ? 'Přehrát' : 'Play'}
                      >
                        <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                      </button>
                      <button
                        type="button"
                        disabled={!isPlaying}
                        onClick={() => audioEngine.pause()}
                        className={`w-7 h-7 rounded-md border flex items-center justify-center shrink-0 transition disabled:opacity-35 ${
                          isPlaying
                            ? 'bg-amber-500/20 hover:bg-amber-500/30 border-amber-500/40 text-amber-300'
                            : 'bg-white/[0.05] border-white/[0.08] text-[#687283]'
                        }`}
                        title={cs ? 'Pozastavit' : 'Pause'}
                        aria-label={cs ? 'Pozastavit' : 'Pause'}
                      >
                        <Pause className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        disabled={!(isLoaded && (isPlaying || transport.currentTime >= 0.05))}
                        onClick={() => audioEngine.stop()}
                        className="w-7 h-7 rounded-md bg-white/[0.06] hover:bg-white/[0.14] border border-white/[0.08] disabled:opacity-35 text-[#C4CBD6] hover:text-white flex items-center justify-center shrink-0 transition"
                        title={cs ? 'Zastavit (Stop)' : 'Stop'}
                        aria-label={cs ? 'Zastavit' : 'Stop'}
                      >
                        <Square className="w-3 h-3 fill-current" />
                      </button>
                    </div>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-[13.5px] font-medium text-white truncate">
                          {cs ? t.title_cs : t.title_en}
                        </span>
                        {t.branch_name && (
                          <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-purple-500/15 text-purple-300">
                            {t.branch_name}
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] font-mono text-[#687283]">
                        {t.genre} · {t.bpm} BPM · {t.duration_sec}s ({t.duration_bucket}) · {t.provider_origin}
                        {t.tags.length > 0 ? ` · #${t.tags.join(' #')}` : ''}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-2 text-[11px] font-mono shrink-0 flex-wrap">
                    {t.approved && <span className="text-emerald-400">{cs ? '★ Vybráno' : '★ Kept'}</span>}
                    {typeof t.rating === 'number' && (
                      <span className="px-1.5 py-0.5 rounded bg-amber-500/12 text-amber-300">{t.rating}/5</span>
                    )}
                    {t.published_track_id && (() => {
                      const unv = isTrackUnverified?.(t.published_track_id) ?? false;
                      const owned = isCuratorMetadataOwnedByAccount(t, currentAccountId, unv);
                      const st = describePublishStatus({
                        review_status: owned ? t.review_status : null,
                        published_visibility: owned ? t.published_visibility : null,
                        lang,
                        unverified: owned ? unv : true,
                      });
                      return (
                        <span className={`px-1.5 py-0.5 rounded ${publishStatusBadgeClasses(st.tone)}`}>
                          {st.label}
                        </span>
                      );
                    })()}
                    {onOpenTakeInSession && (
                      <button
                        type="button"
                        onClick={() => onOpenTakeInSession(t.id, t.session_id)}
                        className="flex items-center gap-1 px-2 py-0.5 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[#C4CBD6]"
                        title={cs ? 'Otevřít ve zdrojovém projektu' : 'Open in source project'}
                      >
                        <ExternalLink className="w-3 h-3" />
                      </button>
                    )}
                  </div>
                </div>
                );
              })}
              {localFiltered.length === 0 && (
                <div className="py-12 text-center text-[13px] text-[#687283]">
                  {cs ? 'Žádné lokální skladby neodpovídají filtru.' : 'No local takes match this filter.'}
                </div>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
};
