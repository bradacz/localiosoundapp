import React, { useState } from 'react';
import { RefreshCw, UploadCloud } from 'lucide-react';
import type { UploadQueueRecord } from '../types';
import type { Lang } from '../i18n/strings';

interface QueueViewProps {
  lang: Lang;
  items: UploadQueueRecord[];
  onRetry?: (id: string) => Promise<void>;
}

export const QueueView: React.FC<QueueViewProps> = ({ lang, items, onRetry }) => {
  const [busyId, setBusyId] = useState<string | null>(null);
  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-4 max-w-4xl">
      <h1 className="text-[22px] font-bold text-white font-display flex items-center gap-2">
        <UploadCloud className="w-5 h-5 text-[#FF5A36]" />
        {lang === 'cs' ? 'Publikační fronta' : 'Upload Queue'}
      </h1>

      <div className="space-y-2">
        {items.map((item) => (
          <div
            key={item.id}
            className="flex items-center justify-between gap-3 px-4 py-3 rounded-xl bg-[#111318] border border-white/[0.07]"
          >
            <div className="min-w-0">
              <div className="text-[13px] font-mono text-white truncate">{item.track_id || item.take_id}</div>
              <div className="text-[11px] text-[#687283]">
                {item.target_visibility} · attempts: {item.attempts}
              </div>
              {item.error_message && <div className="text-[11px] text-rose-400 mt-1 break-all">{item.error_message}</div>}
            </div>
            <div className="flex items-center gap-2 shrink-0">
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
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.08] hover:bg-white/[0.14] text-[11px] text-white"
                >
                  <RefreshCw className={`w-3 h-3 ${busyId === item.id ? 'animate-spin' : ''}`} />
                  Retry
                </button>
              )}
              <span
                className={`text-[11px] font-mono px-2 py-0.5 rounded ${
                  item.status === 'completed'
                    ? 'bg-emerald-500/15 text-emerald-300'
                    : item.status === 'failed'
                      ? 'bg-rose-500/15 text-rose-300'
                      : 'bg-sky-500/15 text-sky-300'
                }`}
              >
                {item.status}
              </span>
            </div>
          </div>
        ))}
        {items.length === 0 && (
          <div className="py-12 text-center text-[13px] text-[#687283] bg-[#111318] border border-white/[0.07] rounded-xl">
            {lang === 'cs' ? 'Fronta uploadů je prázdná.' : 'Upload queue is empty.'}
          </div>
        )}
      </div>
    </div>
  );
};
