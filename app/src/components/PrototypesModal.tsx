import React, { useEffect, useState } from 'react';
import { Cpu, FlaskConical, FolderArchive, Send, X } from 'lucide-react';
import type {
  ArchiveSyncPreview,
  LocalHardwareReport,
  LocalioBuzzDraftPreview,
  TakeRecord,
} from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface PrototypesModalProps {
  open: boolean;
  lang: Lang;
  sessionId: string | null;
  sessionTakes: TakeRecord[];
  onClose: () => void;
}

export const PrototypesModal: React.FC<PrototypesModalProps> = ({
  open,
  lang,
  sessionId,
  sessionTakes,
  onClose,
}) => {
  const cs = lang === 'cs';
  const [tab, setTab] = useState<'hw' | 'sync' | 'buzz'>('hw');
  const [hw, setHw] = useState<LocalHardwareReport | null>(null);
  const [diff, setDiff] = useState<ArchiveSyncPreview | null>(null);
  const [buzzTakeId, setBuzzTakeId] = useState('');
  const [buzzDesc, setBuzzDesc] = useState('');
  const [buzzTags, setBuzzTags] = useState('localiosound, audio');
  const [buzzPreview, setBuzzPreview] = useState<LocalioBuzzDraftPreview | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setNotice(null);
    setError(null);
    void desktopApi.inspectLocalHardware().then(setHw).catch(() => setHw(null));
    setBuzzTakeId((cur) =>
      cur && sessionTakes.some((t) => t.id === cur) ? cur : (sessionTakes[0]?.id ?? ''),
    );
  }, [open, sessionId, sessionTakes]);

  useEffect(() => {
    setDiff(null);
    setBuzzPreview(null);
  }, [sessionId]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Laboratoř 2.0 (prototypy)' : '2.0 Labs (Prototypes)'}
    >
      <div className="w-full max-w-3xl max-h-[86vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3 border-b border-white/[0.07] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <FlaskConical className="w-4 h-4 text-[#FF5A36]" />
            <h2 className="text-[15px] font-semibold text-white">
              {cs ? 'Laboratoř 2.0 — prototypy proveditelnosti' : '2.0 Labs — Feasibility Prototypes'}
            </h2>
          </div>
          <button type="button" onClick={onClose} className="p-1.5 rounded hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white">
            <X className="w-4 h-4" />
          </button>
        </header>

        <div className="px-5 pt-2 flex items-center gap-2 border-b border-white/[0.07] text-[12px]">
          <button type="button" onClick={() => setTab('hw')} className={`flex items-center gap-1.5 px-3 py-2 border-b-2 ${tab === 'hw' ? 'border-[#FF5A36] text-white' : 'border-transparent text-[#687283]'}`}>
            <Cpu className="w-3.5 h-3.5" /> {cs ? 'Lokální modely & HW' : 'Local Models & HW'}
          </button>
          <button type="button" onClick={() => setTab('sync')} className={`flex items-center gap-1.5 px-3 py-2 border-b-2 ${tab === 'sync' ? 'border-[#FF5A36] text-white' : 'border-transparent text-[#687283]'}`}>
            <FolderArchive className="w-3.5 h-3.5" /> {cs ? 'Porovnání archivu' : 'Archive Conflict Diff'}
          </button>
          <button type="button" onClick={() => setTab('buzz')} className={`flex items-center gap-1.5 px-3 py-2 border-b-2 ${tab === 'buzz' ? 'border-[#FF5A36] text-white' : 'border-transparent text-[#687283]'}`}>
            <Send className="w-3.5 h-3.5" /> LocalioBuzz Draft
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-4 text-[12px]">
          {error && <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/30 text-rose-300">{error}</div>}
          {notice && <div className="p-2.5 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-emerald-300">{notice}</div>}

          {tab === 'hw' && hw && (
            <div className="space-y-3">
              <div className="grid grid-cols-2 md:grid-cols-4 gap-3 font-mono">
                <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                  <div className="text-[10.5px] text-[#687283]">OS / Arch</div>
                  <div className="text-white font-semibold mt-0.5">{hw.os} / {hw.arch}</div>
                </div>
                <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                  <div className="text-[10.5px] text-[#687283]">CPU cores</div>
                  <div className="text-white font-semibold mt-0.5">{hw.cpu_cores}</div>
                </div>
                <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                  <div className="text-[10.5px] text-[#687283]">RAM</div>
                  <div className="text-white font-semibold mt-0.5">
                    {hw.total_ram_mb != null ? `${(hw.total_ram_mb / 1024).toFixed(1)} GB` : (cs ? 'Neznámá' : 'Unknown')}
                  </div>
                </div>
                <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-3">
                  <div className="text-[10.5px] text-[#687283]">Tier</div>
                  <div className="text-[#FF8A3D] font-semibold mt-0.5">{hw.recommended_tier}</div>
                </div>
              </div>
              <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4 space-y-1.5">
                <div className="text-white font-medium">GPU: {hw.gpu_summary}</div>
                <div className="text-[#C4CBD6]">{cs ? 'Doporučená konfigurace:' : 'Recommended config:'} <b>{hw.recommended_model}</b></div>
                <div className="text-[#9AA3B2]">{hw.notes}</div>
                <div className="text-[11px] text-emerald-400">
                  {cs ? 'Ruční konfigurace poskytovatelů zůstává vždy plně dostupná.' : 'Manual provider configuration is always available.'}
                </div>
              </div>
            </div>
          )}

          {tab === 'sync' && (
            <div className="space-y-3">
              <p className="text-[#9AA3B2]">
                {cs
                  ? 'Vyberte přenositelný archiv (.lsbackup.tar) a porovnejte rozdíly a případné konflikty oproti aktuálnímu projektu bez přepisování dat.'
                  : 'Select a portable backup (.lsbackup.tar) to compare deltas and offline conflicts against the current project without overwriting anything.'}
              </p>
              <button
                type="button"
                disabled={!sessionId}
                onClick={async () => {
                  if (!sessionId) return;
                  setError(null);
                  try {
                    const path = await desktopApi.pickBackupArchive();
                    if (!path) return;
                    const res = await desktopApi.compareBackupWithSession(sessionId, path);
                    setDiff(res);
                  } catch (e) {
                    setError(e instanceof Error ? e.message : String(e));
                  }
                }}
                className="px-3.5 py-2 rounded-lg bg-[#FF5A36] hover:bg-[#FF6E4E] text-white font-medium"
              >
                {cs ? 'Vybrat archiv k porovnání…' : 'Pick archive to compare…'}
              </button>
              {diff && (
                <div className="space-y-2">
                  <div className="flex gap-4 font-mono text-[11px] text-[#C4CBD6]">
                    <span>{cs ? 'Beze změny' : 'Unchanged'}: {diff.unchanged_count}</span>
                    <span>Delta: {diff.delta_file_count} ({Math.round(diff.delta_bytes / 1024)} KB)</span>
                    <span className="text-amber-300">{cs ? 'Konflikty' : 'Conflicts'}: {diff.conflict_count}</span>
                  </div>
                  <div className="text-[11px] text-[#687283]">
                    {cs ? 'Přenos archivu nikdy neuděluje oprávnění k veřejné publikaci.' : 'Archive transfer never grants public publishing rights.'}
                  </div>
                  {diff.items.map((it, idx) => (
                    <div key={idx} className="flex items-center justify-between px-3 py-2 rounded bg-[#111318] border border-white/[0.06]">
                      <span className="text-white">{it.take_title}</span>
                      <span className={`font-mono text-[10.5px] px-1.5 py-0.5 rounded ${
                        it.status === 'unchanged'
                          ? 'bg-emerald-500/15 text-emerald-300'
                          : it.status === 'conflict_modified'
                            ? 'bg-amber-500/20 text-amber-300'
                            : 'bg-sky-500/15 text-sky-300'
                      }`}>
                        {it.status}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {tab === 'buzz' && (
            <div className="space-y-3">
              <p className="text-[#9AA3B2]">
                {cs
                  ? 'Připraví koncept balíčku pro LocalioBuzz s náhledem metadat. Nic se nepublikuje automaticky (auto_publish: false).'
                  : 'Prepares a LocalioBuzz draft handoff bundle with preview. Nothing is ever published automatically (auto_publish: false).'}
              </p>
              <select value={buzzTakeId} onChange={(e) => setBuzzTakeId(e.target.value)} className="w-full bg-[#111318] border border-white/[0.08] rounded px-2.5 py-2 text-white">
                {sessionTakes.map((t) => (
                  <option key={t.id} value={t.id}>{cs ? t.title_cs : t.title_en} ({t.duration_sec}s)</option>
                ))}
              </select>
              <textarea value={buzzDesc} onChange={(e) => setBuzzDesc(e.target.value)} rows={2} placeholder={cs ? 'Popis konceptu příspěvku…' : 'Draft post description…'} className="w-full bg-[#111318] border border-white/[0.08] rounded px-2.5 py-2 text-white" />
              <input value={buzzTags} onChange={(e) => setBuzzTags(e.target.value)} placeholder="tag1, tag2" className="w-full bg-[#111318] border border-white/[0.08] rounded px-2.5 py-1.5 text-white" />
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={!buzzTakeId}
                  onClick={async () => {
                    const tags = buzzTags.split(',').map((s) => s.trim()).filter(Boolean);
                    const prev = await desktopApi.previewLocalioBuzzDraft({
                      take_id: buzzTakeId,
                      description: buzzDesc,
                      tags,
                    });
                    setBuzzPreview(prev);
                  }}
                  className="px-3 py-1.5 rounded bg-white/[0.08] hover:bg-white/[0.15] text-white"
                >
                  {cs ? 'Zobrazit náhled balíčku' : 'Preview Draft Bundle'}
                </button>
                <button
                  type="button"
                  disabled={!buzzTakeId}
                  onClick={async () => {
                    try {
                      const tags = buzzTags.split(',').map((s) => s.trim()).filter(Boolean);
                      const res = await desktopApi.exportLocalioBuzzDraft({
                        take_id: buzzTakeId,
                        description: buzzDesc,
                        tags,
                      });
                      setNotice(cs ? `Koncept uložen: ${res.output_dir}` : `Draft bundle saved: ${res.output_dir}`);
                      void desktopApi.revealInFinder(res.output_dir);
                    } catch (e) {
                      setError(e instanceof Error ? e.message : String(e));
                    }
                  }}
                  className="px-3.5 py-1.5 rounded bg-[#FF5A36] hover:bg-[#FF6E4E] text-white font-semibold"
                >
                  {cs ? 'Exportovat koncept' : 'Export Draft Bundle'}
                </button>
              </div>
              {buzzPreview && (
                <pre className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.08] font-mono text-[10.5px] text-[#C4CBD6] overflow-x-auto">
                  {JSON.stringify(buzzPreview, null, 2)}
                </pre>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
