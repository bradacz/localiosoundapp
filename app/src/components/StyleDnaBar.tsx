import React, { useEffect, useRef, useState } from 'react';
import {
  Anchor,
  AudioWaveform,
  Check,
  ChevronDown,
  Download,
  FlaskConical,
  GitBranch,
  GitCompare,
  Layers,
  Lock,
  SlidersHorizontal,
  Unlock,
  Upload,
  Wrench,
  X,
} from 'lucide-react';
import { LIBRARY_GENRES } from '../lib/catalog';
import { WAVEFORM_STYLE_OPTIONS, type WaveformStyle } from './WaveformCanvas';
import type { SessionStyleDna, TakeRecord } from '../types';
import type { Lang } from '../i18n/strings';

interface StyleDnaBarProps {
  lang: Lang;
  sessionId: string;
  dna: SessionStyleDna;
  sessionTakes: TakeRecord[];
  busy: boolean;
  waveformStyle?: WaveformStyle;
  onChangeWaveformStyle?: (style: WaveformStyle) => void;
  onImportAudio?: () => void;
  onOpenMixer?: () => void;
  onOpenCompare?: () => void;
  onOpenVersionTree?: () => void;
  onOpenLabs?: () => void;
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

type ToolsSubPanel = 'root' | 'motif' | 'pack' | 'eq';

export const StyleDnaBar: React.FC<StyleDnaBarProps> = ({
  lang,
  sessionId,
  dna,
  sessionTakes,
  busy,
  waveformStyle = 'ribbon',
  onChangeWaveformStyle,
  onImportAudio,
  onOpenMixer,
  onOpenCompare,
  onOpenVersionTree,
  onOpenLabs,
  onSaveDna,
  onUnpinAnchor,
  onGenerateMotifPack,
  onExportPack,
}) => {
  const cs = lang === 'cs';
  const [open, setOpen] = useState(false);
  const [toolsOpen, setToolsOpen] = useState(false);
  const [toolsPanel, setToolsPanel] = useState<ToolsSubPanel>('root');
  const [packOnlyKept, setPackOnlyKept] = useState(false);
  const [packNormalize, setPackNormalize] = useState(true);
  const [packVoPocket, setPackVoPocket] = useState(false);
  const [draft, setDraft] = useState<SessionStyleDna>(dna);
  const [instText, setInstText] = useState(dna.instruments.join(', '));
  const [negText, setNegText] = useState(dna.negative_elements.join(', '));
  const toolsRef = useRef<HTMLDivElement | null>(null);

  const syncFromProp = () => {
    setDraft(dna);
    setInstText(dna.instruments.join(', '));
    setNegText(dna.negative_elements.join(', '));
  };

  useEffect(() => {
    syncFromProp();
    setToolsOpen(false);
    setToolsPanel('root');
  }, [
    sessionId,
    dna.enabled,
    dna.genre,
    dna.subgenre,
    dna.musical_key,
    dna.bpm_min,
    dna.bpm_max,
    dna.style_strength,
    dna.target_lufs,
    dna.instruments.join('|'),
    dna.negative_elements.join('|'),
  ]);

  useEffect(() => {
    if (!toolsOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setToolsOpen(false);
        setToolsPanel('root');
      }
    };
    const onOutside = (e: MouseEvent) => {
      if (!toolsRef.current?.contains(e.target as Node)) {
        setToolsOpen(false);
        setToolsPanel('root');
      }
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('mousedown', onOutside);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('mousedown', onOutside);
    };
  }, [toolsOpen]);

  const anchorTakes = dna.anchor_take_ids
    .map((id) => sessionTakes.find((t) => t.id === id))
    .filter((t): t is TakeRecord => Boolean(t));

  const currentEqShort =
    WAVEFORM_STYLE_OPTIONS.find((o) => o.id === waveformStyle)?.shortLabel[lang] ?? 'Ribbon';

  const closeTools = () => {
    setToolsOpen(false);
    setToolsPanel('root');
  };

  return (
    <div className="shrink-0 px-5 py-2.5 bg-[#090A0D] border-b border-white/[0.06]">
      <div className="flex items-center justify-between gap-3 flex-wrap">
        {/* Left: Style DNA compact pill + take count */}
        <div className="flex items-center gap-2.5 flex-wrap min-w-0">
          <div className="flex items-center rounded-lg bg-[#111318] border border-white/[0.08] overflow-hidden">
            <button
              type="button"
              onClick={() => void onSaveDna({ ...dna, enabled: !dna.enabled })}
              className={`flex items-center gap-1.5 px-2.5 py-1.5 text-[12px] font-medium transition ${
                dna.enabled
                  ? 'bg-[#FF5A36]/15 text-[#FF8A3D]'
                  : 'text-[#9AA3B2] hover:text-white hover:bg-white/[0.04]'
              }`}
              title={cs ? 'Zapnout / vypnout zámek Style DNA' : 'Toggle Project Style Lock'}
            >
              {dna.enabled ? <Lock className="w-3.5 h-3.5" /> : <Unlock className="w-3.5 h-3.5" />}
              <span>Style DNA</span>
            </button>
            <button
              type="button"
              onClick={() => {
                if (!open) syncFromProp();
                setOpen((v) => !v);
              }}
              className="flex items-center gap-2 px-2.5 py-1.5 border-l border-white/[0.07] text-[11.5px] text-[#9AA3B2] hover:text-white hover:bg-white/[0.04] transition"
              title={cs ? 'Upravit parametry Style DNA' : 'Edit Style DNA settings'}
            >
              {dna.enabled ? (
                <span className="flex items-center gap-1.5 font-mono">
                  <span className="text-white">{dna.musical_key}</span>
                  <span>·</span>
                  <span>
                    {dna.bpm_min}–{dna.bpm_max} BPM
                  </span>
                  {anchorTakes.length > 0 && (
                    <>
                      <span>·</span>
                      <span className="text-emerald-400 inline-flex items-center gap-0.5">
                        <Anchor className="w-3 h-3" /> {anchorTakes.length}
                      </span>
                    </>
                  )}
                </span>
              ) : (
                <span>{cs ? 'Vypnuto' : 'Off'}</span>
              )}
              <ChevronDown
                className={`w-3.5 h-3.5 text-[#687283] transition-transform ${open ? 'rotate-180' : ''}`}
              />
            </button>
          </div>

          <span className="text-[12px] font-mono text-[#687283]">
            {sessionTakes.length} {cs ? 'verzí' : sessionTakes.length === 1 ? 'take' : 'takes'}
          </span>
        </div>

        {/* Right: Primary Import + Unified Studio Tools Menu */}
        <div className="flex items-center gap-2 shrink-0">
          {onImportAudio && (
            <button
              type="button"
              onClick={onImportAudio}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#111318] border border-white/[0.08] hover:border-sky-400/40 text-[12px] font-medium text-[#D1D6E0] hover:text-white transition"
            >
              <Upload className="w-3.5 h-3.5 text-sky-400" />
              <span>{cs ? 'Importovat audio' : 'Import Audio'}</span>
            </button>
          )}

          <div className="relative" ref={toolsRef}>
            <button
              type="button"
              aria-haspopup="menu"
              aria-expanded={toolsOpen}
              onClick={() => {
                setToolsOpen((v) => !v);
                setToolsPanel('root');
              }}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg border text-[12px] font-medium transition ${
                toolsOpen
                  ? 'bg-[#FF5A36]/15 border-[#FF5A36]/40 text-white'
                  : 'bg-[#111318] border-white/[0.08] hover:border-white/[0.2] text-[#D1D6E0] hover:text-white'
              }`}
            >
              <Wrench className="w-3.5 h-3.5 text-[#FF8A3D]" />
              <span>{cs ? 'Nástroje studia' : 'Studio Tools'}</span>
              <ChevronDown
                className={`w-3.5 h-3.5 text-[#687283] transition-transform ${toolsOpen ? 'rotate-180' : ''}`}
              />
            </button>

            {toolsOpen && (
              <div
                role="menu"
                className="absolute right-0 mt-1.5 w-72 rounded-xl bg-[#111318] border border-white/[0.14] shadow-2xl p-1.5 z-40 text-[12px]"
              >
                {toolsPanel === 'root' && (
                  <div className="space-y-0.5">
                    {onOpenMixer && (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          closeTools();
                          onOpenMixer();
                        }}
                        className="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left text-[#E5E7EB] hover:bg-white/[0.07] transition"
                      >
                        <SlidersHorizontal className="w-3.5 h-3.5 text-[#FF8A3D] shrink-0" />
                        <span>{cs ? 'Multitrack Mixer / DAW' : 'Multitrack Mixer / DAW'}</span>
                      </button>
                    )}
                    {onOpenCompare && (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          closeTools();
                          onOpenCompare();
                        }}
                        className="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left text-[#E5E7EB] hover:bg-white/[0.07] transition"
                      >
                        <GitCompare className="w-3.5 h-3.5 text-sky-400 shrink-0" />
                        <span>{cs ? 'Porovnat AI modely' : 'Compare AI Models'}</span>
                      </button>
                    )}
                    {onOpenVersionTree && sessionTakes.length > 0 && (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          closeTools();
                          onOpenVersionTree();
                        }}
                        className="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left text-[#E5E7EB] hover:bg-white/[0.07] transition"
                      >
                        <GitBranch className="w-3.5 h-3.5 text-[#FF8A3D] shrink-0" />
                        <span>{cs ? 'Strom verzí' : 'Version Tree'}</span>
                      </button>
                    )}

                    <div className="my-1 border-t border-white/[0.07]" />

                    <button
                      type="button"
                      role="menuitem"
                      disabled={busy}
                      onClick={() => setToolsPanel('motif')}
                      className="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-left text-[#E5E7EB] hover:bg-white/[0.07] disabled:opacity-40 transition"
                    >
                      <span className="flex items-center gap-2.5">
                        <Layers className="w-3.5 h-3.5 text-[#FF8A3D] shrink-0" />
                        <span>{cs ? 'Sada motivů' : 'Motif Pack'}</span>
                      </span>
                      <span className="text-[11px] text-[#687283]">→</span>
                    </button>

                    <button
                      type="button"
                      role="menuitem"
                      disabled={busy || sessionTakes.length === 0}
                      onClick={() => setToolsPanel('pack')}
                      className="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-left text-[#E5E7EB] hover:bg-white/[0.07] disabled:opacity-40 transition"
                    >
                      <span className="flex items-center gap-2.5">
                        <Download className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                        <span>{cs ? 'Export Sound Pack' : 'Export Sound Pack'}</span>
                      </span>
                      <span className="text-[11px] text-[#687283]">→</span>
                    </button>

                    <div className="my-1 border-t border-white/[0.07]" />

                    {onChangeWaveformStyle && (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => setToolsPanel('eq')}
                        className="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-left text-[#E5E7EB] hover:bg-white/[0.07] transition"
                      >
                        <span className="flex items-center gap-2.5">
                          <AudioWaveform className="w-3.5 h-3.5 text-[#FF8A3D] shrink-0" />
                          <span>{cs ? 'Styl EQ vlny' : 'EQ Waveform'}</span>
                        </span>
                        <span className="text-[11px] font-mono text-[#9AA3B2]">{currentEqShort} →</span>
                      </button>
                    )}

                    {onOpenLabs && (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          closeTools();
                          onOpenLabs();
                        }}
                        className="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left text-[#9AA3B2] hover:text-white hover:bg-white/[0.07] transition"
                      >
                        <FlaskConical className="w-3.5 h-3.5 text-purple-400 shrink-0" />
                        <span>{cs ? 'Laboratoř 2.0' : 'Labs 2.0'}</span>
                      </button>
                    )}
                  </div>
                )}

                {toolsPanel === 'motif' && (
                  <div className="space-y-1 p-1">
                    <button
                      type="button"
                      onClick={() => setToolsPanel('root')}
                      className="text-[11px] text-[#9AA3B2] hover:text-white px-1.5 py-1"
                    >
                      ← {cs ? 'Zpět do nástrojů' : 'Back to tools'}
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        closeTools();
                        void onGenerateMotifPack(MOTIF_PACK_BATCH);
                      }}
                      className="w-full text-left px-2.5 py-2 rounded-lg bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 text-[12px] font-medium text-[#FF8A3D]"
                    >
                      {cs ? 'Celý balíček (4 role)' : 'Full Motif Pack (4 roles)'}
                    </button>
                    {MOTIF_PACK_BATCH.map((m) => (
                      <button
                        key={m.role}
                        type="button"
                        onClick={() => {
                          closeTools();
                          void onGenerateMotifPack([m]);
                        }}
                        className="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg hover:bg-white/[0.06] text-[12px] text-[#C4CBD6]"
                      >
                        <span className="capitalize">{m.role}</span>
                        <span className="font-mono text-[#687283]">{m.durationSec}s</span>
                      </button>
                    ))}
                  </div>
                )}

                {toolsPanel === 'pack' && (
                  <div className="space-y-2.5 p-2">
                    <button
                      type="button"
                      onClick={() => setToolsPanel('root')}
                      className="text-[11px] text-[#9AA3B2] hover:text-white"
                    >
                      ← {cs ? 'Zpět do nástrojů' : 'Back to tools'}
                    </button>
                    <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                      <input
                        type="checkbox"
                        checked={packOnlyKept}
                        onChange={(e) => setPackOnlyKept(e.target.checked)}
                        className="accent-[#FF5A36]"
                      />
                      {cs ? 'Jen vybrané (kept)' : 'Only kept takes'}
                    </label>
                    <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                      <input
                        type="checkbox"
                        checked={packNormalize}
                        onChange={(e) => setPackNormalize(e.target.checked)}
                        className="accent-[#FF5A36]"
                      />
                      {cs
                        ? `Normalizovat (${dna.target_lufs || -16} LUFS)`
                        : `Normalize (${dna.target_lufs || -16} LUFS)`}
                    </label>
                    <label className="flex items-center gap-2 text-[#C4CBD6] cursor-pointer">
                      <input
                        type="checkbox"
                        checked={packVoPocket}
                        onChange={(e) => setPackVoPocket(e.target.checked)}
                        disabled={!packNormalize}
                        className="accent-[#FF5A36]"
                      />
                      {cs ? 'Voice-over EQ pocket' : 'Voice-over EQ pocket'}
                    </label>
                    <button
                      type="button"
                      onClick={() => {
                        closeTools();
                        void onExportPack({
                          onlyKept: packOnlyKept,
                          normalizeLufs: packNormalize ? dna.target_lufs || -16 : null,
                          voiceoverPocket: packNormalize && packVoPocket,
                        });
                      }}
                      className="w-full py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] text-white font-semibold"
                    >
                      {cs ? 'Exportovat balíček' : 'Export Sound Pack'}
                    </button>
                  </div>
                )}

                {toolsPanel === 'eq' && onChangeWaveformStyle && (
                  <div className="space-y-0.5 p-1">
                    <button
                      type="button"
                      onClick={() => setToolsPanel('root')}
                      className="text-[11px] text-[#9AA3B2] hover:text-white px-1.5 py-1 mb-0.5"
                    >
                      ← {cs ? 'Zpět do nástrojů' : 'Back to tools'}
                    </button>
                    {WAVEFORM_STYLE_OPTIONS.map((opt) => {
                      const active = waveformStyle === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          role="menuitemradio"
                          aria-checked={active}
                          onClick={() => {
                            onChangeWaveformStyle(opt.id);
                            closeTools();
                          }}
                          className={`w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-left text-[12px] transition ${
                            active
                              ? 'bg-[#FF5A36]/15 text-white'
                              : 'text-[#C4CBD6] hover:bg-white/[0.06] hover:text-white'
                          }`}
                        >
                          <span className="truncate">{opt.title[lang]}</span>
                          {active && <Check className="w-3.5 h-3.5 text-[#FF8A3D] shrink-0" />}
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Expandable Style DNA Editor */}
      {open && (
        <div className="mt-2.5 p-4 rounded-xl bg-[#111318] border border-white/[0.1] space-y-3 text-[12px]">
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
            <label>
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Žánr' : 'Genre'}</span>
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
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Podžánr / éra' : 'Subgenre / era'}</span>
              <input
                value={draft.subgenre}
                onChange={(e) => setDraft({ ...draft, subgenre: e.target.value })}
                placeholder="noir chamber, 1920s"
                className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
              />
            </label>
            <label>
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Tónina' : 'Musical Key'}</span>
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
                {cs ? 'Povinné nástroje (oddělit čárkou)' : 'Instruments (comma-separated)'}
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
                {cs ? 'Zakázané prvky (Negative Prompt)' : 'Forbidden elements (Negative)'}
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
                {cs ? 'Charakter produkce' : 'Production notes'}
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
                <span>{cs ? 'Síla stylu' : 'Style strength'}</span>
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
                {cs ? 'Připnuté kotvy stylu:' : 'Pinned style anchors:'}
              </span>
              {anchorTakes.map((at) => (
                <span
                  key={at.id}
                  className="flex items-center gap-1 px-2 py-0.5 rounded-full bg-emerald-500/15 border border-emerald-500/30 text-[11px] text-emerald-300"
                >
                  {cs ? at.title_cs : at.title_en}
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
              {cs ? 'Zavřít' : 'Close'}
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
              {cs ? 'Uložit a aktivovat Style DNA' : 'Save & Enable Style DNA'}
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
