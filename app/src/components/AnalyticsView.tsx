import React, { useEffect, useState } from 'react';
import { BarChart3, RefreshCw } from 'lucide-react';
import type { ProductionAnalytics, SessionRecord } from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface AnalyticsViewProps {
  lang: Lang;
  sessions: SessionRecord[];
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export const AnalyticsView: React.FC<AnalyticsViewProps> = ({ lang, sessions }) => {
  const cs = lang === 'cs';
  const [periodDays, setPeriodDays] = useState<number | null>(30);
  const [sessionId, setSessionId] = useState<string>('');
  const [data, setData] = useState<ProductionAnalytics | null>(null);
  const [loading, setLoading] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      const res = await desktopApi.getProductionAnalytics(periodDays, sessionId || null);
      setData(res);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [periodDays, sessionId]);

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between gap-3 flex-wrap">
        <div className="flex items-center gap-2 text-[14px] font-semibold text-white">
          <BarChart3 className="w-4 h-4 text-[#FF5A36]" />
          {cs ? 'Přehled tvorby' : 'Production Analytics'}
        </div>
        <div className="flex items-center gap-2 flex-wrap">
          <div className="flex items-center gap-1 bg-[#111318] border border-white/[0.08] rounded-lg p-1 text-[11.5px] font-mono">
            {(
              [
                [7, '7d'],
                [30, '30d'],
                [90, '90d'],
                [null, cs ? 'Vše' : 'All'],
              ] as const
            ).map(([val, label]) => (
              <button
                key={String(val)}
                type="button"
                onClick={() => setPeriodDays(val)}
                className={`px-2 py-1 rounded ${
                  periodDays === val ? 'bg-white/[0.12] text-white' : 'text-[#687283] hover:text-white'
                }`}
              >
                {label}
              </button>
            ))}
          </div>
          <select
            value={sessionId}
            onChange={(e) => setSessionId(e.target.value)}
            className="bg-[#111318] border border-white/[0.08] rounded-lg px-2.5 py-1.5 text-[12px] text-white"
          >
            <option value="">{cs ? 'Všechny projekty' : 'All projects'}</option>
            {sessions.map((s) => (
              <option key={s.id} value={s.id}>
                {s.title}
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={() => void load()}
            className="p-2 rounded-lg bg-[#111318] border border-white/[0.08] text-[#9AA3B2] hover:text-white"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
          </button>
        </div>
      </div>

      {data && (
        <>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
            <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4">
              <div className="text-[11px] text-[#687283]">{cs ? 'Počet skladeb' : 'Total takes'}</div>
              <div className="text-[22px] font-bold text-white font-mono mt-1">{data.total_takes}</div>
              <div className="text-[11px] text-[#9AA3B2] font-mono">
                {(data.total_audio_sec / 60).toFixed(1)} min
              </div>
            </div>
            <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4">
              <div className="text-[11px] text-[#687283]">{cs ? 'Podíl vybraných' : 'Kept ratio'}</div>
              <div className="text-[22px] font-bold text-emerald-400 font-mono mt-1">
                {data.kept_ratio_pct.toFixed(0)}%
              </div>
              <div className="text-[11px] text-[#9AA3B2] font-mono">
                {data.kept_takes} / {data.total_takes}
              </div>
            </div>
            <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4">
              <div className="text-[11px] text-[#687283]">{cs ? 'Medián generování' : 'Median gen time'}</div>
              <div className="text-[22px] font-bold text-white font-mono mt-1">
                {data.median_generation_ms != null ? `${(data.median_generation_ms / 1000).toFixed(1)}s` : '—'}
              </div>
              <div className="text-[11px] text-[#9AA3B2] font-mono">
                {data.avg_rating != null ? `★ ${data.avg_rating.toFixed(1)}/5 (${data.rated_takes})` : (cs ? 'bez hodnocení' : 'unrated')}
              </div>
            </div>
            <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4">
              <div className="text-[11px] text-[#687283]">{cs ? 'Obsazené místo' : 'Disk usage'}</div>
              <div className="text-[22px] font-bold text-white font-mono mt-1">
                {formatBytes(data.disk_usage_bytes)}
              </div>
              <div className="text-[11px] text-[#9AA3B2] font-mono">
                {cs ? 'včetně výřezů' : 'incl. cuts'}
              </div>
            </div>
          </div>

          {/* Strictly separated cost buckets */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div className="rounded-xl bg-[#111318] border border-emerald-500/20 p-4">
              <div className="text-[11px] text-emerald-300 font-medium">
                {cs ? 'Lokální běh (zdarma)' : 'Local runtime (free)'}
              </div>
              <div className="text-[18px] font-bold text-white font-mono mt-1">
                {data.local_free_jobs} {cs ? 'úloh' : 'jobs'}
              </div>
              <div className="text-[11px] text-[#687283]">0 {cs ? 'kreditů' : 'credits'}</div>
            </div>
            <div className="rounded-xl bg-[#111318] border border-sky-500/20 p-4">
              <div className="text-[11px] text-sky-300 font-medium">
                {cs ? 'LocalioSound kredity (odhad)' : 'LocalioSound credits (est.)'}
              </div>
              <div className="text-[18px] font-bold text-white font-mono mt-1">
                ≈ {data.estimated_localiosound_credits.toFixed(0)} {cs ? 'kr.' : 'cr.'}
              </div>
              <div className="text-[11px] text-[#687283]">
                {data.localiosound_credit_jobs} {cs ? 'úloh' : 'jobs'}
              </div>
            </div>
            <div className="rounded-xl bg-[#111318] border border-amber-500/20 p-4">
              <div className="text-[11px] text-amber-300 font-medium">
                {cs ? 'Externí BYOK (cena neznámá)' : 'External BYOK (unknown price)'}
              </div>
              <div className="text-[18px] font-bold text-white font-mono mt-1">
                {data.external_unknown_jobs} {cs ? 'úloh' : 'jobs'}
              </div>
              <div className="text-[11px] text-[#687283]">
                {cs ? 'účtováno externím poskytovatelem' : 'billed directly by provider'}
              </div>
            </div>
          </div>

          {/* Curator breakdown */}
          <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4 flex items-center gap-6 flex-wrap text-[12px]">
            <span className="text-[#9AA3B2] font-medium">{cs ? 'Kurátorská rozhodnutí:' : 'Curator decisions:'}</span>
            <span className="font-mono text-emerald-400">
              {cs ? 'Schváleno' : 'Approved'}: {data.curator_approved}
            </span>
            <span className="font-mono text-sky-300">
              {cs ? 'Čeká' : 'Pending'}: {data.curator_pending}
            </span>
            <span className="font-mono text-amber-300">
              {cs ? 'Zamítnuto' : 'Rejected'}: {data.curator_rejected}
            </span>
            <span className="font-mono text-rose-400">
              {cs ? 'Odvoláno' : 'Revoked'}: {data.curator_revoked}
            </span>
          </div>

          {/* By provider */}
          <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4 space-y-2">
            <div className="text-[12px] font-semibold text-white">
              {cs ? 'Podle poskytovatele' : 'By provider'}
            </div>
            {data.by_provider.length === 0 ? (
              <div className="text-[12px] text-[#687283]">{cs ? 'Žádná data.' : 'No data.'}</div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-[12px] font-mono">
                  <thead className="text-[#687283] border-b border-white/[0.06]">
                    <tr>
                      <th className="text-left py-1.5 pr-3">{cs ? 'Poskytovatel' : 'Provider'}</th>
                      <th className="text-right py-1.5 px-2">{cs ? 'Skladby' : 'Takes'}</th>
                      <th className="text-right py-1.5 px-2">{cs ? 'Audio (min)' : 'Audio (min)'}</th>
                      <th className="text-right py-1.5 px-2">{cs ? 'Hotové úlohy' : 'OK jobs'}</th>
                      <th className="text-right py-1.5 pl-2">{cs ? 'Chyby' : 'Failed'}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.by_provider.map((p) => (
                      <tr key={`${p.provider_id}_${p.provider_origin}`} className="border-b border-white/[0.04] text-[#C4CBD6]">
                        <td className="py-1.5 pr-3 text-white">{p.provider_origin}</td>
                        <td className="text-right py-1.5 px-2">{p.takes_count}</td>
                        <td className="text-right py-1.5 px-2">{(p.total_audio_sec / 60).toFixed(1)}</td>
                        <td className="text-right py-1.5 px-2 text-emerald-400">{p.completed_jobs}</td>
                        <td className="text-right py-1.5 pl-2 text-rose-400">{p.failed_jobs}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
};
