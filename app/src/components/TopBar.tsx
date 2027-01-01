import React, { useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  Bot,
  Command,
  HelpCircle,
  Menu,
  Moon,
  PanelRightClose,
  PanelRightOpen,
  RefreshCw,
  Sparkles,
  Sun,
} from 'lucide-react';
import { isTauriRuntime } from '../lib/ipc';
import type { ProviderCreditsInfo, ProviderView, SessionRecord, VoiceEngineView, VoiceSubTab } from '../types';
import type { DesktopEnvKind } from '../lib/actions';
import { STRINGS, type Lang } from '../i18n/strings';

interface TopBarProps {
  lang: Lang;
  desktopEnv?: DesktopEnvKind;
  onToggleLang: () => void;
  resolvedTheme: 'dark' | 'light';
  onToggleTheme: () => void;
  session: SessionRecord | null;
  sectionTitle: string;
  providers: ProviderView[];
  activeProviderId: string;
  onSelectProvider: (id: string) => void;
  isVoiceSection?: boolean;
  voiceTab?: VoiceSubTab;
  onVoiceTab?: (tab: VoiceSubTab) => void;
  voiceEngines?: VoiceEngineView[];
  activeVoiceEngineId?: string | null;
  onSelectVoiceEngine?: (id: string) => void;
  activeProviderCredits?: ProviderCreditsInfo | null;
  loadingCredits?: boolean;
  onRefreshCredits?: () => void;
  onOpenCommand: () => void;
  onToggleProducerAgent?: () => void;
  producerAgentOpen?: boolean;
  onOpenHelp?: () => void;
  onOpenShortcuts?: () => void;
  onOpenWhatsNew?: () => void;
  onOpenAbout?: () => void;
  onOpenSettings?: () => void;
  onOpenBugReport?: () => void;
  onCheckUpdate?: () => void;
  inspectorOpen: boolean;
  onToggleInspector: () => void;
}

function billingBadge(provider: ProviderView | undefined, lang: Lang): string {
  if (!provider) return '';
  if (provider.capabilities.billing_mode === 'local_free') return lang === 'cs' ? 'Lokální · 0 Kč' : 'Local · Free';
  if (provider.capabilities.billing_mode === 'localiosound_credits') return lang === 'cs' ? 'Cloud · 1 kredit' : 'Cloud · 1 credit';
  return lang === 'cs' ? 'Vlastní API' : 'BYOK API';
}

export const TopBar: React.FC<TopBarProps> = ({
  lang,
  desktopEnv = 'macos',
  onToggleLang,
  resolvedTheme,
  onToggleTheme,
  session,
  sectionTitle,
  providers,
  activeProviderId,
  onSelectProvider,
  isVoiceSection = false,
  voiceTab = 'voices',
  onVoiceTab,
  voiceEngines = [],
  activeVoiceEngineId = null,
  onSelectVoiceEngine,
  activeProviderCredits = null,
  loadingCredits = false,
  onRefreshCredits,
  onOpenCommand,
  onToggleProducerAgent,
  producerAgentOpen = false,
  onOpenHelp,
  onOpenShortcuts,
  onOpenWhatsNew,
  onOpenAbout,
  onOpenSettings,
  onOpenBugReport,
  onCheckUpdate,
  inspectorOpen,
  onToggleInspector,
}) => {
  const t = STRINGS[lang];
  const cs = lang === 'cs';
  const activeProvider = providers.find((p) => p.id === activeProviderId);
  const useGnomeMenu = desktopEnv === 'gnome' || desktopEnv === 'linux_other';
  const [menuOpen, setMenuOpen] = useState(false);
  const menuWrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const onOutside = (e: MouseEvent) => {
      if (!menuWrapRef.current?.contains(e.target as Node)) setMenuOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setMenuOpen(false);
    };
    window.addEventListener('mousedown', onOutside);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onOutside);
      window.removeEventListener('keydown', onKey);
    };
  }, [menuOpen]);

  const handleDragMouseDown = (e: React.MouseEvent<HTMLElement>) => {
    if (!isTauriRuntime() || e.button !== 0) return;
    if ((e.target as HTMLElement).closest('button, select, input, a, [role="menu"]')) return;
    if (e.detail === 2) {
      void getCurrentWindow().toggleMaximize();
    } else {
      void getCurrentWindow().startDragging();
    }
  };

  return (
    <header
      className="h-12 shrink-0 bg-[#0D0F14]/90 backdrop-blur border-b border-white/[0.07] px-4 flex items-center justify-between gap-3 select-none relative z-30"
      data-tauri-drag-region
      onMouseDown={handleDragMouseDown}
    >
      {isVoiceSection && onVoiceTab ? (
        <div className="flex items-center gap-2 min-w-0">
          <div className="inline-flex p-0.5 rounded-lg bg-[#111318] border border-white/[0.08]">
            {(
              [
                ['voices', cs ? 'Hlasy (Voice Lab)' : 'Voices'],
                ['audiobooks', cs ? 'Audioknihy' : 'Audiobooks'],
                ['dubbing', cs ? 'Video Dabing' : 'Dubbing'],
              ] as const
            ).map(([tabId, label]) => (
              <button
                key={tabId}
                type="button"
                onClick={() => onVoiceTab(tabId)}
                className={`px-3 py-1 rounded-md text-[12px] font-medium transition ${
                  voiceTab === tabId
                    ? 'bg-teal-500 text-white'
                    : 'text-[#9AA3B2] hover:text-white'
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      ) : (
        <div className="flex items-center gap-2.5 min-w-0 pointer-events-none">
          <Sparkles className="w-4 h-4 text-[#FF5A36] shrink-0" />
          <h1 className="text-[13.5px] font-semibold text-white truncate">
            {session ? session.title : sectionTitle}
          </h1>
          {session?.pinned_video_duration_sec && (
            <span className="text-[11px] font-mono px-2 py-0.5 rounded-full bg-white/[0.06] text-[#9AA3B2] shrink-0">
              Video {session.pinned_video_duration_sec.toFixed(1)}s
            </span>
          )}
        </div>
      )}

      <div className="flex items-center gap-2 shrink-0">
        {/* Producer Agent Drawer Trigger */}
        {onToggleProducerAgent && (
          <button
            type="button"
            onClick={onToggleProducerAgent}
            title={cs ? 'AI Producent (Antigravity / Claude / Codex / LLM)' : 'AI Producer Agent (Antigravity / Claude / Codex / LLM)'}
            className={`flex items-center gap-1.5 px-2.5 py-1 rounded-md border text-[12px] font-medium transition ${
              producerAgentOpen
                ? 'bg-teal-500/20 border-teal-400/60 text-teal-300'
                : 'bg-[#111318] border-white/[0.08] text-[#D1D6E0] hover:text-white hover:border-teal-400/50'
            }`}
          >
            <Bot className="w-3.5 h-3.5 text-teal-400" />
            <span className="hidden md:inline">{cs ? 'AI Agent' : 'AI Agent'}</span>
          </button>
        )}

        {/* Command Palette Trigger */}
        <button
          type="button"
          onClick={onOpenCommand}
          className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#111318] border border-white/[0.08] text-[12px] text-[#9AA3B2] hover:text-white hover:border-white/[0.18] transition"
        >
          <Command className="w-3.5 h-3.5" />
          <span className="hidden sm:inline">{t.commandHint}</span>
          <kbd className="text-[10px] font-mono px-1 rounded bg-white/[0.06] text-[#9AA3B2]">
            {desktopEnv === 'macos' ? '⌘K' : 'Ctrl+K'}
          </kbd>
        </button>

        {/* Active AI Engine Selector (Context-aware: Music vs Voice TTS) */}
        {isVoiceSection && onSelectVoiceEngine ? (
          <div className="flex items-center gap-1.5 bg-[#111318] border border-teal-500/35 rounded-md px-2 py-1">
            <span className="w-2 h-2 rounded-full bg-teal-400 shrink-0" />
            <select
              value={activeVoiceEngineId ?? ''}
              onChange={(e) => onSelectVoiceEngine(e.target.value)}
              className="bg-transparent text-[12px] text-white font-medium focus:outline-none max-w-[200px]"
            >
              {voiceEngines
                .filter((e) => e.domain === 'voice_tts')
                .map((e) => (
                  <option key={e.id} value={e.id} className="bg-[#111318] text-white">
                    {e.name}
                  </option>
                ))}
            </select>
          </div>
        ) : (
        <div className="flex items-center gap-1.5 bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1">
          <select
            value={activeProviderId}
            onChange={(e) => onSelectProvider(e.target.value)}
            className="bg-transparent text-[12px] text-white font-medium focus:outline-none max-w-[190px]"
          >
            {providers.map((p) => (
              <option key={p.id} value={p.id} className="bg-[#111318] text-white">
                {p.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={() => onRefreshCredits?.()}
            disabled={!onRefreshCredits || loadingCredits}
            title={
              activeProviderCredits
                ? `${activeProviderCredits.message}${activeProviderCredits.local_take_count > 0 ? ` · ${activeProviderCredits.local_take_count} takes` : ''}`
                : cs
                  ? 'Obnovit kredity'
                  : 'Refresh credits'
            }
            className={`text-[10px] font-mono px-1.5 py-0.5 rounded whitespace-nowrap flex items-center gap-1 transition ${
              activeProviderCredits?.status === 'error'
                ? 'bg-rose-500/15 text-rose-300'
                : activeProviderCredits?.status === 'ok' && activeProviderCredits.badge_text
                  ? 'bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500/25'
                  : 'bg-[#FF5A36]/15 text-[#FF8A3D] hover:bg-[#FF5A36]/25'
            }`}
          >
            <span>
              {activeProviderCredits?.status === 'ok' && activeProviderCredits.badge_text
                ? activeProviderCredits.badge_text
                : billingBadge(activeProvider, lang)}
            </span>
            {onRefreshCredits && (
              <RefreshCw className={`w-2.5 h-2.5 ${loadingCredits ? 'animate-spin' : 'opacity-70'}`} />
            )}
          </button>
        </div>
        )}

        {/* Theme Toggle */}
        <button
          type="button"
          onClick={onToggleTheme}
          title={
            resolvedTheme === 'light'
              ? cs
                ? 'Tmavý režim'
                : 'Dark mode'
              : cs
                ? 'Světlý režim'
                : 'Light mode'
          }
          aria-label={
            resolvedTheme === 'light'
              ? cs
                ? 'Tmavý režim'
                : 'Dark mode'
              : cs
                ? 'Světlý režim'
                : 'Light mode'
          }
          className="p-1.5 rounded-md bg-[#111318] border border-white/[0.08] text-[#9AA3B2] hover:text-white transition"
        >
          {resolvedTheme === 'light' ? <Moon className="w-4 h-4" /> : <Sun className="w-4 h-4" />}
        </button>

        {/* Language Toggle */}
        <button
          type="button"
          onClick={onToggleLang}
          className="px-2 py-1 rounded-md bg-[#111318] border border-white/[0.08] text-[11px] font-mono text-[#9AA3B2] hover:text-white transition"
        >
          {lang.toUpperCase()}
        </button>

        {/* Help / GNOME Primary Menu */}
        {useGnomeMenu ? (
          <div className="relative" ref={menuWrapRef}>
            <button
              type="button"
              aria-haspopup="menu"
              aria-expanded={menuOpen}
              aria-label={cs ? 'Hlavní nabídka' : 'Main menu'}
              title={cs ? 'Hlavní nabídka' : 'Main menu'}
              onClick={() => setMenuOpen((o) => !o)}
              className="p-1.5 rounded-md bg-[#111318] border border-white/[0.08] text-[#9AA3B2] hover:text-white transition"
            >
              <Menu className="w-4 h-4" />
            </button>
            {menuOpen && (
              <div
                role="menu"
                className="absolute right-0 mt-1.5 w-60 rounded-xl bg-[#111318] border border-white/[0.14] shadow-2xl p-1.5 text-[12.5px] z-50"
              >
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenuOpen(false);
                    onCheckUpdate?.();
                  }}
                  className="w-full text-left px-3 py-1.5 rounded-md text-[#E5E7EB] hover:bg-white/[0.08]"
                >
                  {cs ? 'Zkontrolovat aktualizace…' : 'Check for Updates…'}
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenuOpen(false);
                    onOpenWhatsNew?.();
                  }}
                  className="w-full text-left px-3 py-1.5 rounded-md text-[#E5E7EB] hover:bg-white/[0.08]"
                >
                  {cs ? 'Co je nového' : 'What’s New'}
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenuOpen(false);
                    onOpenBugReport?.();
                  }}
                  className="w-full text-left px-3 py-1.5 rounded-md text-[#E5E7EB] hover:bg-white/[0.08]"
                >
                  {cs ? 'Nahlásit chybu…' : 'Report a Bug…'}
                </button>
                <div className="my-1 border-t border-white/[0.08]" />
                {/* GNOME HIG order: Preferences, Keyboard Shortcuts, Help, About */}
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenuOpen(false);
                    onOpenSettings?.();
                  }}
                  className="w-full flex items-center justify-between px-3 py-1.5 rounded-md text-[#E5E7EB] hover:bg-white/[0.08]"
                >
                  <span>{cs ? 'Předvolby' : 'Preferences'}</span>
                  <kbd className="text-[10px] font-mono text-[#687283]">Ctrl+,</kbd>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenuOpen(false);
                    onOpenShortcuts?.();
                  }}
                  className="w-full flex items-center justify-between px-3 py-1.5 rounded-md text-[#E5E7EB] hover:bg-white/[0.08]"
                >
                  <span>{cs ? 'Klávesové zkratky' : 'Keyboard Shortcuts'}</span>
                  <kbd className="text-[10px] font-mono text-[#687283]">Ctrl+?</kbd>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenuOpen(false);
                    onOpenHelp?.();
                  }}
                  className="w-full flex items-center justify-between px-3 py-1.5 rounded-md text-[#E5E7EB] hover:bg-white/[0.08]"
                >
                  <span>{cs ? 'Nápověda' : 'Help'}</span>
                  <kbd className="text-[10px] font-mono text-[#687283]">F1</kbd>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenuOpen(false);
                    onOpenAbout?.();
                  }}
                  className="w-full text-left px-3 py-1.5 rounded-md text-[#E5E7EB] hover:bg-white/[0.08]"
                >
                  {cs ? 'O aplikaci LocalioSound Studio' : 'About LocalioSound Studio'}
                </button>
              </div>
            )}
          </div>
        ) : (
          onOpenHelp && (
            <button
              type="button"
              onClick={onOpenHelp}
              title={
                cs
                  ? `Nápověda (${desktopEnv === 'macos' ? '⌘?' : 'F1'})`
                  : `Help (${desktopEnv === 'macos' ? '⌘?' : 'F1'})`
              }
              aria-label={cs ? 'Nápověda pro LocalioSound Studio' : 'LocalioSound Studio Help'}
              className="p-1.5 rounded-md bg-[#111318] border border-white/[0.08] text-[#9AA3B2] hover:text-white transition"
            >
              <HelpCircle className="w-4 h-4" />
            </button>
          )
        )}

        {/* Toggle Inspector */}
        <button
          type="button"
          onClick={onToggleInspector}
          title={cs ? 'Inspektor' : 'Inspector'}
          className="p-1.5 rounded-md bg-[#111318] border border-white/[0.08] text-[#9AA3B2] hover:text-white transition"
        >
          {inspectorOpen ? <PanelRightClose className="w-4 h-4" /> : <PanelRightOpen className="w-4 h-4" />}
        </button>
      </div>
    </header>
  );
};
