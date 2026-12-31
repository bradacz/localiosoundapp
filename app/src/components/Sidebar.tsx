import React, { useState } from 'react';
import {
  AudioWaveform,
  BookOpen,
  Check,
  Cpu,
  Film,
  FolderPlus,
  Library,
  Mic,
  Pencil,
  Search,
  Settings,
  Trash2,
  UploadCloud,
  User,
  UserCheck,
  X,
} from 'lucide-react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { isTauriRuntime } from '../lib/ipc';
import type { AccountOverview, NavSection, SessionRecord, SpeechProjectRecord } from '../types';
import { STRINGS, type Lang } from '../i18n/strings';

interface SidebarProps {
  lang: Lang;
  section: NavSection;
  onSection: (s: NavSection) => void;
  sessions: SessionRecord[];
  activeSessionId: string | null;
  onSelectSession: (id: string) => void;
  onNewSession: () => void;
  onRenameSession?: (id: string, title: string) => Promise<void>;
  onDeleteSession?: (id: string) => Promise<void>;
  speechProjects?: SpeechProjectRecord[];
  activeSpeechProjectId?: string | null;
  onSelectSpeechProject?: (proj: SpeechProjectRecord) => void;
  onNewSpeechProject?: (kind: 'audiobook' | 'video_dub') => void;
  onDeleteSpeechProject?: (id: string) => Promise<void>;
  account: AccountOverview | null;
  onQuickSignIn: () => void;
  queueCount: number;
  hasUpdate?: boolean;
}

export const Sidebar: React.FC<SidebarProps> = ({
  lang,
  section,
  onSection,
  sessions,
  activeSessionId,
  onSelectSession,
  onNewSession,
  onRenameSession,
  onDeleteSession,
  speechProjects = [],
  activeSpeechProjectId = null,
  onSelectSpeechProject,
  onNewSpeechProject,
  onDeleteSpeechProject,
  account,
  onQuickSignIn,
  queueCount,
  hasUpdate = false,
}) => {
  const t = STRINGS[lang];
  const [search, setSearch] = useState('');
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingTitle, setEditingTitle] = useState('');
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const filteredSessions = sessions.filter((s) =>
    s.title.toLowerCase().includes(search.trim().toLowerCase()),
  );

  const navItems: { id: NavSection; label: string; icon: React.ReactNode; badge?: number; tone?: 'teal' }[] = [
    { id: 'studio', label: t.studio, icon: <AudioWaveform className="w-4 h-4" /> },
    { id: 'voice', label: lang === 'cs' ? 'Hlas & Dabing' : 'Voice Studio', icon: <Mic className="w-4 h-4" />, tone: 'teal' },
    { id: 'library', label: t.library, icon: <Library className="w-4 h-4" /> },
    { id: 'providers', label: t.providers, icon: <Cpu className="w-4 h-4" /> },
    ...(queueCount > 0
      ? [
          {
            id: 'queue' as NavSection,
            label: t.queue,
            icon: <UploadCloud className="w-4 h-4" />,
            badge: queueCount,
          },
        ]
      : []),
  ];

  return (
    <aside className="w-[244px] shrink-0 bg-[#0D0F14] border-r border-white/[0.07] flex flex-col h-full">
      {/* macOS overlay traffic lights spacer (draggable) */}
      {typeof navigator !== 'undefined' && /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent) ? (
        <div
          className="h-10 shrink-0 select-none"
          data-tauri-drag-region
          onMouseDown={(e) => {
            if (!isTauriRuntime() || e.button !== 0) return;
            if (e.detail === 2) {
              void getCurrentWindow().toggleMaximize();
            } else {
              void getCurrentWindow().startDragging();
            }
          }}
        />
      ) : (
        <div className="h-2 shrink-0" />
      )}

      {/* Main Navigation */}
      <nav className="px-2.5 py-2 space-y-0.5">
        {navItems.map((item) => {
          const active = section === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSection(item.id)}
              className={`w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-[13px] font-medium transition ${
                active
                  ? item.tone === 'teal'
                    ? 'bg-teal-500/15 text-white border border-teal-400/35'
                    : 'bg-[#FF5A36]/15 text-white border border-[#FF5A36]/30'
                  : 'text-[#9AA3B2] hover:text-white hover:bg-white/[0.04] border border-transparent'
              }`}
            >
              <span className="flex items-center gap-2.5">
                <span className={active ? (item.tone === 'teal' ? 'text-teal-400' : 'text-[#FF5A36]') : 'text-[#687283]'}>
                  {item.icon}
                </span>
                {item.label}
              </span>
              {item.badge !== undefined && (
                <span className="text-[11px] font-mono px-1.5 py-0.5 rounded bg-[#FF5A36]/20 text-[#FF8A3D]">
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Contextual List: Voice Projects when in Voice, Music Sessions otherwise */}
      {section === 'voice' ? (
        <div className="mt-3 pt-3 border-t border-white/[0.06] flex-1 flex flex-col min-h-0 px-2.5">
          <div className="flex items-center justify-between px-1.5 mb-2">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
              {lang === 'cs' ? 'Hlasové projekty' : 'Voice Projects'}
            </span>
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={() => onNewSpeechProject?.('audiobook')}
                title={lang === 'cs' ? 'Nová audiokniha' : 'New Audiobook'}
                className="p-1 rounded-md text-[#9AA3B2] hover:text-teal-300 hover:bg-white/[0.06] transition"
              >
                <BookOpen className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => onNewSpeechProject?.('video_dub')}
                title={lang === 'cs' ? 'Nový video dabing' : 'New Video Dub'}
                className="p-1 rounded-md text-[#9AA3B2] hover:text-teal-300 hover:bg-white/[0.06] transition"
              >
                <Film className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          <div className="flex-1 overflow-y-auto space-y-1 pb-2">
            {speechProjects.length === 0 ? (
              <div className="px-2 py-3 text-[11.5px] text-[#687283] leading-relaxed">
                {lang === 'cs'
                  ? 'Zatím žádné audioknihy ani dabingy. Vytvořte první nahoře.'
                  : 'No audiobooks or video dubs yet. Create one using the buttons above.'}
              </div>
            ) : (
              speechProjects.map((sp) => {
                const active = activeSpeechProjectId === sp.id;
                return (
                  <div
                    key={sp.id}
                    className={`group rounded-lg transition border px-2.5 py-2 flex items-start justify-between gap-1.5 ${
                      active
                        ? 'bg-white/[0.06] border-teal-400/35 text-white'
                        : 'border-transparent text-[#9AA3B2] hover:bg-white/[0.03] hover:text-white'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => onSelectSpeechProject?.(sp)}
                      className="flex-1 min-w-0 text-left"
                    >
                      <div className="text-[12.5px] font-medium truncate flex items-center gap-1.5">
                        {sp.kind === 'video_dub' ? (
                          <Film className="w-3.5 h-3.5 text-teal-400 shrink-0" />
                        ) : (
                          <BookOpen className="w-3.5 h-3.5 text-teal-400 shrink-0" />
                        )}
                        <span className="truncate">{sp.title}</span>
                      </div>
                      <div className="text-[10.5px] font-mono text-[#687283] mt-0.5 flex items-center gap-2">
                        <span>{sp.ready_count}/{sp.segment_count}</span>
                        {sp.issue_count > 0 && <span className="text-amber-300">⚠ {sp.issue_count}</span>}
                      </div>
                    </button>
                    {onDeleteSpeechProject && (
                      <button
                        type="button"
                        onClick={() => void onDeleteSpeechProject(sp.id)}
                        className="opacity-0 group-hover:opacity-100 p-1 rounded text-[#687283] hover:text-rose-300 transition"
                        title={lang === 'cs' ? 'Smazat projekt' : 'Delete project'}
                      >
                        <Trash2 className="w-3 h-3" />
                      </button>
                    )}
                  </div>
                );
              })
            )}
          </div>
        </div>
      ) : (
      /* Sessions List */
      <div className="mt-3 pt-3 border-t border-white/[0.06] flex-1 flex flex-col min-h-0 px-2.5">
        <div className="flex items-center justify-between px-1.5 mb-2">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
            {t.sessions}
          </span>
          <button
            type="button"
            onClick={onNewSession}
            title={t.newSession}
            className="p-1 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.06] transition"
          >
            <FolderPlus className="w-3.5 h-3.5" />
          </button>
        </div>

        <div className="relative mb-2">
          <Search className="w-3.5 h-3.5 text-[#687283] absolute left-2.5 top-2" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t.searchSessions}
            className="w-full bg-[#111318] border border-white/[0.07] rounded-md pl-8 pr-2.5 py-1.5 text-[12px] text-white placeholder-[#687283] focus:outline-none focus:border-[#FF5A36]/60"
          />
        </div>

        <div className="flex-1 overflow-y-auto space-y-0.5 pb-2">
          {filteredSessions.map((s) => {
            const active = section === 'studio' && activeSessionId === s.id;
            const isEditing = editingId === s.id;
            const isConfirmingDelete = confirmDeleteId === s.id;
            return (
              <div
                key={s.id}
                className={`group rounded-lg transition border px-2.5 py-2 ${
                  active
                    ? 'bg-white/[0.06] border-white/[0.12] text-white'
                    : 'border-transparent text-[#9AA3B2] hover:bg-white/[0.03] hover:text-white'
                }`}
              >
                {isEditing ? (
                  <div className="flex items-center gap-1">
                    <input
                      autoFocus
                      value={editingTitle}
                      onChange={(e) => setEditingTitle(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' && editingTitle.trim() && onRenameSession) {
                          void onRenameSession(s.id, editingTitle.trim());
                          setEditingId(null);
                        } else if (e.key === 'Escape') {
                          setEditingId(null);
                        }
                      }}
                      className="flex-1 min-w-0 bg-[#090A0D] border border-[#FF5A36]/60 rounded px-1.5 py-0.5 text-[12px] text-white focus:outline-none"
                    />
                    <button
                      type="button"
                      title={lang === 'cs' ? 'Uložit' : 'Save'}
                      onClick={() => {
                        if (editingTitle.trim() && onRenameSession) {
                          void onRenameSession(s.id, editingTitle.trim());
                        }
                        setEditingId(null);
                      }}
                      className="p-0.5 rounded text-emerald-400 hover:bg-emerald-500/15"
                    >
                      <Check className="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      title={lang === 'cs' ? 'Zrušit' : 'Cancel'}
                      onClick={() => setEditingId(null)}
                      className="p-0.5 rounded text-[#687283] hover:text-white"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ) : (
                  <div className="flex items-start justify-between gap-1.5">
                    <button
                      type="button"
                      onClick={() => {
                        onSelectSession(s.id);
                        onSection('studio');
                      }}
                      className="flex-1 min-w-0 text-left"
                    >
                      <div className="text-[12.5px] font-medium truncate">{s.title}</div>
                      <div className="text-[10.5px] font-mono text-[#687283] mt-0.5 flex items-center gap-2">
                        <span>{s.take_count} takes</span>
                        {s.approved_count > 0 && (
                          <span className="text-emerald-400">★ {s.approved_count}</span>
                        )}
                      </div>
                    </button>
                    {(onRenameSession || onDeleteSession) && (
                      <div className={`flex items-center gap-0.5 shrink-0 ${isConfirmingDelete ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'} transition-opacity`}>
                        {isConfirmingDelete ? (
                          <>
                            <button
                              type="button"
                              title={lang === 'cs' ? 'Potvrdit smazání' : 'Confirm delete'}
                              onClick={() => {
                                setConfirmDeleteId(null);
                                if (onDeleteSession) void onDeleteSession(s.id);
                              }}
                              className="p-1 rounded text-rose-400 bg-rose-500/15 hover:bg-rose-500/25"
                            >
                              <Check className="w-3 h-3" />
                            </button>
                            <button
                              type="button"
                              title={lang === 'cs' ? 'Zrušit' : 'Cancel'}
                              onClick={() => setConfirmDeleteId(null)}
                              className="p-1 rounded text-[#9AA3B2] hover:text-white"
                            >
                              <X className="w-3 h-3" />
                            </button>
                          </>
                        ) : (
                          <>
                            {onRenameSession && (
                              <button
                                type="button"
                                title={lang === 'cs' ? 'Přejmenovat session' : 'Rename session'}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  setConfirmDeleteId(null);
                                  setEditingId(s.id);
                                  setEditingTitle(s.title);
                                }}
                                className="p-1 rounded text-[#687283] hover:text-white hover:bg-white/[0.08]"
                              >
                                <Pencil className="w-3 h-3" />
                              </button>
                            )}
                            {onDeleteSession && (
                              <button
                                type="button"
                                title={lang === 'cs' ? 'Smazat session' : 'Delete session'}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  setConfirmDeleteId(s.id);
                                }}
                                className="p-1 rounded text-[#687283] hover:text-rose-400 hover:bg-rose-500/10"
                              >
                                <Trash2 className="w-3 h-3" />
                              </button>
                            )}
                          </>
                        )}
                      </div>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>
      )}

      {/* Settings & Account Bottom Bar */}
      <div className="m-2.5 p-1.5 rounded-lg bg-[#111318] border border-white/[0.07] flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => onSection('account')}
          title={hasUpdate ? (lang === 'cs' ? `${t.account} · Nová verze dostupná` : `${t.account} · Update available`) : t.account}
          aria-label={t.account}
          className={`relative p-2 rounded-md transition shrink-0 ${
            section === 'account'
              ? 'bg-[#FF5A36]/15 text-[#FF5A36]'
              : 'text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]'
          }`}
        >
          <Settings className="w-4 h-4" />
          {hasUpdate && (
            <span
              className="absolute top-1.5 right-1.5 w-2 h-2 rounded-full bg-[#FF5A36] ring-2 ring-[#111318]"
              aria-hidden="true"
            />
          )}
        </button>

        <button
          type="button"
          onClick={() => (account ? onSection('account') : onQuickSignIn())}
          title={account ? account.user.email : t.signIn}
          className="flex-1 min-w-0 flex items-center gap-2 px-2 py-1.5 rounded-md hover:bg-white/[0.06] transition text-left"
        >
          {account ? (
            <UserCheck className="w-4 h-4 text-emerald-400 shrink-0" />
          ) : (
            <User className="w-4 h-4 text-[#FF8A3D] shrink-0" />
          )}
          <span className="text-[12.5px] font-medium text-white truncate">
            {account ? (account.user.name || account.user.email.split('@')[0]) : t.signIn}
          </span>
        </button>
      </div>
    </aside>
  );
};
