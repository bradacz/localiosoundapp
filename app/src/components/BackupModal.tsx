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
  return bytes < 1024 * 1024 ? `${bytes} B` : `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

function backupError(error: unknown, cs: boolean): string {
  const message = error instanceof Error ? error.message : String(error);
  if (message.includes('BACKUP_PREVIEW_CHANGED')) {
    return cs
      ? 'Obsah zálohy se změnil. Před exportem znovu zkontrolujte náhled.'
      : 'The backup contents changed. Refresh and review the preview before exporting.';
  }
  const file = message.match(/BACKUP_FILE_TOO_LARGE: (.+) exceeds 2 GiB/);
  if (file) return cs
    ? `Soubor ${file[1]} překračuje limit 2 GiB na jeden soubor v záloze.`
    : `${file[1]} exceeds the 2 GiB limit per file in a backup.`;
  return message;
}

// Never carry consent to include other projects over to another backup dialog.
export const BackupModal: React.FC<BackupModalProps> = (props) =>
  props.open ? <BackupContent key={props.session?.id} {...props} /> : null;

const BackupContent: React.FC<BackupModalProps> = ({
  lang,
  session,
  onClose,
  onRestored,
}) => {
  const cs = lang === 'cs';
  const [includeVideo, setIncludeVideo] = useState(false);
  const [includeVoiceStudio, setIncludeVoiceStudio] = useState(false);
  const [revision, setRevision] = useState(0);
  const [preview, setPreview] = useState<BackupPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<BackupExportResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!session) return;
    let active = true;
    setPreview(null);
    setResult(null);
    setError(null);
    void desktopApi
      .previewProjectBackup(session.id, includeVideo, includeVoiceStudio)
      .then((data) => { if (active) setPreview(data); })
      .catch((e) => { if (active) setError(backupError(e, cs)); });
    return () => { active = false; };
  }, [session?.id, includeVideo, includeVoiceStudio, revision, cs]);

  const ready = preview && preview.include_video === includeVideo &&
    preview.include_voice_studio === includeVoiceStudio && !preview.missing_files?.length;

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
        className="w-full max-w-[520px] max-h-[92vh] bg-[#111318] border border-white/[0.14] rounded-2xl shadow-2xl overflow-y-auto"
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
              <label className="flex items-start gap-2 text-[#C4CBD6] cursor-pointer">
                <input
                  type="checkbox"
                  disabled={busy}
                  checked={includeVoiceStudio}
                  onChange={(e) => setIncludeVoiceStudio(e.target.checked)}
                  className="mt-0.5 accent-[#FF5A36]"
                />
                <span>
                  {cs ? 'Přidat celé hlasové studio' : 'Also include the entire Voice Studio'}
                  <span className="block text-[11px] text-[#9AA3B2]">
                    {cs
                      ? 'Zahrne soukromé hlasové vzorky, texty, nahrávky včetně historie, videa a pravidla výslovnosti ze všech aktivních hlasových projektů. Archiv není šifrovaný.'
                      : 'Includes private voice samples, texts, recordings and history, videos and pronunciation rules from all active speech projects. The archive is unencrypted.'}
                  </span>
                </span>
              </label>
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
                  {preview.excluded_reference_count > 0 && (
                    <div className="text-amber-200">
                      {cs
                        ? `Vynechané odkazy v mixéru nebo na časové ose mimo rozsah projektu (${preview.excluded_reference_count}).`
                        : `Mixer or timeline references outside project scope omitted (${preview.excluded_reference_count}).`}
                    </div>
                  )}
                  {preview.include_voice_studio ? (
                    <div className="text-amber-200 break-words">
                      <div>{cs ? 'Vlastní hlasy' : 'Custom voices'} ({preview.voice_profiles.length}) · {preview.voice_profiles.join(', ')}</div>
                      <div>{cs ? 'Hlasové projekty' : 'Speech projects'} ({preview.speech_projects.length}) · {preview.speech_projects.join(', ')}</div>
                      <div>{preview.speech_segment_count} {cs ? 'replik' : 'segments'} · {preview.pronunciation_rule_count} {cs ? 'pravidel výslovnosti' : 'pronunciation rules'}</div>
                    </div>
                  ) : (
                    <div>{cs ? 'Samostatné hlasové projekty a vlastní hlasy nejsou zahrnuty.' : 'Separate speech projects and custom voices are excluded.'}</div>
                  )}
                  <details>
                    <summary className="cursor-pointer text-[#C4CBD6]">
                      {cs ? 'Soubory v archivu' : 'Archive contents'} ({preview.files.length}) · {preview.estimated_bytes.toLocaleString()} B
                    </summary>
                    <ul className="max-h-28 overflow-y-auto break-all">
                      {preview.files.map((file) => (
                        <li key={file.archive_path}>
                          {file.source_name && <span className="text-[#C4CBD6]">{file.source_name} → </span>}
                          {file.archive_path} · {fmtMb(file.bytes)}
                        </li>
                      ))}
                    </ul>
                  </details>
                  <div className="text-[10.5px] text-[#9AA3B2]">
                    {cs
                      ? 'Vynecháváme API klíče, tokeny, e-mail účtu, lokální adresy služeb, aktivní úlohy, trénovací data a adaptéry LoRA. Limit je 2 GiB na soubor.'
                      : 'Excludes API keys, tokens, account email, local service URLs, active jobs, training data and LoRA adapters. Limit of 2 GiB per file.'}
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

              {session.pinned_video_path && (
                <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                  <input
                    type="checkbox"
                    disabled={busy}
                    checked={includeVideo}
                    onChange={(e) => setIncludeVideo(e.target.checked)}
                    className="accent-[#FF5A36]"
                  />
                  <span>{cs ? 'Zahrnout připojené video' : 'Include pinned video'}</span>
                </label>
              )}

              <button
                type="button"
                disabled={busy || !ready}
                onClick={async () => {
                  if (!ready || !preview) return;
                  setBusy(true);
                  setResult(null);
                  setError(null);
                  try {
                    const out = await desktopApi.exportProjectBackup(
                      session.id, includeVideo, null, includeVoiceStudio, preview.preview_id,
                    );
                    setResult(out);
                  } catch (e) {
                    const message = e instanceof Error ? e.message : String(e);
                    if (message.includes('BACKUP_PREVIEW_CHANGED')) setPreview(null);
                    setError(backupError(message, cs));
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
                  : includeVoiceStudio
                    ? cs ? 'Zálohovat projekt i hlasové studio (.tar)' : 'Export project and Voice Studio (.tar)'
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
                ? 'Ověříme soubory (SHA-256) a vytvoříme nový projekt bez spouštění úloh nebo publikací. Pokud archiv obsahuje i hlasové studio, obnoví se také jeho hlasy, projekty a pravidla výslovnosti.'
                : 'Files are verified (SHA-256) before creating a new project without starting jobs or uploads. Archives that include Voice Studio also restore its voices, projects and pronunciation rules.'}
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
                  setError(backupError(e, cs));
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
              {session && (
                <button type="button" className="block mt-2 underline" disabled={busy}
                  onClick={() => setRevision((n) => n + 1)}>
                  {cs ? 'Aktualizovat náhled' : 'Refresh preview'}
                </button>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
