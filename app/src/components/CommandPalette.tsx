import React, { useEffect, useState } from 'react';
import { Search } from 'lucide-react';
import type { Lang } from '../i18n/strings';
import { normalizeSearchText } from '../lib/actions';

export interface CommandItem {
  id: string;
  label: string;
  hint?: string;
  keywords?: string[];
  action: () => void;
}

interface CommandPaletteProps {
  lang: Lang;
  open: boolean;
  onClose: (restoreFocus?: boolean) => void;
  items: CommandItem[];
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({ lang, open, onClose, items }) => {
  const [query, setQuery] = useState('');
  const [activeIdx, setActiveIdx] = useState(0);

  useEffect(() => {
    if (open) {
      setQuery('');
      setActiveIdx(0);
    }
  }, [open]);

  if (!open) return null;

  const q = normalizeSearchText(query);
  const filtered = q
    ? items.filter((item) => {
        const hay = normalizeSearchText(
          [item.label, item.hint ?? '', ...(item.keywords ?? [])].join(' '),
        );
        return hay.includes(q);
      })
    : items;

  const clampedIdx = filtered.length > 0 ? Math.min(activeIdx, filtered.length - 1) : 0;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/60 backdrop-blur-sm flex items-start justify-center pt-[14vh]"
      onClick={() => onClose(true)}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={lang === 'cs' ? 'Paleta příkazů' : 'Command Palette'}
        className="w-full max-w-[520px] bg-[#111318] border border-white/[0.14] rounded-xl shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 px-4 py-3 border-b border-white/[0.08]">
          <Search className="w-4 h-4 text-[#687283]" />
          <input
            autoFocus
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActiveIdx(0);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                e.stopPropagation();
                onClose(true);
              } else if (e.key === 'ArrowDown' && filtered.length > 0) {
                e.preventDefault();
                setActiveIdx((i) => (i + 1) % filtered.length);
              } else if (e.key === 'ArrowUp' && filtered.length > 0) {
                e.preventDefault();
                setActiveIdx((i) => (i - 1 + filtered.length) % filtered.length);
              } else if (e.key === 'Enter' && filtered[clampedIdx]) {
                e.preventDefault();
                filtered[clampedIdx].action();
                onClose(false);
              }
            }}
            placeholder={
              lang === 'cs'
                ? 'Hledat příkazy, nápovědu, verzi, podporu…'
                : 'Search commands, help, about, version, support…'
            }
            className="flex-1 bg-transparent text-[13.5px] text-white placeholder-[#687283] focus:outline-none"
          />
          <kbd className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">ESC</kbd>
        </div>

        <div className="max-h-[320px] overflow-y-auto p-1.5" role="listbox">
          {filtered.map((item, idx) => (
            <button
              key={item.id}
              type="button"
              role="option"
              aria-selected={idx === clampedIdx}
              onMouseEnter={() => setActiveIdx(idx)}
              onClick={() => {
                item.action();
                onClose(false);
              }}
              className={`w-full flex items-center justify-between px-3 py-2 rounded-lg text-[13px] transition text-left ${
                idx === clampedIdx
                  ? 'bg-[#FF5A36]/20 text-white'
                  : 'text-[#E5E8EE] hover:bg-[#FF5A36]/15 hover:text-white'
              }`}
            >
              <span>{item.label}</span>
              {item.hint && <span className="text-[11px] font-mono text-[#687283]">{item.hint}</span>}
            </button>
          ))}
          {filtered.length === 0 && (
            <div className="py-6 text-center text-[12px] text-[#687283]">
              {lang === 'cs' ? 'Žádné odpovídající akce.' : 'No matching commands.'}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
