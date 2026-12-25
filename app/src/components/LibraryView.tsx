import React, { useEffect, useState } from 'react';
import { Library, Loader2, Play, RefreshCw, Search } from 'lucide-react';
import type { CloudLibraryTrack, TakeRecord } from '../types';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { audioEngine } from '../lib/audio-engine';
import type { Lang } from '../i18n/strings';

interface LibraryViewProps {
  lang: Lang;
  allTakes: TakeRecord[];
  onPlayTake: (take: TakeRecord) => void;
}

export const LibraryView: React.FC<LibraryViewProps> = ({ lang, allTakes, onPlayTake }) => {
  const [source, setSource] = useState<'local' | 'approved' | 'cloud'>('local');
  const [bucket, setBucket] = useState('all');
  const [query, setQuery] = useState('');
  const [cloudItems, setCloudItems] = useState<CloudLibraryTrack[]>([]);
  const [loading, setLoading] = useState(false);
  const [playingCloudId, setPlayingCloudId] = useState<string | null>(null);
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

  const loadCloud = async () => {
    setLoading(true);
    setCloudError(null);
    try {
      const res = await desktopApi.fetchCloudLibrary({
        duration_bucket: bucket === 'all' ? undefined : bucket,
        q: query || undefined,
      });
      setCloudItems(res.items || []);
    } catch (e) {
      setCloudError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (source === 'cloud') void loadCloud();
  }, [source, bucket]);

  const localFiltered = allTakes.filter((t) => {
    if (source === 'approved' && !t.approved) return false;
    if (bucket !== 'all' && t.duration_bucket !== bucket) return false;
    if (query.trim()) {
      const hay = `${t.title_en} ${t.title_cs} ${t.genre} ${t.mood} ${t.prompt}`.toLowerCase();
      if (!hay.includes(query.trim().toLowerCase())) return false;
    }
    return true;
  });

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-5">
      <header className="flex items-center justify-between gap-3 flex-wrap">
        <h1 className="text-[22px] font-bold text-white font-display flex items-center gap-2">
          <Library className="w-5 h-5 text-[#FF5A36]" />
          {lang === 'cs' ? 'Knihovna skladeb' : 'Track Library'}
        </h1>

        <div className="flex items-center gap-1 bg-[#111318] border border-white/[0.08] rounded-lg p-1">
          {(
            [
              ['local', lang === 'cs' ? `Lokální (${allTakes.length})` : `Local (${allTakes.length})`],
              ['approved', lang === 'cs' ? `Vybrané (${allTakes.filter((t) => t.approved).length})` : `Kept (${allTakes.filter((t) => t.approved).length})`],
              ['cloud', 'Cloud Social Library'],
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

      <div className="flex items-center gap-2.5 flex-wrap">
        <div className="relative flex-1 min-w-[220px] max-w-md">
          <Search className="w-3.5 h-3.5 text-[#687283] absolute left-3 top-2.5" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && source === 'cloud') void loadCloud();
            }}
            placeholder={lang === 'cs' ? 'Hledat název, žánr, náladu…' : 'Search title, genre, mood…'}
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

      {source === 'cloud' ? (
        <div className="space-y-2">
          {cloudError && (
            <div className="p-2.5 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[12px] text-rose-300">
              {cloudError}
            </div>
          )}
          {cloudItems.map((item) => (
            <div
              key={item.id}
              className="flex items-center justify-between px-4 py-3 rounded-xl bg-[#111318] border border-white/[0.07]"
            >
              <div className="flex items-center gap-3 min-w-0">
                <button
                  type="button"
                  disabled={playingCloudId === item.id}
                  onClick={() => void playCloudTrack(item)}
                  className="w-8 h-8 rounded-full bg-[#FF5A36] disabled:opacity-50 text-white flex items-center justify-center shrink-0"
                  title={lang === 'cs' ? 'Přehrát náhled (vyžaduje přihlášení)' : 'Play preview (sign-in required)'}
                >
                  {playingCloudId === item.id ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                  )}
                </button>
                <div className="min-w-0">
                  <div className="text-[13.5px] font-medium text-white truncate">{item.title[lang] || item.title.en}</div>
                  <div className="text-[11px] font-mono text-[#687283]">
                    {item.genre} · {item.bpm} BPM · {item.duration_sec}s · {item.duration_bucket || 'short_30'}
                  </div>
                </div>
              </div>
              <span className="text-[11px] font-mono text-[#9AA3B2]">{item.vocal_mode}</span>
            </div>
          ))}
          {!loading && cloudItems.length === 0 && (
            <div className="py-12 text-center text-[13px] text-[#687283]">
              {lang === 'cs' ? 'V cloudu nebyly nalezeny žádné odpovídající skladby.' : 'No matching cloud tracks.'}
            </div>
          )}
        </div>
      ) : (
        <div className="space-y-2">
          {localFiltered.map((t) => (
            <div
              key={t.id}
              className="flex items-center justify-between px-4 py-3 rounded-xl bg-[#111318] border border-white/[0.07] hover:border-white/[0.15]"
            >
              <div className="flex items-center gap-3 min-w-0">
                <button
                  type="button"
                  onClick={() => onPlayTake(t)}
                  className="w-8 h-8 rounded-full bg-[#FF5A36] text-white flex items-center justify-center shrink-0"
                >
                  <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                </button>
                <div className="min-w-0">
                  <div className="text-[13.5px] font-medium text-white truncate">
                    {lang === 'cs' ? t.title_cs : t.title_en}
                  </div>
                  <div className="text-[11px] font-mono text-[#687283]">
                    {t.genre} · {t.bpm} BPM · {t.duration_sec}s ({t.duration_bucket}) · {t.provider_origin}
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-2 text-[11px] font-mono">
                {t.approved && <span className="text-emerald-400">{lang === 'cs' ? '★ Vybráno' : '★ Kept'}</span>}
                {t.published_track_id && <span className="text-sky-300">{t.review_status || 'Published'}</span>}
              </div>
            </div>
          ))}
          {localFiltered.length === 0 && (
            <div className="py-12 text-center text-[13px] text-[#687283]">
              {lang === 'cs' ? 'Žádné skladby pro zvolený filtr.' : 'No tracks match this filter.'}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
