import React, { useEffect, useState } from 'react';
import { RotateCcw, Trash2, X } from 'lucide-react';
import type { TrashOverview } from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface TrashModalProps {
  lang: Lang;
  open: boolean;
  onClose: () => void;
  onChanged: () => Promise<void>;
}

function fmtBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const TrashModal: React.FC<TrashModalProps> = ({ lang, open, onClose, onChanged }) => {
  const cs = lang === 'cs';
  const [trash, setTrash] = useState<TrashOverview | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmEmpty, setConfirmEmpty] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const load = async () => {
    try {
      const data = await desktopApi.listTrash();
      setTrash(data);
    } catch (e) {
      setNotice(e instanceof Error ? e.message : String(e));
    }
  };

  useEffect(() => {
    if (!open) return;
    setConfirmEmpty(false);
    setNotice(null);
    void load();
  }, [open]);

  if (!open) return null;

  const restore = async (kind: 'session' | 'take' | 'cut', id: string) => {
    setBusy(true);
    try {
      await desktopApi.restoreTrashItem(kind, id);
      await load();
      await onChanged();
      setNotice(cs ? 'Položka obnovena.' : 'Item restored.');
    } catch (e) {
      setNotice(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={cs ? 'Koš' : 'Trash'}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation();
            onClose();
          }
        }}
        className="w-full max-w-[560px] max-h-[82vh] bg-[#111318] border border-white/[0.14] rounded-2xl shadow-2xl flex flex-col overflow-hidden"
      >
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Trash2 className="w-4 h-4 text-[#FF8A3D]" />
            <h2 className="text-[15px] font-bold text-white">
              {cs ? 'Koš' : 'Trash'}
            </h2>
            {trash && (
              <span className="text-[11px] font-mono text-[#9AA3B2]">
                ({trash.total_items} · {fmtBytes(trash.total_bytes)})
              </span>
            )}
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={cs ? 'Zavřít' : 'Close'}
            className="p-1 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.08]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-4 text-[12.5px]">
          <p className="text-[11.5px] text-[#9AA3B2]">
            {cs
              ? 'Položky v koši můžete kdykoli obnovit. Smazání v počítači samo nestáhne skladby již publikované ve veřejné knihovně.'
              : 'Items in Trash can be restored anytime. Deleting locally never removes tracks already published to the cloud library.'}
          </p>

          {notice && (
            <div className="px-3 py-2 rounded-lg bg-[#FF5A36]/12 border border-[#FF5A36]/30 text-[12px] text-[#FF8A3D]">
              {notice}
            </div>
          )}

          {trash && trash.total_items === 0 && (
            <div className="py-10 text-center text-[#687283]">
              {cs ? 'Koš je prázdný.' : 'Trash is empty.'}
            </div>
          )}

          {trash && trash.sessions.length > 0 && (
            <section className="space-y-1.5">
              <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                {cs ? 'Smazané projekty' : 'Deleted projects'}
              </h3>
              {trash.sessions.map((s) => (
                <div
                  key={s.id}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[#090A0D] border border-white/[0.06]"
                >
                  <div className="min-w-0">
                    <div className="text-white font-medium truncate">{s.title}</div>
                    <div className="text-[11px] font-mono text-[#687283]">
                      {s.take_count} takes
                    </div>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void restore('session', s.id)}
                    className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.14] text-[11.5px] text-white shrink-0"
                  >
                    <RotateCcw className="w-3 h-3" /> {cs ? 'Obnovit' : 'Restore'}
                  </button>
                </div>
              ))}
            </section>
          )}

          {trash && trash.takes.length > 0 && (
            <section className="space-y-1.5">
              <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                {cs ? 'Smazané skladby' : 'Deleted takes'}
              </h3>
              {trash.takes.map((t) => (
                <div
                  key={t.id}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[#090A0D] border border-white/[0.06]"
                >
                  <div className="min-w-0">
                    <div className="text-white truncate">{cs ? t.title_cs : t.title_en}</div>
                    <div className="text-[11px] font-mono text-[#687283]">
                      {t.duration_sec}s · {fmtBytes(t.file_bytes)}
                    </div>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void restore('take', t.id)}
                    className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.14] text-[11.5px] text-white shrink-0"
                  >
                    <RotateCcw className="w-3 h-3" /> {cs ? 'Obnovit' : 'Restore'}
                  </button>
                </div>
              ))}
            </section>
          )}

          {trash && trash.cuts.length > 0 && (
            <section className="space-y-1.5">
              <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                {cs ? 'Smazané výřezy' : 'Deleted cuts'}
              </h3>
              {trash.cuts.map((c) => (
                <div
                  key={c.id}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[#090A0D] border border-white/[0.06]"
                >
                  <div className="min-w-0">
                    <div className="text-white truncate">{c.label}</div>
                    <div className="text-[11px] font-mono text-[#687283]">
                      {c.duration_sec}s · {fmtBytes(c.file_bytes)}
                    </div>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void restore('cut', c.id)}
                    className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.14] text-[11.5px] text-white shrink-0"
                  >
                    <RotateCcw className="w-3 h-3" /> {cs ? 'Obnovit' : 'Restore'}
                  </button>
                </div>
              ))}
            </section>
          )}
        </div>

        <div className="px-5 py-3.5 border-t border-white/[0.08] flex items-center justify-between gap-2">
          {confirmEmpty ? (
            <div className="flex items-center gap-2 w-full justify-between">
              <span className="text-[12px] text-rose-300">
                {cs ? 'Trvale odstranit vše v koši?' : 'Permanently delete everything in Trash?'}
              </span>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      const n = await desktopApi.emptyTrash();
                      setConfirmEmpty(false);
                      await load();
                      await onChanged();
                      setNotice(cs ? `Koš vysypán (${n} položek).` : `Trash emptied (${n} items).`);
                    } catch (e) {
                      setNotice(e instanceof Error ? e.message : String(e));
                    } finally {
                      setBusy(false);
                    }
                  }}
                  className="px-3 py-1.5 rounded-md bg-rose-500 hover:bg-rose-600 text-[12px] font-semibold text-white"
                >
                  {cs ? 'Potvrdit' : 'Confirm'}
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmEmpty(false)}
                  className="px-3 py-1.5 rounded-md bg-white/[0.06] text-[12px] text-[#C4CBD6]"
                >
                  {cs ? 'Zrušit' : 'Cancel'}
                </button>
              </div>
            </div>
          ) : (
            <>
              <button
                type="button"
                disabled={busy || !trash || trash.total_items === 0}
                onClick={() => setConfirmEmpty(true)}
                className="px-3 py-1.5 rounded-md bg-rose-500/15 hover:bg-rose-500/25 disabled:opacity-40 border border-rose-500/30 text-[12px] text-rose-300"
              >
                {cs ? 'Vysypat koš' : 'Empty Trash'}
              </button>
              <button
                type="button"
                onClick={onClose}
                className="px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.1] text-[12px] text-white"
              >
                {cs ? 'Zavřít' : 'Close'}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
