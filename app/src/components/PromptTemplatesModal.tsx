import React, { useEffect, useState } from 'react';
import { BookMarked, Download, Plus, Trash2, Upload, X } from 'lucide-react';
import type { PromptTemplateRecord } from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface PromptTemplatesModalProps {
  open: boolean;
  lang: Lang;
  onClose: () => void;
  onApplyTemplate: (tpl: PromptTemplateRecord) => void;
}

export const PromptTemplatesModal: React.FC<PromptTemplatesModalProps> = ({
  open,
  lang,
  onClose,
  onApplyTemplate,
}) => {
  const cs = lang === 'cs';
  const [tab, setTab] = useState<'templates' | 'diff'>('templates');
  const [items, setItems] = useState<PromptTemplateRecord[]>([]);
  const [name, setName] = useState('');
  const [prompt, setPrompt] = useState('');
  const [genre, setGenre] = useState('cinematic');
  const [mood, setMood] = useState('warm');
  const [bpm, setBpm] = useState(110);
  const [durationSec, setDurationSec] = useState(30);
  const [importText, setImportText] = useState('');
  const [showIo, setShowIo] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [origStanza, setOrigStanza] = useState('');
  const [editedStanza, setEditedStanza] = useState('');

  const load = async () => {
    const list = await desktopApi.listPromptTemplates().catch(() => []);
    setItems(list);
  };

  useEffect(() => {
    if (open) {
      setNotice(null);
      void load();
    }
  }, [open]);

  if (!open) return null;

  const origLines = origStanza.split('\n');
  const newLines = editedStanza.split('\n');
  const maxLines = Math.max(origLines.length, newLines.length);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Šablony zadání' : 'Prompt Templates'}
    >
      <div className="w-full max-w-3xl max-h-[85vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3 border-b border-white/[0.07] flex items-center justify-between">
          <div className="flex items-center gap-3">
            <BookMarked className="w-4 h-4 text-[#FF5A36]" />
            <h2 className="text-[15px] font-semibold text-white">
              {cs ? 'Knihovna šablon & editor sloky' : 'Template Library & Stanza Diff'}
            </h2>
          </div>
          <button type="button" onClick={onClose} className="p-1.5 rounded hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white">
            <X className="w-4 h-4" />
          </button>
        </header>

        <div className="px-5 pt-2 flex items-center gap-2 border-b border-white/[0.07] text-[12px]">
          <button
            type="button"
            onClick={() => setTab('templates')}
            className={`px-3 py-2 border-b-2 ${tab === 'templates' ? 'border-[#FF5A36] text-white' : 'border-transparent text-[#687283]'}`}
          >
            {cs ? `Šablony (${items.length})` : `Templates (${items.length})`}
          </button>
          <button
            type="button"
            onClick={() => setTab('diff')}
            className={`px-3 py-2 border-b-2 ${tab === 'diff' ? 'border-[#FF5A36] text-white' : 'border-transparent text-[#687283]'}`}
          >
            {cs ? 'Porovnání úpravy textu (diff)' : 'Stanza Diff Editor'}
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-4 text-[12px]">
          {notice && <div className="p-2.5 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-emerald-300">{notice}</div>}

          {tab === 'templates' ? (
            <>
              <div className="rounded-xl bg-[#111318] border border-white/[0.08] p-3.5 space-y-2.5">
                <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
                  <input value={name} onChange={(e) => setName(e.target.value)} placeholder={cs ? 'Název šablony' : 'Template name'} className="col-span-2 bg-[#090A0D] border border-white/[0.08] rounded px-2.5 py-1.5 text-white" />
                  <input value={genre} onChange={(e) => setGenre(e.target.value)} placeholder="genre" className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white" />
                  <input value={mood} onChange={(e) => setMood(e.target.value)} placeholder="mood" className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-white" />
                </div>
                <textarea value={prompt} onChange={(e) => setPrompt(e.target.value)} rows={2} placeholder={cs ? 'Zadání (prompt)…' : 'Prompt…'} className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-2.5 py-1.5 text-white" />
                <div className="flex items-center gap-2 flex-wrap">
                  <input type="number" min={40} max={240} value={bpm} onChange={(e) => setBpm(Number(e.target.value) || 110)} className="w-20 bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white" />
                  <span className="text-[#687283]">BPM</span>
                  <input type="number" min={5} max={1800} value={durationSec} onChange={(e) => setDurationSec(Number(e.target.value) || 30)} className="w-20 bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1 font-mono text-white" />
                  <span className="text-[#687283]">s</span>
                  <button
                    type="button"
                    disabled={!name.trim() || !prompt.trim()}
                    onClick={async () => {
                      await desktopApi.savePromptTemplate({
                        id: '',
                        name: name.trim(),
                        category: 'general',
                        prompt: prompt.trim(),
                        negative_prompt: null,
                        genre,
                        mood,
                        bpm,
                        duration_sec: durationSec,
                        sections_json: null,
                        voice: 'instrumental',
                        vocal_language: lang,
                        voiceover_safe: true,
                        notes: null,
                        created_at: '',
                      });
                      setName('');
                      setPrompt('');
                      await load();
                      setNotice(cs ? 'Šablona uložena.' : 'Template saved.');
                    }}
                    className="ml-auto flex items-center gap-1 px-3 py-1.5 rounded bg-[#FF5A36] text-white font-medium disabled:opacity-40"
                  >
                    <Plus className="w-3.5 h-3.5" /> {cs ? 'Uložit šablonu' : 'Save Template'}
                  </button>
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={async () => {
                    const js = await desktopApi.exportPromptTemplatesJson();
                    await navigator.clipboard?.writeText(js).catch(() => {});
                    setImportText(js);
                    setShowIo(true);
                    setNotice(cs ? 'Exportováno bez citlivých údajů (zkopírováno do schránky).' : 'Exported without secrets (copied to clipboard).');
                  }}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white"
                >
                  <Download className="w-3.5 h-3.5" /> {cs ? 'Export JSON' : 'Export JSON'}
                </button>
                <button
                  type="button"
                  onClick={() => setShowIo((v) => !v)}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-white"
                >
                  <Upload className="w-3.5 h-3.5" /> {cs ? 'Import JSON' : 'Import JSON'}
                </button>
              </div>

              {showIo && (
                <div className="space-y-2 p-3 rounded-lg bg-[#090A0D] border border-white/[0.08]">
                  <textarea value={importText} onChange={(e) => setImportText(e.target.value)} rows={4} className="w-full bg-[#111318] border border-white/[0.08] rounded p-2 font-mono text-[11px] text-white" />
                  <button
                    type="button"
                    onClick={async () => {
                      const count = await desktopApi.importPromptTemplatesJson(importText);
                      await load();
                      setNotice(cs ? `Importováno ${count} šablon.` : `Imported ${count} template(s).`);
                    }}
                    className="px-3 py-1 rounded bg-[#FF5A36] text-white"
                  >
                    {cs ? 'Importovat' : 'Import'}
                  </button>
                </div>
              )}

              <div className="space-y-2">
                {items.map((tpl) => (
                  <div key={tpl.id} className="rounded-xl bg-[#111318] border border-white/[0.07] p-3 flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <div className="font-semibold text-white">{tpl.name}</div>
                      <div className="text-[11px] font-mono text-[#687283]">
                        {tpl.genre} · {tpl.mood} · {tpl.bpm} BPM · {tpl.duration_sec}s
                      </div>
                      <div className="text-[11px] text-[#9AA3B2] truncate max-w-md">{tpl.prompt}</div>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => {
                          onApplyTemplate(tpl);
                          onClose();
                        }}
                        className="px-2.5 py-1 rounded bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 text-[#FF8A3D]"
                      >
                        {cs ? 'Použít' : 'Apply'}
                      </button>
                      <button
                        type="button"
                        onClick={async () => {
                          await desktopApi.deletePromptTemplate(tpl.id);
                          await load();
                        }}
                        className="p-1.5 rounded hover:bg-rose-500/20 text-[#687283] hover:text-rose-400"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </>
          ) : (
            <div className="space-y-3">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <label className="space-y-1">
                  <span className="text-[#9AA3B2]">{cs ? 'Původní sloka' : 'Original stanza'}</span>
                  <textarea value={origStanza} onChange={(e) => setOrigStanza(e.target.value)} rows={6} className="w-full bg-[#111318] border border-white/[0.08] rounded p-2 text-white font-mono" />
                </label>
                <label className="space-y-1">
                  <span className="text-[#9AA3B2]">{cs ? 'Upravená sloka' : 'Edited stanza'}</span>
                  <textarea value={editedStanza} onChange={(e) => setEditedStanza(e.target.value)} rows={6} className="w-full bg-[#111318] border border-white/[0.08] rounded p-2 text-white font-mono" />
                </label>
              </div>
              <div className="rounded-lg bg-[#090A0D] border border-white/[0.08] p-3 font-mono text-[11.5px] space-y-1">
                {Array.from({ length: maxLines }).map((_, i) => {
                  const a = origLines[i] ?? '';
                  const b = newLines[i] ?? '';
                  if (a === b) return <div key={i} className="text-[#9AA3B2]">  {a}</div>;
                  return (
                    <div key={i} className="space-y-0.5">
                      {a && <div className="text-rose-400 bg-rose-500/10 px-1 rounded">− {a}</div>}
                      {b && <div className="text-emerald-400 bg-emerald-500/10 px-1 rounded">+ {b}</div>}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
