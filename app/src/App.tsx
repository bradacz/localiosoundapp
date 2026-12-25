import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Sidebar } from './components/Sidebar';
import { TopBar } from './components/TopBar';
import { TakeCard } from './components/TakeCard';
import { StyleDnaBar } from './components/StyleDnaBar';
import { ComposerBar, type ComposerPayload } from './components/ComposerBar';
import { InspectorPanel } from './components/InspectorPanel';
import { ProvidersView } from './components/ProvidersView';
import { LibraryView } from './components/LibraryView';
import { QueueView } from './components/QueueView';
import { AccountView } from './components/AccountView';
import { TransportBar } from './components/TransportBar';
import { CommandPalette, type CommandItem } from './components/CommandPalette';
import { desktopApi, isTauriRuntime, mediaUrlFromPath } from './lib/ipc';
import { audioEngine, type TransportSnapshot } from './lib/audio-engine';
import { STRINGS, type Lang } from './i18n/strings';
import type {
  AccountOverview,
  AppUpdateCheckResult,
  AppUpdateProgressEvent,
  AudioQaReport,
  CuratorQueueItem,
  LlmView,
  NavSection,
  ProviderCreditsInfo,
  ProviderView,
  SessionRecord,
  SessionStyleDna,
  SlotId,
  StorageStats,
  TakeCutRecord,
  TakeRecord,
  ThemeMode,
  UploadQueueRecord,
} from './types';

const DEFAULT_STYLE_DNA: SessionStyleDna = {
  enabled: false,
  genre: 'cinematic',
  subgenre: '',
  mood: 'warm',
  musical_key: 'A minor',
  bpm_min: 92,
  bpm_max: 118,
  instruments: [],
  negative_elements: [],
  production_notes: '',
  vocal_persona: 'instrumental',
  vocal_language: 'en',
  target_lufs: -16.0,
  anchor_take_ids: [],
  style_strength: 75,
};

function readStoredTheme(): ThemeMode {
  try {
    const val = localStorage.getItem('ls.theme');
    if (val === 'light' || val === 'dark' || val === 'system') return val;
  } catch {
    /* ignore */
  }
  return 'dark';
}

function readStoredLang(): Lang {
  try {
    const val = localStorage.getItem('ls.lang');
    if (val === 'en' || val === 'cs') return val;
  } catch {
    /* ignore */
  }
  if (typeof navigator !== 'undefined') {
    const nav = (navigator.language || '').toLowerCase();
    if (nav.startsWith('cs') || nav.startsWith('sk')) return 'cs';
  }
  return 'en';
}

export const App: React.FC = () => {
  const [lang, setLang] = useState<Lang>(readStoredLang);
  const [themeMode, setThemeMode] = useState<ThemeMode>(readStoredTheme);
  const [resolvedTheme, setResolvedTheme] = useState<'dark' | 'light'>(() =>
    typeof document !== 'undefined' && document.documentElement.dataset.theme === 'light' ? 'light' : 'dark',
  );
  const [section, setSection] = useState<NavSection>('studio');
  const [openCuratorInSettings, setOpenCuratorInSettings] = useState(false);
  const [signInTrigger, setSignInTrigger] = useState(0);
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [commandOpen, setCommandOpen] = useState(false);

  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const [allTakes, setAllTakes] = useState<TakeRecord[]>([]);
  const [selectedTakeId, setSelectedTakeId] = useState<string | null>(null);
  const [cuts, setCuts] = useState<TakeCutRecord[]>([]);
  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [activeProviderId, setActiveProviderId] = useState<string>('prov_local_acestep');
  const [llms, setLlms] = useState<LlmView[]>([]);
  const [queue, setQueue] = useState<UploadQueueRecord[]>([]);
  const [account, setAccount] = useState<AccountOverview | null>(null);
  const [curatorItems, setCuratorItems] = useState<CuratorQueueItem[]>([]);
  const [storage, setStorage] = useState<StorageStats | null>(null);
  const [updateInfo, setUpdateInfo] = useState<AppUpdateCheckResult | null>(null);
  const [updateProgress, setUpdateProgress] = useState<AppUpdateProgressEvent | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [creditsByProvider, setCreditsByProvider] = useState<Record<string, ProviderCreditsInfo>>({});
  const [loadingCreditsId, setLoadingCreditsId] = useState<string | null>(null);

  const [prompt, setPrompt] = useState('');
  const [forkTake, setForkTake] = useState<TakeRecord | null>(null);
  const [isGenerating, setIsGenerating] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [slotMap, setSlotMap] = useState<Record<SlotId, string | null>>({
    A: null,
    B: null,
    C: null,
    D: null,
  });
  const [transport, setTransport] = useState<TransportSnapshot>(audioEngine.snapshot());

  const streamEndRef = useRef<HTMLDivElement | null>(null);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 4000);
  }, []);

  const refreshCore = useCallback(async () => {
    const [sessList, provList, llmList, takesList, qList, stats] = await Promise.all([
      desktopApi.listSessions(),
      desktopApi.listProviders(),
      desktopApi.listLlms(),
      desktopApi.listTakes(),
      desktopApi.listUploadQueue(),
      desktopApi.getStorageStats(),
    ]);
    setSessions(sessList);
    setProviders(provList);
    setLlms(llmList);
    setAllTakes(takesList);
    setQueue(qList);
    setStorage(stats);

    setActiveSessionId((cur) => cur ?? sessList[0]?.id ?? null);
    setActiveProviderId((cur) =>
      provList.some((p) => p.id === cur) ? cur : (provList[0]?.id ?? 'prov_local_acestep'),
    );
  }, []);

  const refreshAccount = useCallback(async () => {
    try {
      const me = await desktopApi.accountMe();
      setAccount(me);
      if (me.user.role === 'curator' || me.user.role === 'superadmin') {
        try {
          const cq = await desktopApi.curatorListQueue();
          setCuratorItems(cq.items || []);
        } catch {
          setCuratorItems([]);
        }
      }
    } catch {
      setAccount(null);
      setCuratorItems([]);
    }
  }, []);

  const refreshProviderCredits = useCallback(async (providerId: string) => {
    if (!providerId) return;
    setLoadingCreditsId(providerId);
    try {
      const info = await desktopApi.getProviderCredits(providerId);
      setCreditsByProvider((prev) => ({ ...prev, [providerId]: info }));
    } catch {
      /* ignore silent credit fetch errors */
    } finally {
      setLoadingCreditsId((cur) => (cur === providerId ? null : cur));
    }
  }, []);

  useEffect(() => {
    if (!activeProviderId) return;
    void refreshProviderCredits(activeProviderId);
  }, [activeProviderId, account?.user.id, refreshProviderCredits]);

  useEffect(() => {
    void refreshCore();
    void refreshAccount();
    void desktopApi
      .getAppSetting('lang')
      .then((raw) => {
        if (!raw) return;
        const parsed = JSON.parse(raw);
        if (parsed === 'cs' || parsed === 'en') setLang(parsed);
      })
      .catch(() => {
        /* ignore */
      });
    return audioEngine.subscribe(setTransport);
  }, [refreshCore, refreshAccount]);

  useEffect(() => {
    try {
      localStorage.setItem('ls.lang', lang);
    } catch {
      /* ignore */
    }
    void desktopApi.setAppSetting('lang', JSON.stringify(lang)).catch(() => {
      /* ignore */
    });
  }, [lang]);

  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: light)');
    const apply = () => {
      const next: 'dark' | 'light' =
        themeMode === 'system' ? (mq.matches ? 'light' : 'dark') : themeMode;
      document.documentElement.dataset.theme = next;
      document.documentElement.classList.toggle('dark', next === 'dark');
      setResolvedTheme(next);
    };
    try {
      localStorage.setItem('ls.theme', themeMode);
    } catch {
      /* ignore */
    }
    apply();
    if (themeMode === 'system') {
      mq.addEventListener('change', apply);
      return () => mq.removeEventListener('change', apply);
    }
  }, [themeMode]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void desktopApi
      .onDesktopAuthComplete((payload) => {
        if (!active) return;
        if (payload.ok) {
          void refreshAccount();
          showToast(
            lang === 'cs' ? 'Účet LocalioSound byl připojen.' : 'LocalioSound account connected.',
          );
        } else if (payload.error) {
          showToast(payload.error);
        }
      })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [lang, refreshAccount, showToast]);

  const handleCheckUpdate = useCallback(async () => {
    setCheckingUpdate(true);
    try {
      const res = await desktopApi.checkAppUpdate();
      setUpdateInfo(res);
      if (res.available && res.version) {
        showToast(
          lang === 'cs'
            ? `Dostupná nová verze v${res.version}.`
            : `New version v${res.version} available.`,
        );
      } else {
        showToast(res.message);
      }
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e));
    } finally {
      setCheckingUpdate(false);
    }
  }, [lang, showToast]);

  const handleInstallUpdate = useCallback(async () => {
    setInstallingUpdate(true);
    setUpdateProgress({ phase: 'downloading', downloaded_bytes: 0, total_bytes: null, progress_pct: 0 });
    try {
      const version = await desktopApi.installAppUpdate();
      showToast(
        lang === 'cs'
          ? `Aktualizace v${version} nainstalována, restartuji…`
          : `Update v${version} installed, restarting…`,
      );
    } catch (e) {
      setInstallingUpdate(false);
      setUpdateProgress(null);
      showToast(e instanceof Error ? e.message : String(e));
    }
  }, [lang, showToast]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    let timer: ReturnType<typeof setTimeout> | null = null;

    void desktopApi
      .onAppUpdateProgress((ev) => {
        if (active) setUpdateProgress(ev);
      })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      });

    void desktopApi
      .getAppUpdateInfo()
      .then((info) => {
        if (!active) return;
        setUpdateInfo(info);
        if (isTauriRuntime() && info.configured) {
          timer = setTimeout(() => {
            if (!active) return;
            void desktopApi
              .checkAppUpdate()
              .then((checked) => {
                if (active) setUpdateInfo(checked);
              })
              .catch(() => {
                /* keep silent on background update check failures */
              });
          }, 3000);
        }
      })
      .catch(() => {
        /* ignore */
      });

    return () => {
      active = false;
      if (timer) clearTimeout(timer);
      if (unlisten) unlisten();
    };
  }, []);

  const activeSession = useMemo(
    () => sessions.find((s) => s.id === activeSessionId) ?? null,
    [sessions, activeSessionId],
  );

  const activeStyleDna = useMemo<SessionStyleDna>(() => {
    if (!activeSession?.style_dna_json) return DEFAULT_STYLE_DNA;
    try {
      return { ...DEFAULT_STYLE_DNA, ...JSON.parse(activeSession.style_dna_json) };
    } catch {
      return DEFAULT_STYLE_DNA;
    }
  }, [activeSession?.style_dna_json]);

  const sessionTakes = useMemo(
    () => allTakes.filter((t) => t.session_id === activeSessionId),
    [allTakes, activeSessionId],
  );

  const selectedTake = useMemo(
    () => allTakes.find((t) => t.id === selectedTakeId) ?? sessionTakes.at(-1) ?? null,
    [allTakes, selectedTakeId, sessionTakes],
  );

  useEffect(() => {
    if (!selectedTake) {
      setCuts([]);
      return;
    }
    void desktopApi.listCuts(selectedTake.id).then(setCuts).catch(() => setCuts([]));
  }, [selectedTake?.id]);

  // Global keyboard shortcuts (Antigravity / Codex style)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput = target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);

      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCommandOpen((o) => !o);
        return;
      }
      if (inInput) return;

      if (e.code === 'Space') {
        e.preventDefault();
        audioEngine.toggle();
      } else if (e.key === '1') {
        audioEngine.selectSlot('A');
      } else if (e.key === '2') {
        audioEngine.selectSlot('B');
      } else if (e.key === '3') {
        audioEngine.selectSlot('C');
      } else if (e.key === '4') {
        audioEngine.selectSlot('D');
      } else if (e.key.toLowerCase() === 'l') {
        audioEngine.toggleLoop();
      } else if (e.key.toLowerCase() === 'a' && selectedTake) {
        void desktopApi.approveTake(selectedTake.id, !selectedTake.approved).then(refreshCore);
      } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        if (!sessionTakes.length) return;
        e.preventDefault();
        const curIdx = sessionTakes.findIndex((t) => t.id === selectedTake?.id);
        const nextIdx =
          e.key === 'ArrowDown'
            ? Math.min(sessionTakes.length - 1, curIdx + 1)
            : Math.max(0, curIdx - 1);
        setSelectedTakeId(sessionTakes[nextIdx].id);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [selectedTake, sessionTakes, refreshCore]);

  const assignAndPlay = (take: TakeRecord, slot: SlotId, seekRatio?: number, autoPlay = true) => {
    const url = mediaUrlFromPath(take.file_path);
    const label = lang === 'cs' ? take.title_cs : take.title_en;
    let lufs: number | null = null;
    try {
      if (take.qa_json) lufs = (JSON.parse(take.qa_json) as AudioQaReport).estimated_lufs;
    } catch {
      lufs = null;
    }
    audioEngine.loadSlot(slot, url, label, take.duration_sec, lufs);
    setSlotMap((cur) => ({ ...cur, [slot]: take.id }));
    if (autoPlay) {
      audioEngine.selectSlot(slot);
      if (seekRatio !== undefined) {
        audioEngine.seek(seekRatio * take.duration_sec);
      }
      void audioEngine.play();
    }
  };

  const handleGenerate = async (payload: ComposerPayload) => {
    if (!activeSessionId) return;
    setIsGenerating(true);
    try {
      const slots: SlotId[] = ['A', 'B', 'C', 'D'];
      const energies = [2, 3, 4, 5];
      for (let i = 0; i < payload.variants; i++) {
        const created = await desktopApi.generateTrack({
          session_id: activeSessionId,
          parent_take_id: forkTake?.id ?? null,
          provider_id: activeProviderId,
          prompt: payload.prompt,
          lyrics: payload.lyrics,
          genre: payload.genre,
          mood: payload.mood,
          bpm: payload.bpm,
          duration_sec: payload.durationSec,
          voice: payload.voice,
          vocal_language: payload.vocalLanguage,
          voiceover_safe: payload.voiceoverSafe,
          musical_key: activeStyleDna.enabled ? activeStyleDna.musical_key : null,
          sections_prompt: payload.sectionsPrompt,
          generation_mode: payload.seamlessLoop ? 'loop' : 'generate',
          energy_level: payload.matrixMode === 'energy' ? energies[i % energies.length] : 3,
          role_hint: payload.roleHint,
          seamless_loop: payload.seamlessLoop,
          demo_fallback: payload.demoFallback,
        });
        setSelectedTakeId(created.id);
        if (payload.variants > 1 && i < slots.length) {
          assignAndPlay(created, slots[i], undefined, i === 0);
        }
      }
      setForkTake(null);
      await refreshCore();
      void refreshProviderCredits(activeProviderId);
      if (activeProvider?.kind === 'localiosound_cloud') void refreshAccount();
      window.setTimeout(() => streamEndRef.current?.scrollIntoView({ behavior: 'smooth' }), 60);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err));
    } finally {
      setIsGenerating(false);
    }
  };

  const handleGenerateMotifPack = async (
    roles: { role: string; durationSec: number; energy: number; promptNote: string }[],
  ) => {
    if (!activeSessionId) return;
    setIsGenerating(true);
    try {
      const slots: SlotId[] = ['A', 'B', 'C', 'D'];
      const caps = activeProvider?.capabilities;
      const clampDuration = (raw: number) => {
        if (caps?.duration_mode === 'fixed_list' && caps.allowed_durations_sec?.length) {
          return caps.allowed_durations_sec.reduce((prev, cur) =>
            Math.abs(cur - raw) < Math.abs(prev - raw) ? cur : prev,
          );
        }
        return Math.max(caps?.min_duration_sec ?? 5, Math.min(caps?.max_duration_sec ?? 300, raw));
      };
      const basePrompt = prompt.trim() || `${activeStyleDna.genre} ${activeStyleDna.subgenre} theme`.trim();
      for (let i = 0; i < roles.length; i++) {
        const r = roles[i];
        const safeDur = clampDuration(r.durationSec);
        const created = await desktopApi.generateTrack({
          session_id: activeSessionId,
          parent_take_id: null,
          provider_id: activeProviderId,
          title_en: `${r.role.toUpperCase()} (${safeDur}s)`,
          title_cs: `${r.role.toUpperCase()} (${safeDur}s)`,
          prompt: `${basePrompt}, ${r.promptNote}`,
          lyrics: null,
          genre: activeStyleDna.genre,
          mood: activeStyleDna.mood,
          bpm: Math.round((activeStyleDna.bpm_min + activeStyleDna.bpm_max) / 2),
          duration_sec: safeDur,
          voice: activeStyleDna.vocal_persona || 'instrumental',
          vocal_language: activeStyleDna.vocal_language || 'en',
          voiceover_safe: r.role === 'underscore',
          musical_key: activeStyleDna.musical_key,
          energy_level: r.energy,
          role_hint: r.role,
          demo_fallback: activeProvider?.kind === 'local_acestep',
        });
        setSelectedTakeId(created.id);
        if (i < slots.length) {
          assignAndPlay(created, slots[i], undefined, i === 0);
        }
      }
      await refreshCore();
      void refreshProviderCredits(activeProviderId);
      if (activeProvider?.kind === 'localiosound_cloud') void refreshAccount();
      showToast(
        lang === 'cs'
          ? `Motif Pack vygenerován (${roles.length} skladeb).`
          : `Motif Pack generated (${roles.length} tracks).`,
      );
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e));
    } finally {
      setIsGenerating(false);
    }
  };

  const commands: CommandItem[] = [
    {
      id: 'new-session',
      label: STRINGS[lang].newSession,
      hint: 'Session',
      action: () => {
        void desktopApi
          .createSession(`Session ${sessions.length + 1}`, '', activeProviderId)
          .then(async (s) => {
            await refreshCore();
            setActiveSessionId(s.id);
            setSection('studio');
          });
      },
    },
    { id: 'go-studio', label: STRINGS[lang].studio, action: () => setSection('studio') },
    { id: 'go-library', label: STRINGS[lang].library, action: () => setSection('library') },
    { id: 'go-providers', label: STRINGS[lang].providers, action: () => setSection('providers') },
    ...(account?.user.role === 'curator' || account?.user.role === 'superadmin'
      ? [
          {
            id: 'go-curator',
            label: STRINGS[lang].curator,
            action: () => {
              setOpenCuratorInSettings(true);
              setSection('account');
            },
          },
        ]
      : []),
    {
      id: 'go-account',
      label: STRINGS[lang].account,
      action: () => {
        setOpenCuratorInSettings(false);
        setSection('account');
      },
    },
    {
      id: 'toggle-theme',
      label:
        resolvedTheme === 'light'
          ? lang === 'cs'
            ? 'Přepnout na tmavý režim'
            : 'Switch to dark mode'
          : lang === 'cs'
            ? 'Přepnout na světlý režim'
            : 'Switch to light mode',
      action: () => setThemeMode(resolvedTheme === 'light' ? 'dark' : 'light'),
    },
    {
      id: 'check-updates',
      label: lang === 'cs' ? 'Zkontrolovat aktualizace' : 'Check for updates',
      hint: 'Bunny.net',
      action: () => {
        void handleCheckUpdate();
      },
    },
    { id: 'toggle-lang', label: lang === 'cs' ? 'Přepnout jazyk (EN)' : 'Switch language (CS)', action: () => setLang((l) => (l === 'cs' ? 'en' : 'cs')) },
    { id: 'toggle-play', label: 'Play / Pause', hint: 'Space', action: () => audioEngine.toggle() },
  ];

  const activeProvider = providers.find((p) => p.id === activeProviderId);

  return (
    <div className="h-screen w-screen flex bg-[#090A0D] text-white overflow-hidden">
      <Sidebar
        lang={lang}
        section={section}
        onSection={(s) => {
          if (s === 'account') setOpenCuratorInSettings(false);
          setSection(s);
        }}
        sessions={sessions}
        activeSessionId={activeSessionId}
        onSelectSession={setActiveSessionId}
        onNewSession={() => {
          void desktopApi
            .createSession(`Session ${sessions.length + 1}`, '', activeProviderId)
            .then(async (s) => {
              await refreshCore();
              setActiveSessionId(s.id);
              setSection('studio');
            });
        }}
        onRenameSession={async (id, title) => {
          await desktopApi.updateSession({ id, title });
          await refreshCore();
        }}
        onDeleteSession={async (id) => {
          await desktopApi.deleteSession(id);
          const remaining = sessions.filter((s) => s.id !== id);
          if (remaining.length > 0) {
            if (activeSessionId === id) setActiveSessionId(remaining[0].id);
            await refreshCore();
          } else {
            const fresh = await desktopApi.createSession('Session 1', '', activeProviderId);
            await refreshCore();
            setActiveSessionId(fresh.id);
          }
          setSelectedTakeId(null);
        }}
        account={account}
        hasUpdate={Boolean(updateInfo?.available)}
        onQuickSignIn={() => {
          setOpenCuratorInSettings(false);
          setSection('account');
          setSignInTrigger((n) => n + 1);
        }}
        queueCount={queue.filter((q) => q.status !== 'completed').length}
      />

      <div className="flex-1 flex flex-col min-w-0 h-full">
        <TopBar
          lang={lang}
          onToggleLang={() => setLang((l) => (l === 'cs' ? 'en' : 'cs'))}
          resolvedTheme={resolvedTheme}
          onToggleTheme={() => setThemeMode(resolvedTheme === 'light' ? 'dark' : 'light')}
          session={section === 'studio' ? activeSession : null}
          sectionTitle={STRINGS[lang][section]}
          providers={providers}
          activeProviderId={activeProviderId}
          onSelectProvider={(id) => {
            setActiveProviderId(id);
            if (activeSessionId) void desktopApi.updateSession({ id: activeSessionId, active_provider_id: id });
          }}
          activeProviderCredits={creditsByProvider[activeProviderId] ?? null}
          loadingCredits={loadingCreditsId === activeProviderId}
          onRefreshCredits={() => void refreshProviderCredits(activeProviderId)}
          onOpenCommand={() => setCommandOpen(true)}
          inspectorOpen={inspectorOpen}
          onToggleInspector={() => setInspectorOpen((o) => !o)}
        />

        <div className="flex-1 flex min-h-0">
          {section === 'studio' && (
            <>
              <main className="flex-1 flex flex-col min-w-0 bg-[#090A0D]">
                {activeSessionId && (
                  <StyleDnaBar
                    lang={lang}
                    sessionId={activeSessionId}
                    dna={activeStyleDna}
                    sessionTakes={sessionTakes}
                    busy={isGenerating}
                    onSaveDna={async (next) => {
                      await desktopApi.saveSessionStyleDna(activeSessionId, next);
                      await refreshCore();
                      showToast(lang === 'cs' ? 'Style DNA uloženo.' : 'Style DNA saved.');
                    }}
                    onUnpinAnchor={async (takeId) => {
                      await desktopApi.pinStyleAnchor(activeSessionId, takeId, false);
                      await refreshCore();
                    }}
                    onGenerateMotifPack={handleGenerateMotifPack}
                    onExportPack={async (opts) => {
                      try {
                        const res = await desktopApi.exportProjectSoundPack({
                          session_id: activeSessionId,
                          only_kept: opts.onlyKept,
                          normalize_lufs: opts.normalizeLufs,
                          voiceover_pocket: opts.voiceoverPocket,
                        });
                        showToast(
                          lang === 'cs'
                            ? `Sound Pack exportován (${res.track_count} skladeb).`
                            : `Sound Pack exported (${res.track_count} tracks).`,
                        );
                        void desktopApi.revealInFinder(res.output_dir);
                      } catch (e) {
                        showToast(e instanceof Error ? e.message : String(e));
                      }
                    }}
                  />
                )}
                <div className="flex-1 overflow-y-auto px-5 py-4 space-y-3">
                  {sessionTakes.map((take, idx) => {
                    const parentTake = take.parent_take_id
                      ? (allTakes.find((t) => t.id === take.parent_take_id) ?? null)
                      : null;
                    const assignedSlot =
                      ((['A', 'B', 'C', 'D'] as SlotId[]).find((s) => slotMap[s] === take.id) ?? null);
                    const isPlayingThis = slotMap[transport.activeSlot] === take.id;
                    const progress = isPlayingThis && transport.duration > 0
                      ? transport.currentTime / transport.duration
                      : 0;
                    const isAnchor = activeStyleDna.anchor_take_ids.includes(take.id);
                    return (
                      <TakeCard
                        key={take.id}
                        lang={lang}
                        index={idx}
                        take={take}
                        parentTake={parentTake}
                        selected={selectedTake?.id === take.id}
                        isSignedIn={Boolean(account)}
                        isAnchor={isAnchor}
                        assignedSlot={assignedSlot}
                        progress={progress}
                        onSelect={() => setSelectedTakeId(take.id)}
                        onPlay={(ratio) => assignAndPlay(take, 'A', ratio)}
                        onAssignSlot={(slot) => assignAndPlay(take, slot)}
                        onToggleAnchor={() => {
                          if (!activeSessionId) return;
                          void desktopApi
                            .pinStyleAnchor(activeSessionId, take.id, !isAnchor)
                            .then(refreshCore)
                            .then(() =>
                              showToast(
                                !isAnchor
                                  ? lang === 'cs'
                                    ? 'Připnuto jako kotva stylu projektu.'
                                    : 'Pinned as project style anchor.'
                                  : lang === 'cs'
                                    ? 'Kotva stylu odebrána.'
                                    : 'Style anchor removed.',
                              ),
                            );
                        }}
                        onFork={() => {
                          setForkTake(take);
                          setPrompt(take.prompt);
                        }}
                        onOpenCut={() => {
                          setSelectedTakeId(take.id);
                          setInspectorOpen(true);
                        }}
                        onToggleApprove={() => {
                          void desktopApi.approveTake(take.id, !take.approved).then(refreshCore);
                        }}
                      />
                    );
                  })}

                  {sessionTakes.length === 0 && (
                    <div className="h-full flex items-center justify-center text-center py-20 text-[13.5px] text-[#687283]">
                      {STRINGS[lang].noTakes}
                    </div>
                  )}
                  <div ref={streamEndRef} />
                </div>

                <ComposerBar
                  lang={lang}
                  provider={activeProvider}
                  styleDna={activeStyleDna}
                  pinnedVideoDuration={activeSession?.pinned_video_duration_sec ?? null}
                  forkLabel={forkTake ? (lang === 'cs' ? forkTake.title_cs : forkTake.title_en) : null}
                  forkSeed={forkTake}
                  onClearFork={() => setForkTake(null)}
                  prompt={prompt}
                  onPromptChange={setPrompt}
                  isGenerating={isGenerating}
                  onGenerate={(p) => void handleGenerate(p)}
                  onEnhancePrompt={async (args) => {
                    try {
                      const enhanced = await desktopApi.copilotEnhancePrompt({
                        ...args,
                        session_id: activeSessionId,
                      });
                      setPrompt(enhanced);
                    } catch (e) {
                      showToast(e instanceof Error ? e.message : String(e));
                    }
                  }}
                  onDraftLyrics={(args) =>
                    desktopApi.copilotDraftLyrics({
                      ...args,
                      session_id: activeSessionId,
                    })
                  }
                />
              </main>

              {inspectorOpen && (
                <InspectorPanel
                  lang={lang}
                  take={selectedTake}
                  cuts={cuts}
                  account={account}
                  pinnedVideoDuration={activeSession?.pinned_video_duration_sec ?? null}
                  onPinVideoDuration={(dur) => {
                    if (!activeSessionId) return;
                    void desktopApi
                      .updateSession({ id: activeSessionId, pinned_video_duration_sec: dur })
                      .then(refreshCore);
                  }}
                  onSaveMeta={async (args) => {
                    await desktopApi.updateTake(args);
                    await refreshCore();
                  }}
                  onSuggestMeta={(take) =>
                    desktopApi.copilotSuggestMetadata({
                      session_id: activeSessionId,
                      prompt: take.prompt,
                      genre: take.genre,
                      mood: take.mood,
                    })
                  }
                  onCreateCut={async (args) => {
                    await desktopApi.createSocialCut(args);
                    if (selectedTake) {
                      setCuts(await desktopApi.listCuts(selectedTake.id));
                    }
                  }}
                  onDeleteCut={async (cutId) => {
                    await desktopApi.deleteCut(cutId);
                    if (selectedTake) {
                      setCuts(await desktopApi.listCuts(selectedTake.id));
                    }
                  }}
                  onDeleteTake={async (takeId) => {
                    await desktopApi.deleteTake(takeId);
                    setSelectedTakeId(null);
                    await refreshCore();
                  }}
                  onExtractStyleDna={async (takeId) => {
                    await desktopApi.extractStyleDnaFromTake(takeId);
                    await refreshCore();
                  }}
                  onDerivedTakeCreated={async (created) => {
                    setSelectedTakeId(created.id);
                    await refreshCore();
                  }}
                  onOpenAccount={() => {
                    setOpenCuratorInSettings(false);
                    setSection('account');
                    if (!account) setSignInTrigger((n) => n + 1);
                  }}
                  onPublish={async (args) => {
                    await desktopApi.publishTrack({
                      take_id: args.take_id,
                      cut_id: args.cut_id,
                      target_visibility: args.target_visibility,
                      attestations: {
                        attest_ai_generated: args.attest_ai,
                        attest_no_third_party_copyright: args.attest_copyright,
                        attest_license_grant: args.attest_license,
                      },
                    });
                    if (selectedTake) {
                      setCuts(await desktopApi.listCuts(selectedTake.id));
                    }
                    await refreshCore();
                    await refreshAccount();
                  }}
                />
              )}
            </>
          )}

          {section === 'providers' && (
            <ProvidersView
              lang={lang}
              providers={providers}
              llms={llms}
              onSaveProvider={async (input) => {
                await desktopApi.saveProvider(input);
                await refreshCore();
              }}
              onDeleteProvider={async (id) => {
                await desktopApi.deleteProvider(id);
                setCreditsByProvider((prev) => {
                  const next = { ...prev };
                  delete next[id];
                  return next;
                });
                if (activeProviderId === id) {
                  const fallbackId =
                    providers.find((p) => p.id !== id)?.id ?? 'prov_localiosound_cloud';
                  setActiveProviderId(fallbackId);
                  if (activeSessionId) {
                    void desktopApi.updateSession({
                      id: activeSessionId,
                      active_provider_id: fallbackId,
                    });
                  }
                }
                await refreshCore();
              }}
              onDeleteProviderSecret={async (id) => {
                await desktopApi.deleteProviderSecret(id);
                await refreshCore();
              }}
              onTestProvider={(id) => desktopApi.testProvider(id)}
              creditsByProvider={creditsByProvider}
              loadingCreditsId={loadingCreditsId}
              onFetchCredits={refreshProviderCredits}
              onOpenExternalUrl={(url) => void desktopApi.openExternalUrl(url)}
              onExportBlueprint={(id) => desktopApi.exportBlueprint(id)}
              onImportBlueprint={async (json) => {
                await desktopApi.importBlueprint(json);
                await refreshCore();
              }}
              onSaveLlm={async (input) => {
                await desktopApi.saveLlm(input);
                await refreshCore();
              }}
              onDeleteLlm={async (id) => {
                await desktopApi.deleteLlm(id);
                await refreshCore();
              }}
              onTestLlm={(id) => desktopApi.testLlm(id)}
            />
          )}

          {section === 'library' && (
            <LibraryView
              lang={lang}
              allTakes={allTakes}
              onPlayTake={(take) => assignAndPlay(take, 'A')}
            />
          )}

          {section === 'queue' && (
            <QueueView
              lang={lang}
              items={queue}
              onRetry={async (id) => {
                try {
                  await desktopApi.retryUploadItem(id);
                  await refreshCore();
                  await refreshAccount();
                  showToast(lang === 'cs' ? 'Upload úspěšně zopakován.' : 'Upload retried successfully.');
                } catch (e) {
                  showToast(e instanceof Error ? e.message : String(e));
                }
              }}
            />
          )}

          {section === 'account' && (
            <AccountView
              lang={lang}
              account={account}
              storage={storage}
              themeMode={themeMode}
              onChangeTheme={setThemeMode}
              curatorItems={curatorItems}
              initialOpenCurator={openCuratorInSettings}
              autoStartSignInToken={signInTrigger}
              onRefresh={async () => {
                await refreshAccount();
                await refreshCore();
              }}
              onRefreshCurator={async () => {
                const res = await desktopApi.curatorListQueue();
                setCuratorItems(res.items || []);
              }}
              onCuratorReview={async (trackId, decision, note) => {
                await desktopApi.curatorReviewTrack(trackId, { decision, note });
                await refreshAccount();
              }}
              onCleanupStorage={async () => {
                const removed = await desktopApi.cleanupUnapprovedTakes();
                await refreshCore();
                return removed;
              }}
              updateInfo={updateInfo}
              updateProgress={updateProgress}
              checkingUpdate={checkingUpdate}
              installingUpdate={installingUpdate}
              onCheckUpdate={handleCheckUpdate}
              onInstallUpdate={handleInstallUpdate}
            />
          )}
        </div>

        <TransportBar
          snap={transport}
          onTogglePlay={() => audioEngine.toggle()}
          onSeek={(sec) => audioEngine.seek(sec)}
          onSelectSlot={(slot) => audioEngine.selectSlot(slot)}
          onToggleLoop={() => audioEngine.toggleLoop()}
          onToggleLoudnessMatch={() => audioEngine.toggleLoudnessMatch()}
        />
      </div>

      <CommandPalette lang={lang} open={commandOpen} onClose={() => setCommandOpen(false)} items={commands} />

      {toast && (
        <div className="fixed bottom-16 right-5 z-50 px-4 py-2.5 rounded-lg bg-[#171A22] border border-[#FF5A36]/40 text-[12.5px] text-white shadow-xl max-w-sm">
          {toast}
        </div>
      )}
    </div>
  );
};
