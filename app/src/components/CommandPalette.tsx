import React, { useEffect, useState } from 'react';
import { Search } from 'lucide-react';
import type { Lang } from '../i18n/strings';

export interface CommandItem {
  id: string;
  label: string;
  hint?: string;
  action: () => void;
}

interface CommandPaletteProps {
  lang: Lang;
  open: boolean;
  onClose: () => void;
  items: CommandItem[];
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({ lang, open, onClose, items }) => {
  const [query, setQuery] = useState('');

  useEffect(() => {
    if (open) setQuery('');
  }, [open]);

  if (!open) return null;

  const filtered = items.filter((item) => item.label.toLowerCase().includes(query.trim().toLowerCase()));

  return (
    <div
      className="fixed inset-0 z-50 bg-black/60 backdrop-blur-sm flex items-start justify-center pt-[14vh]"
      onClick={onClose}
    >
      <div
        className="w-full max-w-[520px] bg-[#111318] border border-white/[0.14] rounded-xl shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 px-4 py-3 border-b border-white/[0.08]">
          <Search className="w-4 h-4 text-[#687283]" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') onClose();
              if (e.key === 'Enter' && filtered[0]) {
                filtered[0].action();
                onClose();
              }
            }}
            placeholder={
              lang === 'cs'
                ? 'Hledat příkazy, sessions, AI akce…'
                : 'Search commands, sessions, AI actions…'
            }
            className="flex-1 bg-transparent text-[13.5px] text-white placeholder-[#687283] focus:outline-none"
          />
          <kbd className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-[#9AA3B2]">ESC</kbd>
        </div>

        <div className="max-h-[320px] overflow-y-auto p-1.5">
          {filtered.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => {
                item.action();
                onClose();
              }}
              className="w-full flex items-center justify-between px-3 py-2 rounded-lg text-[13px] text-[#E5E8EE] hover:bg-[#FF5A36]/15 hover:text-white transition text-left"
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
