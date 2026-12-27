import React, { useEffect, useState } from 'react';
import { Anchor, ChevronDown, Download, Layers, Lock, Unlock, X } from 'lucide-react';
import { LIBRARY_GENRES } from '../lib/catalog';
import type { SessionStyleDna, TakeRecord } from '../types';
import type { Lang } from '../i18n/strings';

interface StyleDnaBarProps {
  lang: Lang;
  sessionId: string;
  dna: SessionStyleDna;
  sessionTakes: TakeRecord[];
  busy: boolean;
  onSaveDna: (next: SessionStyleDna) => Promise<void>;
  onUnpinAnchor: (takeId: string) => Promise<void>;
  onGenerateMotifPack: (roles: { role: string; durationSec: number; energy: number; promptNote: string }[]) => Promise<void>;
  onExportPack: (opts: { onlyKept: boolean; normalizeLufs: number | null; voiceoverPocket: boolean }) => Promise<void>;
}

const KEYS = [
  'C major', 'C minor', 'C# minor', 'D major', 'D minor', 'D# minor',
  'E major', 'E minor', 'F major', 'F minor', 'F# minor', 'G major',
  'G minor', 'G# minor', 'A major', 'A minor', 'A# minor', 'B major', 'B minor',
];

const MOTIF_PACK_BATCH = [
  { role: 'main', durationSec: 60, energy: 4, promptNote: 'main thematic motif with full arrangement' },
  { role: 'underscore', durationSec: 45, energy: 2, promptNote: 'sparse calm underscore bed under speech' },
  { role: 'tension', durationSec: 30, energy: 4, promptNote: 'rising suspense build and pulse' },
  { role: 'sting', durationSec: 5, energy: 5, promptNote: 'short punchy transition sting' },
];

export const StyleDnaBar: React.FC<StyleDnaBarProps> = ({
  lang,
  sessionId,
  dna,
  sessionTakes,
  busy,
  onSaveDna,
  onUnpinAnchor,
  onGenerateMotifPack,
  onExportPack,
}) => {
  const [open, setOpen] = useState(false);
  const [packOpen, setPackOpen] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const [packOnlyKept, setPackOnlyKept] = useState(false);
  const [packNormalize, setPackNormalize] = useState(true);
  const [packVoPocket, setPackVoPocket] = useState(false);
  const [draft, setDraft] = useState<SessionStyleDna>(dna);
  const [instText, setInstText] = useState(dna.instruments.join(', '));
  const [negText, setNegText] = useState(dna.negative_elements.join(', '));

  const syncFromProp = () => {
    setDraft(dna);
    setInstText(dna.instruments.join(', '));
    setNegText(dna.negative_elements.join(', '));
  };

  useEffect(() => {
    syncFromProp();
    setPackOpen(false);
  }, [sessionId, dna.enabled, dna.genre, dna.subgenre, dna.musical_key, dna.bpm_min, dna.bpm_max, dna.style_strength, dna.target_lufs, dna.instruments.join('|'), dna.negative_elements.join('|')]);

  useEffect(() => {
    if (!packOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setPackOpen(false);
    };
    const onClick = () => setPackOpen(false);
    window.addEventListener('keydown', onKey);
    window.addEventListener('click', onClick);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('click', onClick);
    };
  }, [packOpen]);

  const anchorTakes = dna.anchor_take_ids
    .map((id) => sessionTakes.find((t) => t.id === id))
    .filter((t): t is TakeRecord => Boolean(t));

  return (
    <div className="shrink-0 px-5 pt-3 pb-1 bg-[#090A0D]">
      <div className="flex items-center justify-between gap-2 flex-wrap px-3 py-2 rounded-xl bg-[#111318] border border-white/[0.08]">
        <div className="flex items-center gap-2 flex-wrap min-w-0">
          <button
            type="button"
            onClick={() => void onSaveDna({ ...dna, enabled: !dna.enabled })}
            className={`flex items-center gap-1.5 px-2 py-1 rounded-md text-[11.5px] font-medium border transition ${
              dna.enabled
                ? 'bg-[#FF5A36]/15 border-[#FF5A36]/40 text-[#FF8A3D]'
                : 'bg-white/[0.04] border-white/[0.08] text-[#9AA3B2] hover:text-white'
            }`}
            title="Project Style Lock"
          >
            {dna.enabled ? <Lock className="w-3 h-3" /> : <Unlock className="w-3 h-3" />}
            <span>Style DNA</span>
          </button>

          {dna.enabled ? (
            <div className="flex items-center gap-1.5 text-[11px] font-mono text-[#9AA3B2] flex-wrap">
              <span className="px-1.5 py-0.5 rounded bg-white/[0.05] text-white">{dna.musical_key}</span>
              <span className="px-1.5 py-0.5 rounded bg-white/[0.05]">
                {dna.bpm_min}–{dna.bpm_max} BPM
              </span>
              {dna.instruments.length > 0 && (
                <span className="px-1.5 py-0.5 rounded bg-white/[0.05]">
                  {dna.instruments.length} {lang === 'cs' ? 'nástr.' : 'inst.'}
                </span>
              )}
              {anchorTakes.length > 0 && (
                <span className="flex items-center gap-1 px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                  <Anchor className="w-2.5 h-2.5" /> {anchorTakes.length} · {dna.style_strength}%
                </span>
              )}
            </div>
          ) : (
            <span className="text-[11.5px] text-[#687283]">
              {lang === 'cs' ? 'Uzamkněte styl pro konzistenci skladeb v projektu' : 'Lock style to keep project tracks cohesive'}
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <div className="relative" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              disabled={busy}
              onClick={() => setPackOpen((v) => !v)}
              className="flex items-center gap-1 px-2 py-1 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[11.5px] text-[#C4CBD6] disabled:opacity-40"
            >
              <Layers className="w-3.5 h-3.5 text-[#FF8A3D]" /> Motif Pack
            </button>
            {packOpen && (
              <div className="absolute right-0 mt-1.5 w-64 rounded-xl bg-[#111318] border border-white/[0.14] shadow-xl p-2 z-30 space-y-1">
                <button
                  type="button"
                  onClick={() => {
                    setPackOpen(false);
                    void onGenerateMotifPack(MOTIF_PACK_BATCH);
                  }}
                  className="w-full text-left px-2.5 py-1.5 rounded-lg bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 text-[12px] font-medium text-[#FF8A3D]"
                >
                  {lang === 'cs' ? 'Celý balíček (4 role)' : 'Full Motif Pack (4 roles)'}
                </button>
                {MOTIF_PACK_BATCH.map((m) => (
                  <button
                    key={m.role}
                    type="button"
                    onClick={() => {
                      setPackOpen(false);
                      void onGenerateMotifPack([m]);
                    }}
                    className="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg hover:bg-white/[0.06] text-[11.5px] text-[#C4CBD6]"
                  >
                    <span className="capitalize">{m.role}</span>
                    <span className="font-mono text-[#687283]">{m.durationSec}s</span>
                  </button>
                ))}
              </div>
            )}
          </div>

          <div className="relative" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              disabled={busy || sessionTakes.length === 0}
              onClick={() => {
                setExportOpen((v) => !v);
                setPackOpen(false);
              }}
              className="flex items-center gap-1 px-2 py-1 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[11.5px] text-[#C4CBD6] disabled:opacity-40"
              title={lang === 'cs' ? 'Exportovat Project Sound Pack' : 'Export Project Sound Pack'}
            >
              <Download className="w-3.5 h-3.5" /> Pack
            </button>
            {exportOpen && (
              <div className="absolute right-0 mt-1.5 w-60 rounded-xl bg-[#111318] border border-white/[0.14] shadow-xl p-3 z-30 space-y-2 text-[11.5px]">
                <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                  <input type="checkbox" checked={packOnlyKept} onChange={(e) => setPackOnlyKept(e.target.checked)} className="accent-[#FF5A36]" />
                  {lang === 'cs' ? 'Jen vybrané (kept)' : 'Only kept takes'}
                </label>
                <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                  <input type="checkbox" checked={packNormalize} onChange={(e) => setPackNormalize(e.target.checked)} className="accent-[#FF5A36]" />
                  {lang === 'cs' ? `Normalizovat (${dna.target_lufs || -16} LUFS)` : `Normalize (${dna.target_lufs || -16} LUFS)`}
                </label>
                <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                  <input type="checkbox" checked={packVoPocket} onChange={(e) => setPackVoPocket(e.target.checked)} disabled={!packNormalize} className="accent-[#FF5A36]" />
                  {lang === 'cs' ? 'Voice-over EQ pocket' : 'Voice-over EQ pocket'}
                </label>
                <button
                  type="button"
                  onClick={() => {
                    setExportOpen(false);
                    void onExportPack({
                      onlyKept: packOnlyKept,
                      normalizeLufs: packNormalize ? dna.target_lufs || -16 : null,
                      voiceoverPocket: packNormalize && packVoPocket,
                    });
                  }}
                  className="w-full py-1.5 rounded-md bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] text-white font-semibold"
                >
                  {lang === 'cs' ? 'Exportovat balíček' : 'Export pack'}
                </button>
              </div>
            )}
          </div>

          <button
            type="button"
            onClick={() => {
              if (!open) syncFromProp();
              setOpen((v) => !v);
            }}
            className="flex items-center gap-1 px-2 py-1 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[11.5px] text-white"
          >
            {lang === 'cs' ? 'Upravit' : 'Edit'}
            <ChevronDown className={`w-3.5 h-3.5 transition-transform ${open ? 'rotate-180' : ''}`} />
          </button>
        </div>
      </div>

      {open && (
        <div className="mt-2 p-4 rounded-xl bg-[#111318] border border-white/[0.1] space-y-3 text-[12px]">
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
            <label>
              <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Žánr' : 'Genre'}</span>
              <select
                value={draft.genre}
                onChange={(e) => setDraft({ ...draft, genre: e.target.value })}
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
              >
                {LIBRARY_GENRES.map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.label[lang]}
                  </option>
                ))}
              </select>
            </label>
            <label>
              <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Podžánr / éra' : 'Subgenre / era'}</span>
              <input
                value={draft.subgenre}
                onChange={(e) => setDraft({ ...draft, subgenre: e.target.value })}
                placeholder="noir chamber, 1920s"
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
              />
            </label>
            <label>
              <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Tónina' : 'Musical Key'}</span>
              <select
                value={draft.musical_key}
                onChange={(e) => setDraft({ ...draft, musical_key: e.target.value })}
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white font-mono"
              >
                {KEYS.map((k) => (
                  <option key={k} value={k}>
                    {k}
                  </option>
                ))}
              </select>
            </label>
            <div className="grid grid-cols-2 gap-1.5">
              <label>
                <span className="text-[11px] text-[#9AA3B2]">BPM min</span>
                <input
                  type="number"
                  min={40}
                  max={240}
                  value={draft.bpm_min}
                  onChange={(e) => setDraft({ ...draft, bpm_min: Number(e.target.value) || 80 })}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white font-mono"
                />
              </label>
              <label>
                <span className="text-[11px] text-[#9AA3B2]">BPM max</span>
                <input
                  type="number"
                  min={40}
                  max={240}
                  value={draft.bpm_max}
                  onChange={(e) => setDraft({ ...draft, bpm_max: Number(e.target.value) || 130 })}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white font-mono"
                />
              </label>
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <label>
              <span className="text-[11px] text-[#9AA3B2]">
                {lang === 'cs' ? 'Povinné nástroje (oddělit čárkou)' : 'Instruments (comma-separated)'}
              </span>
              <input
                value={instText}
                onChange={(e) => setInstText(e.target.value)}
                placeholder="felt piano, muted cello, brush snare"
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
              />
            </label>
            <label>
              <span className="text-[11px] text-[#9AA3B2]">
                {lang === 'cs' ? 'Zakázané prvky (Negative Prompt)' : 'Forbidden elements (Negative)'}
              </span>
              <input
                value={negText}
                onChange={(e) => setNegText(e.target.value)}
                placeholder="dubstep, trap hi-hats, aggressive synth"
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
              />
            </label>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5 items-end">
            <label className="sm:col-span-1">
              <span className="text-[11px] text-[#9AA3B2]">
                {lang === 'cs' ? 'Charakter produkce' : 'Production notes'}
              </span>
              <input
                value={draft.production_notes}
                onChange={(e) => setDraft({ ...draft, production_notes: e.target.value })}
                placeholder="warm tape saturation, intimate room"
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
              />
            </label>
            <label>
              <span className="flex justify-between text-[11px] text-[#9AA3B2]">
                <span>{lang === 'cs' ? 'Síla stylu' : 'Style strength'}</span>
                <span className="font-mono text-white">{draft.style_strength}%</span>
              </span>
              <input
                type="range"
                min={20}
                max={100}
                value={draft.style_strength}
                onChange={(e) => setDraft({ ...draft, style_strength: Number(e.target.value) })}
                className="mt-2 w-full accent-[#FF5A36]"
              />
            </label>
            <label>
              <span className="text-[11px] text-[#9AA3B2]">Target LUFS</span>
              <select
                value={draft.target_lufs}
                onChange={(e) => setDraft({ ...draft, target_lufs: Number(e.target.value) })}
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white font-mono"
              >
                <option value={-14}>-14 LUFS (Streaming / YT)</option>
                <option value={-16}>-16 LUFS (Social / Balanced)</option>
                <option value={-18}>-18 LUFS (Voiceover Bed)</option>
              </select>
            </label>
          </div>

          {anchorTakes.length > 0 && (
            <div className="pt-2 border-t border-white/[0.06] flex items-center gap-2 flex-wrap">
              <span className="text-[11px] text-[#9AA3B2] flex items-center gap-1">
                <Anchor className="w-3 h-3 text-emerald-400" />
                {lang === 'cs' ? 'Připnuté kotvy stylu:' : 'Pinned style anchors:'}
              </span>
              {anchorTakes.map((at) => (
                <span
                  key={at.id}
                  className="flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-500/15 border border-emerald-500/30 text-[11px] text-emerald-300"
                >
                  {lang === 'cs' ? at.title_cs : at.title_en}
                  <button
                    type="button"
                    onClick={() => void onUnpinAnchor(at.id)}
                    className="hover:text-white"
                  >
                    <X className="w-3 h-3" />
                  </button>
                </span>
              ))}
            </div>
          )}

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={() => setOpen(false)}
              className="px-3 py-1.5 rounded-md bg-white/[0.05] text-[#9AA3B2] hover:text-white"
            >
              {lang === 'cs' ? 'Zavřít' : 'Close'}
            </button>
            <button
              type="button"
              onClick={async () => {
                const safeMin = Math.max(40, Math.min(240, draft.bpm_min || 80));
                const safeMax = Math.max(40, Math.min(240, draft.bpm_max || 130));
                await onSaveDna({
                  ...draft,
                  bpm_min: Math.min(safeMin, safeMax),
                  bpm_max: Math.max(safeMin, safeMax),
                  style_strength: Math.max(0, Math.min(100, draft.style_strength)),
                  enabled: true,
                  instruments: instText.split(',').map((s) => s.trim()).filter(Boolean),
                  negative_elements: negText.split(',').map((s) => s.trim()).filter(Boolean),
                });
                setOpen(false);
              }}
              className="px-3.5 py-1.5 rounded-md bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] font-semibold text-white"
            >
              {lang === 'cs' ? 'Uložit a aktivovat Style DNA' : 'Save & Enable Style DNA'}
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
