import React, { useEffect, useRef, useState } from 'react';
import {
  ArrowLeft,
  BookOpen,
  Bug,
  ChevronRight,
  Info,
  Keyboard,
  LifeBuoy,
  Search,
  Sparkles,
  X,
} from 'lucide-react';
import type { Lang } from '../i18n/strings';
import { getHelpArticle, searchHelpArticles } from '../help';
import type { HelpActionId, HelpTopicId } from '../help/types';
import { getShortcutDefinitions, type DesktopEnvKind } from '../lib/actions';

interface HelpPanelProps {
  lang: Lang;
  open: boolean;
  topicId: HelpTopicId | null;
  desktopEnv: DesktopEnvKind;
  onSelectTopic: (topicId: HelpTopicId | null) => void;
  onClose: () => void;
  onAction: (action: HelpActionId) => void;
  onOpenAboutTab: (tab: 'overview' | 'whats-new' | 'diagnostics' | 'report-bug') => void;
}

export const HelpPanel: React.FC<HelpPanelProps> = ({
  lang,
  open,
  topicId,
  desktopEnv,
  onSelectTopic,
  onClose,
  onAction,
  onOpenAboutTab,
}) => {
  const [query, setQuery] = useState('');
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);
  const cs = lang === 'cs';

  useEffect(() => {
    if (open && !wasOpenRef.current) {
      prevFocusRef.current = document.activeElement as HTMLElement | null;
      window.setTimeout(() => searchInputRef.current?.focus(), 0);
    } else if (!open && wasOpenRef.current) {
      setQuery('');
      const target = prevFocusRef.current;
      prevFocusRef.current = null;
      window.setTimeout(() => target?.focus(), 0);
    }
    wasOpenRef.current = open;
  }, [open]);

  if (!open) return null;

  const activeResult = topicId ? getHelpArticle(topicId, lang) : null;
  const searchResults = searchHelpArticles(query, lang);
  const shortcuts = getShortcutDefinitions(lang, desktopEnv);

  return (
    <aside
      aria-label={cs ? 'Nápověda pro LocalioSound Studio' : 'LocalioSound Studio Help'}
      className="fixed lg:static inset-y-0 right-0 z-40 w-full max-w-[380px] shrink-0 bg-[#0D0F14] border-l border-white/[0.08] flex flex-col h-full shadow-2xl lg:shadow-none"
    >
      {/* Header */}
      <div className="h-12 shrink-0 px-3.5 border-b border-white/[0.07] flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          {activeResult ? (
            <button
              type="button"
              onClick={() => onSelectTopic(null)}
              className="p-1 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]"
              aria-label={cs ? 'Zpět na přehled nápovědy' : 'Back to Help home'}
            >
              <ArrowLeft className="w-4 h-4" />
            </button>
          ) : (
            <BookOpen className="w-4 h-4 text-[#FF5A36] shrink-0" />
          )}
          <h2 className="text-[13px] font-semibold text-white truncate">
            {activeResult
              ? activeResult.article.title
              : cs
                ? 'Nápověda (offline)'
                : 'Help Center (offline)'}
          </h2>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="p-1 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]"
          aria-label={cs ? 'Zavřít nápovědu' : 'Close Help'}
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-3.5 space-y-4">
        {!activeResult ? (
          <>
            {/* Search */}
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-[#687283] absolute left-3 top-2.5" />
              <input
                ref={searchInputRef}
                type="search"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={
                  cs
                    ? 'Hledat (např. vyrez, export, ffmpeg, neovereno)…'
                    : 'Search (e.g. cut, export, ffmpeg, unverified)…'
                }
                aria-label={cs ? 'Vyhledat v nápovědě' : 'Search help articles'}
                className="w-full bg-[#111318] border border-white/[0.09] rounded-lg pl-8 pr-3 py-2 text-[12.5px] text-white placeholder-[#687283] focus:outline-none focus:border-[#FF5A36]/60"
              />
            </div>

            {!query.trim() && (
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => onSelectTopic('first-track')}
                  className="p-2.5 rounded-lg bg-[#111318] hover:bg-white/[0.06] border border-white/[0.07] text-left space-y-1 transition"
                >
                  <Sparkles className="w-3.5 h-3.5 text-[#FF8A3D]" />
                  <div className="text-[12px] font-medium text-white">
                    {cs ? 'První kroky' : 'First steps'}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => onSelectTopic('updates-troubleshooting')}
                  className="p-2.5 rounded-lg bg-[#111318] hover:bg-white/[0.06] border border-white/[0.07] text-left space-y-1 transition"
                >
                  <LifeBuoy className="w-3.5 h-3.5 text-amber-300" />
                  <div className="text-[12px] font-medium text-white">
                    {cs ? 'Řešit problém' : 'Troubleshoot'}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => onSelectTopic('keyboard-shortcuts')}
                  className="p-2.5 rounded-lg bg-[#111318] hover:bg-white/[0.06] border border-white/[0.07] text-left space-y-1 transition"
                >
                  <Keyboard className="w-3.5 h-3.5 text-sky-300" />
                  <div className="text-[12px] font-medium text-white">
                    {cs ? 'Zkratky' : 'Shortcuts'}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => onOpenAboutTab('whats-new')}
                  className="p-2.5 rounded-lg bg-[#111318] hover:bg-white/[0.06] border border-white/[0.07] text-left space-y-1 transition"
                >
                  <Info className="w-3.5 h-3.5 text-emerald-300" />
                  <div className="text-[12px] font-medium text-white">
                    {cs ? 'Co je nového' : 'What’s New'}
                  </div>
                </button>
              </div>
            )}

            {/* Topic list */}
            <div className="space-y-1.5">
              <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#687283] px-1">
                {query.trim()
                  ? cs
                    ? `Výsledky (${searchResults.length})`
                    : `Results (${searchResults.length})`
                  : cs
                    ? 'Všechna témata'
                    : 'All topics'}
              </div>
              {searchResults.map((art) => (
                <button
                  key={art.id}
                  type="button"
                  onClick={() => onSelectTopic(art.id)}
                  className="w-full flex items-start justify-between gap-2 p-2.5 rounded-lg bg-[#111318] hover:bg-white/[0.06] border border-white/[0.06] text-left transition"
                >
                  <div className="min-w-0">
                    <div className="text-[12.5px] font-medium text-white">{art.title}</div>
                    <div className="text-[11px] text-[#9AA3B2] line-clamp-2 mt-0.5">{art.summary}</div>
                  </div>
                  <ChevronRight className="w-3.5 h-3.5 text-[#687283] shrink-0 mt-1" />
                </button>
              ))}
              {searchResults.length === 0 && (
                <div className="py-8 text-center text-[12px] text-[#687283]">
                  {cs
                    ? 'Žádná kapitola neodpovídá hledanému výrazu.'
                    : 'No help articles match your search.'}
                </div>
              )}
            </div>

            <div className="pt-3 border-t border-white/[0.07] flex items-center gap-2">
              <button
                type="button"
                onClick={() => onOpenAboutTab('overview')}
                className="flex-1 flex items-center justify-center gap-1.5 py-2 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
              >
                <Info className="w-3.5 h-3.5" />
                {cs ? 'O aplikaci' : 'About'}
              </button>
              <button
                type="button"
                onClick={() => onOpenAboutTab('report-bug')}
                className="flex-1 flex items-center justify-center gap-1.5 py-2 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
              >
                <Bug className="w-3.5 h-3.5" />
                {cs ? 'Nahlásit chybu' : 'Report bug'}
              </button>
            </div>
          </>
        ) : (
          <article className="space-y-4 text-[12.5px]">
            {activeResult.fallbackUsed && (
              <div className="p-2.5 rounded-lg bg-amber-500/12 border border-amber-500/30 text-[11.5px] text-amber-200">
                {cs
                  ? 'Tento článek ještě není přeložen do češtiny. Zobrazuje se anglická verze.'
                  : 'This article is shown in English fallback.'}
              </div>
            )}

            <p className="text-[#C4CBD6] leading-relaxed">{activeResult.article.summary}</p>

            <section className="p-3 rounded-lg bg-[#111318] border border-white/[0.06] space-y-1">
              <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#FF8A3D]">
                {cs ? 'Cíl' : 'Goal'}
              </h3>
              <p className="text-white leading-relaxed">{activeResult.article.goal}</p>
            </section>

            {activeResult.article.prerequisites.length > 0 && (
              <section className="space-y-1.5">
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                  {cs ? 'Předpoklady' : 'Prerequisites'}
                </h3>
                <ul className="list-disc pl-4 space-y-1 text-[#C4CBD6]">
                  {activeResult.article.prerequisites.map((p) => (
                    <li key={p}>{p}</li>
                  ))}
                </ul>
              </section>
            )}

            <section className="space-y-1.5">
              <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                {cs ? 'Postup' : 'Steps'}
              </h3>
              <ol className="list-decimal pl-4 space-y-1.5 text-[#E5E7EB]">
                {activeResult.article.steps.map((s) => (
                  <li key={s} className="leading-relaxed">
                    {s}
                  </li>
                ))}
              </ol>
            </section>

            {/* Live keyboard shortcut list inside keyboard-shortcuts topic */}
            {activeResult.article.id === 'keyboard-shortcuts' && (
              <section className="space-y-1.5">
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                  {cs ? 'Aktivní zkratky' : 'Active shortcuts'}
                </h3>
                <div className="rounded-lg bg-[#111318] border border-white/[0.07] divide-y divide-white/[0.06]">
                  {shortcuts.map((sc) => (
                    <div key={sc.id} className="flex items-start justify-between gap-2 px-3 py-2">
                      <div className="min-w-0">
                        <div className="text-[12px] text-white">{sc.label}</div>
                        <div className="text-[10.5px] text-[#687283]">{sc.context}</div>
                      </div>
                      <kbd className="text-[10.5px] font-mono px-1.5 py-0.5 rounded bg-white/[0.08] text-[#FF8A3D] whitespace-nowrap shrink-0">
                        {sc.keys}
                      </kbd>
                    </div>
                  ))}
                </div>
              </section>
            )}

            <section className="p-3 rounded-lg bg-emerald-500/10 border border-emerald-500/25 space-y-1">
              <h3 className="text-[11px] font-semibold uppercase tracking-wider text-emerald-300">
                {cs ? 'Očekávaný výsledek' : 'Expected result'}
              </h3>
              <p className="text-[#E5E7EB] leading-relaxed">{activeResult.article.expectedResult}</p>
            </section>

            {activeResult.article.troubleshooting.length > 0 && (
              <section className="space-y-1.5">
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-amber-300">
                  {cs ? 'Při potížích' : 'Troubleshooting'}
                </h3>
                <ul className="list-disc pl-4 space-y-1 text-[#C4CBD6]">
                  {activeResult.article.troubleshooting.map((tr) => (
                    <li key={tr}>{tr}</li>
                  ))}
                </ul>
              </section>
            )}

            {activeResult.article.actions && activeResult.article.actions.length > 0 && (
              <div className="flex flex-wrap gap-2 pt-1">
                {activeResult.article.actions.map((act) => (
                  <button
                    key={act.id}
                    type="button"
                    onClick={() => onAction(act.id)}
                    className="px-3 py-1.5 rounded-md bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 border border-[#FF5A36]/35 text-[11.5px] font-medium text-[#FF8A3D] transition"
                  >
                    {act.label}
                  </button>
                ))}
              </div>
            )}

            {activeResult.article.relatedTopics.length > 0 && (
              <section className="pt-3 border-t border-white/[0.07] space-y-1.5">
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                  {cs ? 'Související témata' : 'Related topics'}
                </h3>
                <div className="flex flex-col gap-1">
                  {activeResult.article.relatedTopics.map((rid) => {
                    const rel = getHelpArticle(rid, lang);
                    if (!rel) return null;
                    return (
                      <button
                        key={rid}
                        type="button"
                        onClick={() => onSelectTopic(rid)}
                        className="flex items-center justify-between px-2.5 py-1.5 rounded-md bg-white/[0.04] hover:bg-white/[0.09] text-left text-[12px] text-[#C4CBD6] hover:text-white"
                      >
                        <span>{rel.article.title}</span>
                        <ChevronRight className="w-3.5 h-3.5 text-[#687283]" />
                      </button>
                    );
                  })}
                </div>
              </section>
            )}

            <button
              type="button"
              onClick={() => onSelectTopic(null)}
              className="w-full py-2 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
            >
              ← {cs ? 'Zpět na přehled nápovědy' : 'Back to Help home'}
            </button>
          </article>
        )}
      </div>
    </aside>
  );
};
