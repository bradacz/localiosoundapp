import React, { useEffect, useState } from 'react';
import { Archive, FolderOpen, Upload, X } from 'lucide-react';
import type { BackupExportResult, BackupPreview, SessionRecord } from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface BackupModalProps {
  lang: Lang;
  open: boolean;
  session: SessionRecord | null;
  onClose: () => void;
  onRestored: (session: SessionRecord) => Promise<void>;
}

function fmtMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export const BackupModal: React.FC<BackupModalProps> = ({
  lang,
  open,
  session,
  onClose,
  onRestored,
}) => {
  const cs = lang === 'cs';
  const [includeVideo, setIncludeVideo] = useState(false);
  const [preview, setPreview] = useState<BackupPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<BackupExportResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !session) return;
    setResult(null);
    setError(null);
    void desktopApi
      .previewProjectBackup(session.id, includeVideo)
      .then(setPreview)
      .catch((e) => setError(e instanceof Error ? e.message : String(e)));
  }, [open, session?.id, includeVideo]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={cs ? 'Záloha a obnova projektu' : 'Project Backup & Restore'}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation();
            onClose();
          }
        }}
        className="w-full max-w-[520px] bg-[#111318] border border-white/[0.14] rounded-2xl shadow-2xl overflow-hidden"
      >
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Archive className="w-4 h-4 text-[#FF8A3D]" />
            <h2 className="text-[15px] font-bold text-white">
              {cs ? 'Záloha a obnova projektu' : 'Project Backup & Restore'}
            </h2>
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

        <div className="p-5 space-y-4 text-[12.5px]">
          {session && (
            <section className="space-y-3">
              <div className="text-[13px] font-semibold text-white">
                {cs ? `Zálohovat: ${session.title}` : `Back up: ${session.title}`}
              </div>
              {preview && (
                <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.07] space-y-1.5 font-mono text-[11.5px] text-[#9AA3B2]">
                  <div>
                    Takes: <b className="text-white">{preview.take_count}</b> · Cuts:{' '}
                    <b className="text-white">{preview.cut_count}</b> ·{' '}
                    <b className="text-white">{fmtMb(preview.estimated_bytes)}</b>
                  </div>
                  {(Boolean(preview.original_file_count) ||
                    Boolean(preview.stem_file_count) ||
                    Boolean(preview.edit_state_count) ||
                    Boolean(preview.mixer_state_count) ||
                    Boolean(preview.has_video_timeline)) && (
                    <div className="text-[10.5px] text-[#9AA3B2]">
                      Originals: <b className="text-white">{preview.original_file_count ?? 0}</b> · Stems:{' '}
                      <b className="text-white">{preview.stem_file_count ?? 0}</b> · Edits:{' '}
                      <b className="text-white">{preview.edit_state_count ?? 0}</b> · Mixers:{' '}
                      <b className="text-white">{preview.mixer_state_count ?? 0}</b> · Timeline:{' '}
                      <b className="text-white">{preview.has_video_timeline ? 'yes' : 'no'}</b>
                    </div>
                  )}
                  <div className="text-[10.5px] text-[#687283]">
                    {cs
                      ? 'Vyloučeno z bezpečnostních důvodů: API klíče, tokeny, e-mail, lokální URL adresy a aktivní úlohy fronty.'
                      : 'Excluded for security: API keys, tokens, email, local URLs, and active queue jobs.'}
                  </div>
                </div>
              )}

              {preview?.missing_files && preview.missing_files.length > 0 && (
                <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/35 text-rose-200 text-[11.5px] space-y-1">
                  <div className="font-semibold">
                    {cs
                      ? `Chybějící zdrojové soubory (${preview.missing_files.length}) — nelze vytvořit úplnou zálohu:`
                      : `Missing referenced files (${preview.missing_files.length}) — cannot create a complete backup:`}
                  </div>
                  <div className="font-mono text-[10.5px] break-all max-h-24 overflow-y-auto">
                    {preview.missing_files.join('\n')}
                  </div>
                </div>
              )}

              {preview?.has_video && (
                <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                  <input
                    type="checkbox"
                    checked={includeVideo}
                    onChange={(e) => setIncludeVideo(e.target.checked)}
                    className="accent-[#FF5A36]"
                  />
                  <span>{cs ? 'Zahrnout připojené video' : 'Include pinned video'}</span>
                </label>
              )}

              <button
                type="button"
                disabled={busy || Boolean(preview?.missing_files?.length)}
                onClick={async () => {
                  setBusy(true);
                  setError(null);
                  try {
                    const out = await desktopApi.exportProjectBackup(session.id, includeVideo);
                    setResult(out);
                  } catch (e) {
                    setError(e instanceof Error ? e.message : String(e));
                  } finally {
                    setBusy(false);
                  }
                }}
                className="w-full py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] disabled:opacity-40 text-[12.5px] font-semibold text-white"
              >
                {busy
                  ? cs
                    ? 'Vytvářím zálohu…'
                    : 'Creating backup…'
                  : cs
                    ? 'Zálohovat projekt do Stažených (.tar)'
                    : 'Export backup to Downloads (.tar)'}
              </button>
            </section>
          )}

          {result && (
            <div className="p-3 rounded-lg bg-emerald-500/10 border border-emerald-500/25 space-y-2">
              <div className="text-emerald-300 font-medium">
                ✓ {cs ? 'Záloha vytvořena' : 'Backup created'} ({fmtMb(result.output_bytes)})
              </div>
              <div className="text-[10.5px] font-mono text-[#9AA3B2] break-all">{result.output_path}</div>
              <button
                type="button"
                onClick={() => void desktopApi.revealInFinder(result.output_path)}
                className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-white/[0.08] hover:bg-white/[0.14] text-[11.5px] text-white"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                {cs ? 'Zobrazit ve složce' : 'Show in folder'}
              </button>
            </div>
          )}

          <section className="pt-3 border-t border-white/[0.07] space-y-2">
            <div className="text-[12px] font-semibold text-white">
              {cs ? 'Obnovit projekt ze zálohy' : 'Restore project from backup'}
            </div>
            <p className="text-[11.5px] text-[#9AA3B2]">
              {cs
                ? 'Archiv se před zařazením ověří (SHA-256) a obnoví jako nový projekt bez aktivace placených úloh nebo publikací.'
                : 'The archive is verified (SHA-256) before restoring as a new project without activating paid jobs or uploads.'}
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                setError(null);
                try {
                  const picked = await desktopApi.pickBackupArchive();
                  if (!picked) return;
                  const restored = await desktopApi.restoreProjectBackup(picked);
                  await onRestored(restored);
                  onClose();
                } catch (e) {
                  setError(e instanceof Error ? e.message : String(e));
                } finally {
                  setBusy(false);
                }
              }}
              className="flex items-center gap-1.5 px-3 py-2 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-white"
            >
              <Upload className="w-3.5 h-3.5" />
              {cs ? 'Vybrat soubor zálohy (.tar)…' : 'Choose backup archive (.tar)…'}
            </button>
          </section>

          {error && (
            <div className="p-2.5 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[11.5px] text-rose-300">
              {error}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
