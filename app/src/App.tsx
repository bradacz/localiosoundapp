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
import { HelpPanel } from './components/HelpPanel';
import { AboutDialog, type AboutTab } from './components/AboutDialog';
import { TrashModal } from './components/TrashModal';
import { BackupModal } from './components/BackupModal';
import { VersionTreeModal } from './components/VersionTreeModal';
import { AudioEditorModal } from './components/AudioEditorModal';
import { MultitrackMixerModal } from './components/MultitrackMixerModal';
import { AiAssistModal } from './components/AiAssistModal';
import { SimilarTrackModal, type SimilarGeneratePayload } from './components/SimilarTrackModal';
import { PromptTemplatesModal } from './components/PromptTemplatesModal';
import { ModelCompareModal } from './components/ModelCompareModal';
import { VideoTimelineModal } from './components/VideoTimelineModal';
import { PrototypesModal } from './components/PrototypesModal';
import { desktopApi, isTauriRuntime, mediaUrlFromPath } from './lib/ipc';
import { WAVEFORM_STYLE_OPTIONS, type WaveformStyle } from './components/WaveformCanvas';
import {
  AudioWaveform,
  Check,
  ChevronDown,
  FlaskConical,
  GitBranch,
  GitCompare,
  SlidersHorizontal,
  Upload,
} from 'lucide-react';
import { audioEngine, type TransportSnapshot } from './lib/audio-engine';
import type { DesktopEnvKind } from './lib/actions';
import type { HelpActionId, HelpTopicId } from './help/types';
import { STRINGS, type Lang } from './i18n/strings';
import type {
  AccountOverview,
  AppIdentity,
  AppUpdateCheckResult,
  AppUpdateProgressEvent,
  AudioQaReport,
  CollectionRecord,
  CuratorQueueItem,
  GenerationJobRecord,
  LlmView,
  NavSection,
  ProviderCreditsInfo,
  ProviderView,
  PromptTemplateRecord,
  SavedFilterRecord,
  SessionRecord,
  SessionStyleDna,
  SlotId,
  StemFileOutput,
  StorageStats,
  TakeCutRecord,
  TakeRecord,
  ThemeMode,
  UpdateCheckStatus,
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
  const [helpOpen, setHelpOpen] = useState(false);
  const [helpTopicId, setHelpTopicId] = useState<HelpTopicId | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [aboutTab, setAboutTab] = useState<AboutTab>('overview');
  const [trashOpen, setTrashOpen] = useState(false);
  const [backupOpen, setBackupOpen] = useState(false);
  const [versionTreeOpen, setVersionTreeOpen] = useState(false);
  const [editorTake, setEditorTake] = useState<TakeRecord | null>(null);
  const [aiAssistTake, setAiAssistTake] = useState<TakeRecord | null>(null);
  const [similarTake, setSimilarTake] = useState<TakeRecord | null>(null);
  const [templatesOpen, setTemplatesOpen] = useState(false);
  const [compareOpen, setCompareOpen] = useState(false);
  const [videoTimelineOpen, setVideoTimelineOpen] = useState(false);
  const [labsOpen, setLabsOpen] = useState(false);
  const [mixerCtx, setMixerCtx] = useState<{ open: boolean; parentTake: TakeRecord | null; stems: StemFileOutput[] }>({
    open: false,
    parentTake: null,
    stems: [],
  });
  const [trashCount, setTrashCount] = useState(0);
  const [appIdentity, setAppIdentity] = useState<AppIdentity | null>(null);
  const [identityError, setIdentityError] = useState(false);
  const [updateStatus, setUpdateStatus] = useState<UpdateCheckStatus>('idle');
  const [lastUpdateCheckAt, setLastUpdateCheckAt] = useState<string | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [isRenderingVideo, setIsRenderingVideo] = useState(false);
  const checkingUpdateRef = useRef(false);
  const lastFocusedBeforeAboutRef = useRef<HTMLElement | null>(null);
  const lastFocusedBeforePaletteRef = useRef<HTMLElement | null>(null);
  const accountReqSeqRef = useRef(0);
  const syncInFlightRef = useRef(false);
  const lastFocusSyncRef = useRef(0);
  const accountUserIdRef = useRef<string | null>(null);
  const knownStatusesSeededRef = useRef(false);
  const notifiedKeysRef = useRef<Set<string>>(new Set());

  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const [allTakes, setAllTakes] = useState<TakeRecord[]>([]);
  const [allCuts, setAllCuts] = useState<TakeCutRecord[]>([]);
  const [selectedTakeId, setSelectedTakeId] = useState<string | null>(null);
  const [cuts, setCuts] = useState<TakeCutRecord[]>([]);
  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [activeProviderId, setActiveProviderId] = useState<string>('prov_local_acestep');
  const [llms, setLlms] = useState<LlmView[]>([]);
  const [queue, setQueue] = useState<UploadQueueRecord[]>([]);
  const [generationJobs, setGenerationJobs] = useState<GenerationJobRecord[]>([]);
  const [queuePaused, setQueuePaused] = useState(false);
  const queuePausedRef = useRef(false);
  queuePausedRef.current = queuePaused;
  const [collections, setCollections] = useState<CollectionRecord[]>([]);
  const [savedFilters, setSavedFilters] = useState<SavedFilterRecord[]>([]);
  const [revisionSeed, setRevisionSeed] = useState<{ trackId: string; label: string } | null>(null);
  const [templateSeed, setTemplateSeed] = useState<PromptTemplateRecord | null>(null);
  const [account, setAccount] = useState<AccountOverview | null>(null);
  const [verifiedTrackIds, setVerifiedTrackIds] = useState<Set<string>>(() => new Set());
  const [syncAttempted, setSyncAttempted] = useState(false);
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
  const [waveformStyle, setWaveformStyle] = useState<WaveformStyle>(() => {
    try {
      const saved = localStorage.getItem('ls.waveformStyle');
      if (saved === 'proq' || saved === 'ribbon' || saved === 'osc' || saved === 'dual' || saved === 'hairline') {
        return saved;
      }
    } catch {
      /* ignore */
    }
    return 'ribbon';
  });
  const [eqMenuOpen, setEqMenuOpen] = useState(false);
  const eqMenuRef = useRef<HTMLDivElement | null>(null);
  const [transport, setTransport] = useState<TransportSnapshot>(audioEngine.snapshot());

  useEffect(() => {
    try {
      localStorage.setItem('ls.waveformStyle', waveformStyle);
    } catch {
      /* ignore */
    }
  }, [waveformStyle]);

  useEffect(() => {
    if (!eqMenuOpen) return;
    const onOutside = (e: MouseEvent) => {
      if (!eqMenuRef.current?.contains(e.target as Node)) setEqMenuOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setEqMenuOpen(false);
    };
    window.addEventListener('mousedown', onOutside);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onOutside);
      window.removeEventListener('keydown', onKey);
    };
  }, [eqMenuOpen]);

  useEffect(() => audioEngine.subscribe(setTransport), []);

  const streamEndRef = useRef<HTMLDivElement | null>(null);
  const activeSessionIdRef = useRef<string | null>(null);
  const selectedTakeIdRef = useRef<string | null>(null);
  const promptRef = useRef<string>(prompt);
  promptRef.current = prompt;
  const langRef = useRef<Lang>(lang);
  langRef.current = lang;
  const bootstrappedRef = useRef(false);
  const langHydratedRef = useRef(false);
  const sessionDraftsRef = useRef<Record<string, { prompt: string; forkTake: TakeRecord | null }>>({});
  const prevSessionIdRef = useRef<string | null>(null);

  useEffect(() => {
    activeSessionIdRef.current = activeSessionId;
  }, [activeSessionId]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 4000);
  }, []);

  const refreshCore = useCallback(async () => {
    let trashErr: string | null = null;
    let cutsErr: string | null = null;
    const [sessList, provList, llmList, takesList, cutsList, qList, stats, trashInfo, gJobs, colList, sfList] = await Promise.all([
      desktopApi.listSessions(),
      desktopApi.listProviders(),
      desktopApi.listLlms(),
      desktopApi.listTakes(),
      desktopApi.listAllCuts().catch((e) => {
        cutsErr = e instanceof Error ? e.message : String(e);
        return null;
      }),
      desktopApi.listUploadQueue(),
      desktopApi.getStorageStats(),
      desktopApi.listTrash().catch((e) => {
        trashErr = e instanceof Error ? e.message : String(e);
        return null;
      }),
      desktopApi.listGenerationQueue(200).catch(() => []),
      desktopApi.listCollections().catch(() => []),
      desktopApi.listSavedFilters().catch(() => []),
    ]);
    setSessions(sessList);
    setProviders(provList);
    setLlms(llmList);
    setAllTakes(takesList);
    if (cutsList !== null) {
      setAllCuts(cutsList);
    } else if (cutsErr) {
      console.error('listAllCuts failed:', cutsErr);
      showToast(
        langRef.current === 'cs'
          ? `Nepodařilo se načíst výřezy: ${cutsErr}`
          : `Failed to load cuts: ${cutsErr}`,
      );
    }
    setQueue(qList);
    setStorage(stats);
    setGenerationJobs(gJobs);
    setCollections(colList);
    setSavedFilters(sfList);
    if (trashInfo) {
      setTrashCount(trashInfo.total_items);
    } else if (trashErr) {
      console.error('listTrash failed:', trashErr);
      showToast(
        langRef.current === 'cs'
          ? `Nepodařilo se načíst koš: ${trashErr}`
          : `Failed to load Trash: ${trashErr}`,
      );
    }

    setActiveSessionId((cur) => cur ?? sessList[0]?.id ?? null);
    setActiveProviderId((cur) =>
      provList.some((p) => p.id === cur) ? cur : (provList[0]?.id ?? 'prov_local_acestep'),
    );
  }, [showToast]);

  const isTrackUnverified = useCallback(
    (trackId: string | null | undefined) =>
      Boolean(trackId) && syncAttempted && !verifiedTrackIds.has(trackId!),
    [syncAttempted, verifiedTrackIds],
  );

  const handleTracksSynced = useCallback(
    async (syncedIds: string[]) => {
      setSyncAttempted(true);
      setVerifiedTrackIds(new Set(syncedIds));
      await refreshCore();
      if (selectedTakeIdRef.current) {
        const tid = selectedTakeIdRef.current;
        const nextCuts = await desktopApi.listCuts(tid).catch(() => []);
        if (selectedTakeIdRef.current === tid) setCuts(nextCuts);
      }
    },
    [refreshCore],
  );

  const handleTracksSyncFailed = useCallback(() => {
    setSyncAttempted(true);
    setVerifiedTrackIds(new Set());
  }, []);

  const runStatusSync = useCallback(
    async (userIdOverride?: string | null) => {
      const targetUserId = userIdOverride !== undefined ? userIdOverride : accountUserIdRef.current;
      if (!targetUserId || syncInFlightRef.current) return;
      syncInFlightRef.current = true;
      try {
        const report = await desktopApi.syncPublishedStatuses(targetUserId);
        // Drop stale response if account switched or signed out mid-flight
        if (accountUserIdRef.current !== targetUserId) return;
        setSyncAttempted(true);
        setVerifiedTrackIds(new Set(report.synced_track_ids));
        if (report.failed_track_ids.length > 0) {
          const curLang = langRef.current;
          const cnt = report.failed_track_ids.length;
          showToast(
            curLang === 'cs'
              ? `Nepodařilo se ověřit ${cnt} skladeb na serveru (zobrazeno jako neověřeno).`
              : `Could not verify ${cnt} track(s) on server (marked unverified).`,
          );
        }
        if (knownStatusesSeededRef.current && report.changes.length > 0) {
          for (const ch of report.changes) {
            const key = `${targetUserId}:${ch.track_id}:${ch.new_status}:${ch.visibility}`;
            if (!notifiedKeysRef.current.has(key)) {
              notifiedKeysRef.current.add(key);
              const curLang = langRef.current;
              const label =
                ch.new_status === 'approved' && ch.visibility === 'social_library'
                  ? curLang === 'cs'
                    ? `Schváleno do veřejné knihovny: ${ch.title}`
                    : `Approved to Public Library: ${ch.title}`
                  : ch.new_status === 'rejected'
                    ? curLang === 'cs'
                      ? `Zamítnuto kurátorem: ${ch.title}`
                      : `Rejected by curator: ${ch.title}`
                    : ch.new_status === 'revoked'
                      ? curLang === 'cs'
                        ? `Publikace odvolána: ${ch.title}`
                        : `Publication revoked: ${ch.title}`
                      : `${ch.title}: ${ch.new_status}`;
              showToast(label);
            }
          }
        }
        knownStatusesSeededRef.current = true;
        await refreshCore();
        if (selectedTakeIdRef.current) {
          const tid = selectedTakeIdRef.current;
          const nextCuts = await desktopApi.listCuts(tid).catch(() => []);
          if (selectedTakeIdRef.current === tid) setCuts(nextCuts);
        }
      } catch {
        if (accountUserIdRef.current === targetUserId) {
          handleTracksSyncFailed();
        }
      } finally {
        syncInFlightRef.current = false;
      }
    },
    [handleTracksSyncFailed, refreshCore, showToast],
  );

  const refreshAccount = useCallback(async () => {
    const seq = ++accountReqSeqRef.current;
    try {
      const me = await desktopApi.accountMe();
      if (accountReqSeqRef.current !== seq) return;
      const prevUserId = accountUserIdRef.current;
      accountUserIdRef.current = me.user.id;
      if (prevUserId && prevUserId !== me.user.id) {
        knownStatusesSeededRef.current = false;
        notifiedKeysRef.current.clear();
        setVerifiedTrackIds(new Set());
        setCuratorItems([]);
      }
      setAccount(me);
      await runStatusSync(me.user.id);
      if (accountReqSeqRef.current !== seq) return;
      if (me.user.role === 'curator' || me.user.role === 'superadmin') {
        try {
          const cq = await desktopApi.curatorListQueue();
          if (accountReqSeqRef.current === seq) {
            setCuratorItems(cq.items || []);
          }
        } catch {
          if (accountReqSeqRef.current === seq) setCuratorItems([]);
        }
      } else {
        setCuratorItems([]);
      }
    } catch {
      if (accountReqSeqRef.current !== seq) return;
      accountUserIdRef.current = null;
      knownStatusesSeededRef.current = false;
      setAccount(null);
      setCuratorItems([]);
      handleTracksSyncFailed();
    }
  }, [handleTracksSyncFailed, runStatusSync]);

  // Throttled focus (60s), online recovery, and 5-minute active Studio polling for pending/unverified tracks
  useEffect(() => {
    if (!account?.user.id) return;
    const onFocus = () => {
      const now = Date.now();
      if (now - lastFocusSyncRef.current < 60_000) return;
      lastFocusSyncRef.current = now;
      void runStatusSync();
    };
    const onOnline = () => {
      void runStatusSync();
    };
    window.addEventListener('focus', onFocus);
    window.addEventListener('online', onOnline);
    const interval = window.setInterval(() => {
      const hasPendingTake = allTakes.some(
        (t) =>
          t.published_track_id &&
          (t.review_status === 'pending_review' || isTrackUnverified(t.published_track_id)),
      );
      const hasPendingCut = allCuts.some(
        (c) =>
          c.published_track_id &&
          (c.review_status === 'pending_review' || isTrackUnverified(c.published_track_id)),
      );
      if (hasPendingTake || hasPendingCut) void runStatusSync();
    }, 5 * 60_000);
    return () => {
      window.removeEventListener('focus', onFocus);
      window.removeEventListener('online', onOnline);
      window.clearInterval(interval);
    };
  }, [account?.user.id, allCuts, allTakes, isTrackUnverified, runStatusSync]);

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
    if (bootstrappedRef.current) return;
    bootstrappedRef.current = true;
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
      })
      .finally(() => {
        langHydratedRef.current = true;
      });
  }, []);

  useEffect(() => {
    void desktopApi.setMenuLanguage(lang).catch(() => {
      /* ignore */
    });
    if (!langHydratedRef.current) return;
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

  const openHelp = useCallback((topic: HelpTopicId | null = null) => {
    setHelpTopicId(topic);
    setHelpOpen(true);
  }, []);

  const openCommandPalette = useCallback(() => {
    if (!commandOpen) {
      lastFocusedBeforePaletteRef.current = document.activeElement as HTMLElement | null;
    }
    setCommandOpen(true);
  }, [commandOpen]);

  const closeCommandPalette = useCallback((restoreFocus = true) => {
    setCommandOpen(false);
    if (restoreFocus) {
      const target = lastFocusedBeforePaletteRef.current;
      lastFocusedBeforePaletteRef.current = null;
      if (target && target.isConnected && target.tagName !== 'BODY') {
        window.setTimeout(() => target.focus(), 0);
      }
    }
  }, []);

  const openAbout = useCallback((tab: AboutTab = 'overview') => {
    if (!aboutOpen) {
      const candidate =
        commandOpen && lastFocusedBeforePaletteRef.current
          ? lastFocusedBeforePaletteRef.current
          : (document.activeElement as HTMLElement | null);
      lastFocusedBeforeAboutRef.current = candidate;
    }
    setAboutTab(tab);
    setAboutOpen(true);
  }, [aboutOpen, commandOpen]);

  const closeAbout = useCallback(() => {
    setAboutOpen(false);
    const target = lastFocusedBeforeAboutRef.current;
    lastFocusedBeforeAboutRef.current = null;
    if (target && target.isConnected && target.tagName !== 'BODY') {
      window.setTimeout(() => target.focus(), 0);
    }
  }, []);

  const contextualHelpTopicForSection = useCallback((): HelpTopicId => {
    switch (section) {
      case 'providers':
        return 'providers-credits';
      case 'library':
        return 'library-curator';
      case 'queue':
        return 'library-curator';
      case 'account':
        return 'account-privacy';
      case 'studio':
      default:
        return 'first-track';
    }
  }, [section]);

  const handleCheckUpdate = useCallback(async () => {
    if (checkingUpdateRef.current) return;
    if (appIdentity && !appIdentity.auto_update_supported) {
      setUpdateStatus('managed_external');
      showToast(
        lang === 'cs'
          ? 'Aktualizace jsou pro tento typ balíčku spravovány externě.'
          : 'Updates are managed externally for this package format.',
      );
      return;
    }
    checkingUpdateRef.current = true;
    setCheckingUpdate(true);
    setUpdateStatus('checking');
    setUpdateError(null);
    try {
      const res = await desktopApi.checkAppUpdate();
      setUpdateInfo(res);
      setLastUpdateCheckAt(new Date().toISOString());
      if (!res.configured) {
        setUpdateStatus('unconfigured');
      } else if (res.available && res.version) {
        setUpdateStatus('available');
        showToast(
          lang === 'cs'
            ? `Dostupná nová verze v${res.version}.`
            : `New version v${res.version} available.`,
        );
      } else {
        setUpdateStatus('up_to_date');
        showToast(res.message);
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setUpdateStatus('error');
      setUpdateError(msg);
      showToast(msg);
    } finally {
      checkingUpdateRef.current = false;
      setCheckingUpdate(false);
    }
  }, [appIdentity, lang, showToast]);

  const handleInstallUpdate = useCallback(async () => {
    if (appIdentity && !appIdentity.auto_update_supported) {
      showToast(
        lang === 'cs'
          ? 'Automatické aktualizace nejsou pro tento typ balíčku podporovány.'
          : 'In-app auto-updates are not supported for this package format.',
      );
      return;
    }
    const hasActiveUpload = queue.some((q) => q.status === 'uploading');
    if (
      isGenerating ||
      isRenderingVideo ||
      hasActiveUpload ||
      backupOpen ||
      Boolean(editorTake) ||
      mixerCtx.open ||
      videoTimelineOpen
    ) {
      showToast(
        lang === 'cs'
          ? 'Instalaci odloženo — probíhá generování, export, záloha nebo upload.'
          : 'Update deferred — generation, export, backup, or upload is currently active.',
      );
      return;
    }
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
  }, [appIdentity, backupOpen, editorTake, isGenerating, isRenderingVideo, lang, mixerCtx.open, queue, showToast, videoTimelineOpen]);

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

    void Promise.all([
      desktopApi.getAppIdentity().catch(() => null),
      desktopApi.getAppUpdateInfo().catch(() => null),
    ]).then(([id, info]) => {
      if (!active) return;
      if (id) {
        setAppIdentity(id);
        setIdentityError(false);
        if (!id.auto_update_supported) {
          setUpdateStatus('managed_external');
        }
      } else {
        setIdentityError(true);
      }

      if (info) {
        setUpdateInfo(info);
        if (!info.configured) {
          setUpdateStatus((cur) => (cur === 'managed_external' ? cur : 'unconfigured'));
        }
      }

      const canAutoCheck =
        isTauriRuntime() &&
        Boolean(info?.configured) &&
        (id ? id.auto_update_supported : false);

      if (canAutoCheck) {
        timer = setTimeout(() => {
          if (!active || checkingUpdateRef.current) return;
          checkingUpdateRef.current = true;
          setUpdateStatus('checking');
          void desktopApi
            .checkAppUpdate()
            .then((checked) => {
              if (!active) return;
              setUpdateInfo(checked);
              setLastUpdateCheckAt(new Date().toISOString());
              setUpdateStatus(checked.available ? 'available' : 'up_to_date');
            })
            .catch(() => {
              if (active) setUpdateStatus('idle');
            })
            .finally(() => {
              checkingUpdateRef.current = false;
            });
        }, 3000);
      }
    });

    return () => {
      active = false;
      if (timer) clearTimeout(timer);
      if (unlisten) unlisten();
    };
  }, []);

  // Single native menu event subscriber (never duplicates on language changes)
  const menuHandlerRef = useRef<(action: string) => void>(() => {});
  menuHandlerRef.current = (action: string) => {
    switch (action) {
      case 'open-about':
        openAbout('overview');
        break;
      case 'open-settings':
        setOpenCuratorInSettings(false);
        setSection('account');
        break;
      case 'check-updates':
        void handleCheckUpdate();
        break;
      case 'open-help':
        openHelp(contextualHelpTopicForSection());
        break;
      case 'open-shortcuts':
        openHelp('keyboard-shortcuts');
        break;
      case 'open-whats-new':
        openAbout('whats-new');
        break;
      case 'report-bug':
        openAbout('report-bug');
        break;
      case 'new-session':
        void desktopApi
          .createSession(`Session ${sessions.length + 1}`, '', activeProviderId)
          .then(async (s) => {
            await refreshCore();
            setActiveSessionId(s.id);
            setSection('studio');
          });
        break;
      default:
        break;
    }
  };

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void desktopApi
      .onStudioMenuAction((action) => {
        if (active) menuHandlerRef.current(action);
      })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  // Live GUI sync & playback control driven by built-in MCP server
  const mcpRefreshRef = useRef<() => Promise<void>>(async () => {});
  mcpRefreshRef.current = async () => {
    await refreshCore();
  };

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void desktopApi
      .onMcpChanged((payload) => {
        if (!active) return;
        if (payload.kind === 'refresh') {
          void mcpRefreshRef.current();
          if (payload.session_id) {
            setActiveSessionId((cur) => cur || payload.session_id || null);
          }
          return;
        }
        if (payload.kind === 'playback') {
          if (payload.action === 'pause') {
            audioEngine.pause();
          } else if (payload.action === 'stop') {
            audioEngine.stop();
          } else if (payload.action === 'play') {
            if (payload.take_id) {
              void desktopApi.listTakes().then((all) => {
                const found = all.find((t) => t.id === payload.take_id);
                if (!found?.file_path) {
                  void audioEngine.play();
                  return;
                }
                const slot = (['A', 'B', 'C', 'D'].includes(String(payload.slot))
                  ? String(payload.slot)
                  : 'A') as SlotId;
                const url = mediaUrlFromPath(found.file_path);
                let lufs: number | null = null;
                if (found.qa_json) {
                  try {
                    lufs = JSON.parse(found.qa_json).estimated_lufs ?? null;
                  } catch {
                    lufs = null;
                  }
                }
                audioEngine.loadSlot(
                  slot,
                  url,
                  lang === 'cs' ? found.title_cs : found.title_en,
                  found.duration_sec,
                  lufs,
                );
                audioEngine.selectSlot(slot);
                void audioEngine.play();
              });
            } else {
              void audioEngine.play();
            }
          }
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
  }, [lang]);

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
    () => sessionTakes.find((t) => t.id === selectedTakeId) ?? sessionTakes.at(-1) ?? null,
    [sessionTakes, selectedTakeId],
  );

  // P0-2: Strictly isolate selection, prompt/fork drafts, slots, and provider when switching sessions.
  useEffect(() => {
    const prevId = prevSessionIdRef.current;
    if (prevId === activeSessionId) return;
    if (prevId) {
      sessionDraftsRef.current[prevId] = { prompt, forkTake };
    }
    prevSessionIdRef.current = activeSessionId;
    setSelectedTakeId(null);
    setSimilarTake(null);
    setRevisionSeed(null);
    setTemplateSeed(null);
    audioEngine.clearAllSlots();
    setSlotMap({ A: null, B: null, C: null, D: null });
    if (activeSessionId) {
      const saved = sessionDraftsRef.current[activeSessionId];
      setPrompt(saved?.prompt ?? '');
      setForkTake(saved?.forkTake ?? null);
      const sessProv = sessions.find((s) => s.id === activeSessionId)?.active_provider_id;
      if (sessProv && providers.some((p) => p.id === sessProv)) {
        setActiveProviderId(sessProv);
      }
    } else {
      setPrompt('');
      setForkTake(null);
    }
  }, [activeSessionId, sessions, providers]);

  useEffect(() => {
    selectedTakeIdRef.current = selectedTake?.id ?? null;
  }, [selectedTake?.id]);

  useEffect(() => {
    const targetTakeId = selectedTake?.id ?? null;
    setCuts([]);
    if (!targetTakeId) {
      return;
    }
    let cancelled = false;
    void desktopApi
      .listCuts(targetTakeId)
      .then((list) => {
        if (!cancelled && selectedTakeIdRef.current === targetTakeId) {
          setCuts(list);
        }
      })
      .catch(() => {
        if (!cancelled) setCuts([]);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedTake?.id]);

  // Global keyboard shortcuts (Antigravity / Codex style) with modal isolation
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput = target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);

      if (e.key === 'Escape') {
        if (labsOpen) {
          e.preventDefault();
          setLabsOpen(false);
          return;
        }
        if (videoTimelineOpen) {
          e.preventDefault();
          setVideoTimelineOpen(false);
          return;
        }
        if (compareOpen) {
          e.preventDefault();
          setCompareOpen(false);
          return;
        }
        if (templatesOpen) {
          e.preventDefault();
          setTemplatesOpen(false);
          return;
        }
        if (aiAssistTake) {
          e.preventDefault();
          setAiAssistTake(null);
          return;
        }
        if (mixerCtx.open) {
          e.preventDefault();
          setMixerCtx((prev) => ({ ...prev, open: false }));
          return;
        }
        if (editorTake) {
          e.preventDefault();
          setEditorTake(null);
          return;
        }
        if (versionTreeOpen) {
          e.preventDefault();
          setVersionTreeOpen(false);
          return;
        }
        if (backupOpen) {
          e.preventDefault();
          setBackupOpen(false);
          return;
        }
        if (trashOpen) {
          e.preventDefault();
          setTrashOpen(false);
          return;
        }
        if (aboutOpen) {
          e.preventDefault();
          closeAbout();
          return;
        }
        if (commandOpen) {
          e.preventDefault();
          closeCommandPalette(true);
          return;
        }
        if (helpOpen) {
          e.preventDefault();
          setHelpOpen(false);
          return;
        }
      }

      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        if (commandOpen) closeCommandPalette(true);
        else openCommandPalette();
        return;
      }
      if ((e.metaKey || e.ctrlKey) && e.key === ',') {
        e.preventDefault();
        setOpenCuratorInSettings(false);
        setSection('account');
        return;
      }
      if (e.key === 'F1') {
        e.preventDefault();
        openHelp(contextualHelpTopicForSection());
        return;
      }
      if (e.ctrlKey && e.key === '?') {
        e.preventDefault();
        openHelp('keyboard-shortcuts');
        return;
      }
      if (e.metaKey && e.key === '?') {
        e.preventDefault();
        openHelp(contextualHelpTopicForSection());
        return;
      }

      // Suspend Studio single-key shortcuts while typing or while any modal dialog is open
      const anyModalOpen =
        aboutOpen ||
        commandOpen ||
        trashOpen ||
        backupOpen ||
        versionTreeOpen ||
        Boolean(editorTake) ||
        mixerCtx.open ||
        Boolean(aiAssistTake) ||
        Boolean(similarTake) ||
        templatesOpen ||
        compareOpen ||
        videoTimelineOpen ||
        labsOpen;
      if (inInput || anyModalOpen) return;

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
      } else if (
        e.key.toLowerCase() === 'a' &&
        section === 'studio' &&
        selectedTake &&
        selectedTake.session_id === activeSessionId
      ) {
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
  }, [
    aboutOpen,
    activeSessionId,
    aiAssistTake,
    backupOpen,
    closeAbout,
    commandOpen,
    compareOpen,
    contextualHelpTopicForSection,
    editorTake,
    helpOpen,
    labsOpen,
    mixerCtx.open,
    openHelp,
    refreshCore,
    section,
    selectedTake,
    sessionTakes,
    similarTake,
    templatesOpen,
    trashOpen,
    versionTreeOpen,
    videoTimelineOpen,
  ]);

  const assignAndPlay = (take: TakeRecord, slot: SlotId, seekRatio?: number, autoPlay = true) => {
    const url = mediaUrlFromPath(take.file_path);
    const label = lang === 'cs' ? take.title_cs : take.title_en;
    let lufs: number | null = null;
    try {
      if (take.qa_json) lufs = (JSON.parse(take.qa_json) as AudioQaReport).estimated_lufs;
    } catch {
      lufs = null;
    }
    const takeUrl = mediaUrlFromPath(take.file_path);
    const isSameTakeLoaded =
      slotMap[slot] === take.id || (Boolean(takeUrl) && transport.activeUrl === takeUrl);
    audioEngine.loadSlot(slot, url, label, take.duration_sec, lufs);
    setSlotMap((cur) => ({ ...cur, [slot]: take.id }));
    if (autoPlay) {
      audioEngine.selectSlot(slot);
      if (seekRatio !== undefined) {
        audioEngine.seek(seekRatio * take.duration_sec);
      } else if (!isSameTakeLoaded) {
        // Freshly loaded track starts at 0 automatically; do not pin pendingSeek=0.
      }
      void audioEngine.play();
    }
  };

  const refreshLibraryMeta = useCallback(async () => {
    const [colList, sfList] = await Promise.all([
      desktopApi.listCollections().catch(() => []),
      desktopApi.listSavedFilters().catch(() => []),
    ]);
    setCollections(colList);
    setSavedFilters(sfList);
  }, []);

  const handleRunGenerationJob = useCallback(
    async (jobId: string, confirmUnknownRetry = false) => {
      try {
        const created = await desktopApi.runGenerationJob(jobId, confirmUnknownRetry);
        setSelectedTakeId(created.id);
        showToast(lang === 'cs' ? 'Varianta vygenerována.' : 'Variant generated.');
      } catch (e) {
        showToast(e instanceof Error ? e.message : String(e));
      } finally {
        await refreshCore();
      }
    },
    [lang, refreshCore, showToast],
  );

  const handleGenerate = async (payload: ComposerPayload) => {
    if (!activeSessionId) return;
    const targetSessionId = activeSessionId;
    const targetProviderId = activeProviderId;
    let maxBatchCredits: number | null = null;
    try {
      const raw = localStorage.getItem('ls_max_batch_credits');
      if (raw && raw.trim()) {
        const n = Number(raw);
        if (Number.isFinite(n) && n >= 0) maxBatchCredits = n;
      }
    } catch {
      /* ignore */
    }
    setIsGenerating(true);
    try {
      const slots: SlotId[] = ['A', 'B', 'C', 'D'];
      const enqueued = isTauriRuntime()
        ? await desktopApi.enqueueGenerationBatch({
            session_id: targetSessionId,
            parent_take_id: forkTake?.id ?? null,
            provider_id: targetProviderId,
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
            role_hint: payload.roleHint,
            seamless_loop: payload.seamlessLoop,
            demo_fallback: payload.demoFallback,
            revision_of_track_id: revisionSeed?.trackId ?? null,
            branch_name: revisionSeed ? (lang === 'cs' ? 'Opravená verze' : 'Revised version') : null,
            variants: payload.variants,
            matrix_mode: payload.matrixMode,
            max_batch_credits: maxBatchCredits,
          })
        : [];

      if (enqueued.length > 0) {
        await refreshCore();
        for (let i = 0; i < enqueued.length; i++) {
          if (queuePausedRef.current) {
            showToast(lang === 'cs' ? 'Fronta generování pozastavena.' : 'Generation queue paused.');
            break;
          }
          // Re-check persisted queue status so cancelled jobs are never started
          const freshJobs = await desktopApi.listGenerationQueue(200).catch(() => []);
          const freshJob = freshJobs.find((j) => j.id === enqueued[i].id);
          if (freshJob?.status === 'cancelled') {
            continue;
          }
          try {
            const created = await desktopApi.runGenerationJob(enqueued[i].id, false);
            if (activeSessionIdRef.current === targetSessionId) {
              setSelectedTakeId(created.id);
              if (enqueued.length > 1 && i < slots.length) {
                assignAndPlay(created, slots[i], undefined, i === 0);
              }
            }
          } catch (jobErr) {
            const msg = jobErr instanceof Error ? jobErr.message : String(jobErr);
            if (msg.includes('JOB_CANCELLED')) {
              continue;
            }
            showToast(msg);
          }
        }
      } else {
        const energies = [2, 3, 4, 5];
        for (let i = 0; i < payload.variants; i++) {
          const created = await desktopApi.generateTrack({
            session_id: targetSessionId,
            parent_take_id: forkTake?.id ?? null,
            provider_id: targetProviderId,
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
            revision_of_track_id: revisionSeed?.trackId ?? null,
          });
          if (activeSessionIdRef.current === targetSessionId) {
            setSelectedTakeId(created.id);
            if (payload.variants > 1 && i < slots.length) {
              assignAndPlay(created, slots[i], undefined, i === 0);
            }
          }
        }
      }
      if (activeSessionIdRef.current === targetSessionId) {
        setForkTake(null);
        setRevisionSeed(null);
      }
      window.setTimeout(() => streamEndRef.current?.scrollIntoView({ behavior: 'smooth' }), 60);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err));
    } finally {
      setIsGenerating(false);
      await refreshCore();
      void refreshProviderCredits(targetProviderId);
      if (activeProvider?.kind === 'localiosound_cloud') void refreshAccount();
    }
  };

  const handleGenerateSimilar = async (payload: SimilarGeneratePayload) => {
    if (!activeSessionId) return;
    const targetSessionId = activeSessionId;
    let maxBatchCredits: number | null = null;
    try {
      const raw = localStorage.getItem('ls_max_batch_credits');
      if (raw && raw.trim()) {
        const n = Number(raw);
        if (Number.isFinite(n) && n >= 0) maxBatchCredits = n;
      }
    } catch {
      /* ignore */
    }
    setIsGenerating(true);
    try {
      if (payload.saveAsProjectDna) {
        await desktopApi.extractStyleDnaFromTake(payload.referenceTakeId);
      }
      const slots: SlotId[] = ['A', 'B', 'C', 'D'];
      const branchLabel =
        lang === 'cs'
          ? `Podobná: ${payload.referenceTitle.slice(0, 28)}`
          : `Similar: ${payload.referenceTitle.slice(0, 28)}`;

      const enqueued = isTauriRuntime()
        ? await desktopApi.enqueueGenerationBatch({
            session_id: targetSessionId,
            parent_take_id: payload.referenceTakeId,
            provider_id: payload.providerId,
            prompt: payload.prompt,
            lyrics: null,
            genre: payload.genre,
            mood: payload.mood,
            bpm: payload.bpm,
            duration_sec: payload.durationSec,
            voice: payload.voice,
            vocal_language: payload.vocalLanguage,
            voiceover_safe: payload.voiceoverSafe,
            musical_key: payload.musicalKey,
            generation_mode: payload.seamlessLoop ? 'loop' : 'generate',
            seamless_loop: payload.seamlessLoop,
            branch_name: branchLabel,
            reference_take_id: payload.referenceTakeId,
            style_strength_override: payload.styleStrength,
            allow_custom_tempo: payload.allowCustomTempo,
            variants: payload.variants,
            max_batch_credits: maxBatchCredits,
          })
        : [];

      let createdCount = 0;
      if (enqueued.length > 0) {
        await refreshCore();
        for (let i = 0; i < enqueued.length; i++) {
          if (queuePausedRef.current) {
            showToast(lang === 'cs' ? 'Fronta generování pozastavena.' : 'Generation queue paused.');
            break;
          }
          const freshJobs = await desktopApi.listGenerationQueue(200).catch(() => []);
          const freshJob = freshJobs.find((j) => j.id === enqueued[i].id);
          if (freshJob?.status === 'cancelled') continue;
          try {
            const created = await desktopApi.runGenerationJob(enqueued[i].id, false);
            createdCount += 1;
            if (activeSessionIdRef.current === targetSessionId) {
              setSelectedTakeId(created.id);
              if (i < slots.length) {
                assignAndPlay(created, slots[i], undefined, i === 0);
              }
            }
          } catch (jobErr) {
            const msg = jobErr instanceof Error ? jobErr.message : String(jobErr);
            if (!msg.includes('JOB_CANCELLED')) showToast(msg);
          }
        }
      } else {
        for (let i = 0; i < payload.variants; i++) {
          const created = await desktopApi.generateTrack({
            session_id: targetSessionId,
            parent_take_id: payload.referenceTakeId,
            provider_id: payload.providerId,
            prompt: payload.prompt,
            lyrics: null,
            genre: payload.genre,
            mood: payload.mood,
            bpm: payload.bpm,
            duration_sec: payload.durationSec,
            voice: payload.voice,
            vocal_language: payload.vocalLanguage,
            voiceover_safe: payload.voiceoverSafe,
            musical_key: payload.musicalKey,
            generation_mode: payload.seamlessLoop ? 'loop' : 'generate',
            seamless_loop: payload.seamlessLoop,
            branch_name: branchLabel,
            reference_take_id: payload.referenceTakeId,
            style_strength_override: payload.styleStrength,
            allow_custom_tempo: payload.allowCustomTempo,
          });
          createdCount += 1;
          if (activeSessionIdRef.current === targetSessionId) {
            setSelectedTakeId(created.id);
            if (i < slots.length) {
              assignAndPlay(created, slots[i], undefined, i === 0);
            }
          }
        }
      }

      if (createdCount > 0) {
        showToast(
          lang === 'cs'
            ? `Vygenerováno v podobném stylu (${payload.durationSec}s, ${payload.bpm} BPM).`
            : `Generated in similar style (${payload.durationSec}s, ${payload.bpm} BPM).`,
        );
      }
      window.setTimeout(() => streamEndRef.current?.scrollIntoView({ behavior: 'smooth' }), 60);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err));
    } finally {
      setIsGenerating(false);
      await refreshCore();
      void refreshProviderCredits(payload.providerId);
      const usedProv = providers.find((p) => p.id === payload.providerId);
      if (usedProv?.kind === 'localiosound_cloud') void refreshAccount();
    }
  };

  const handleGenerateMotifPack = async (
    roles: { role: string; durationSec: number; energy: number; promptNote: string }[],
  ) => {
    if (!activeSessionId) return;
    const targetSessionId = activeSessionId;
    const targetProviderId = activeProviderId;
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
        return Math.max(caps?.min_duration_sec ?? 5, Math.min(caps?.max_duration_sec ?? 600, raw));
      };
      const basePrompt = prompt.trim() || `${activeStyleDna.genre} ${activeStyleDna.subgenre} theme`.trim();
      for (let i = 0; i < roles.length; i++) {
        const r = roles[i];
        const safeDur = clampDuration(r.durationSec);
        const created = await desktopApi.generateTrack({
          session_id: targetSessionId,
          parent_take_id: null,
          provider_id: targetProviderId,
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
          demo_fallback: false,
        });
        if (activeSessionIdRef.current === targetSessionId) {
          setSelectedTakeId(created.id);
          if (i < slots.length) {
            assignAndPlay(created, slots[i], undefined, i === 0);
          }
        }
      }
      showToast(
        lang === 'cs'
          ? `Motif Pack vygenerován (${roles.length} skladeb).`
          : `Motif Pack generated (${roles.length} tracks).`,
      );
    } catch (e) {
      showToast(e instanceof Error ? e.message : String(e));
    } finally {
      setIsGenerating(false);
      await refreshCore();
      void refreshProviderCredits(targetProviderId);
      if (activeProvider?.kind === 'localiosound_cloud') void refreshAccount();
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
      hint: 'Update',
      keywords: ['update', 'aktualizace', 'verze', 'version', 'new'],
      action: () => {
        void handleCheckUpdate();
      },
    },
    {
      id: 'open-help',
      label: lang === 'cs' ? 'Nápověda pro LocalioSound Studio' : 'LocalioSound Studio Help',
      hint: appIdentity?.desktop_env === 'macos' ? '⌘?' : 'F1',
      keywords: ['help', 'napoveda', 'navod', 'guide', 'manual', 'podpora', 'support', 'ffmpeg'],
      action: () => openHelp(contextualHelpTopicForSection()),
    },
    {
      id: 'open-shortcuts',
      label: lang === 'cs' ? 'Klávesové zkratky' : 'Keyboard Shortcuts',
      keywords: ['shortcuts', 'zkratky', 'klavesy', 'hotkeys'],
      action: () => openHelp('keyboard-shortcuts'),
    },
    {
      id: 'open-trash',
      label: lang === 'cs' ? `Otevřít Koš (${trashCount})` : `Open Trash (${trashCount})`,
      keywords: ['trash', 'kos', 'obnovit', 'restore', 'smazane'],
      action: () => setTrashOpen(true),
    },
    {
      id: 'open-backup',
      label: lang === 'cs' ? 'Záloha a obnova projektu…' : 'Project Backup & Restore…',
      keywords: ['backup', 'zaloha', 'obnova', 'restore', 'archiv', 'tar'],
      action: () => setBackupOpen(true),
    },
    {
      id: 'verify-statuses',
      label: lang === 'cs' ? 'Ověřit stavy publikací nyní' : 'Verify publication statuses now',
      keywords: ['verify', 'sync', 'overit', 'stav', 'kurator'],
      action: () => void runStatusSync(),
    },
    {
      id: 'open-about',
      label: lang === 'cs' ? 'O aplikaci LocalioSound Studio' : 'About LocalioSound Studio',
      keywords: ['about', 'o aplikaci', 'verze', 'version', 'licence', 'license', 'info'],
      action: () => openAbout('overview'),
    },
    {
      id: 'open-whats-new',
      label: lang === 'cs' ? 'Co je nového' : 'What’s New',
      keywords: ['whats new', 'novinky', 'changelog', 'release notes', 'verze'],
      action: () => openAbout('whats-new'),
    },
    {
      id: 'open-diagnostics',
      label: lang === 'cs' ? 'Zobrazit diagnostiku' : 'Diagnostics Preview',
      keywords: ['diagnostics', 'diagnostika', 'podpora', 'support', 'bug', 'ffmpeg'],
      action: () => openAbout('diagnostics'),
    },
    {
      id: 'report-bug',
      label: lang === 'cs' ? 'Nahlásit chybu…' : 'Report a Bug…',
      keywords: ['bug', 'chyba', 'report', 'podpora', 'support', 'issue'],
      action: () => openAbout('report-bug'),
    },
    { id: 'toggle-lang', label: lang === 'cs' ? 'Přepnout jazyk (EN)' : 'Switch language (CS)', action: () => setLang((l) => (l === 'cs' ? 'en' : 'cs')) },
    { id: 'toggle-play', label: 'Play / Pause', hint: 'Space', action: () => audioEngine.toggle() },
  ];

  const desktopEnv = (appIdentity?.desktop_env as DesktopEnvKind | undefined) ?? 'macos';

  const handleHelpAction = (action: HelpActionId) => {
    switch (action) {
      case 'go-studio':
        setSection('studio');
        break;
      case 'go-library':
        setSection('library');
        break;
      case 'go-providers':
        setSection('providers');
        break;
      case 'go-queue':
        setSection('queue');
        break;
      case 'go-account':
        setOpenCuratorInSettings(false);
        setSection('account');
        break;
      case 'open-about':
        openAbout('overview');
        break;
      case 'open-diagnostics':
        openAbout('diagnostics');
        break;
      case 'open-report-bug':
        openAbout('report-bug');
        break;
      case 'check-updates':
        void handleCheckUpdate();
        break;
      case 'verify-tracks':
        void refreshAccount();
        break;
      default:
        break;
    }
  };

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
          await desktopApi.trashSession(id);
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
          showToast(lang === 'cs' ? 'Projekt přesunut do koše.' : 'Project moved to Trash.');
        }}
        account={account}
        hasUpdate={Boolean(updateInfo?.available)}
        onQuickSignIn={() => {
          setOpenCuratorInSettings(false);
          setSection('account');
          setSignInTrigger((n) => n + 1);
        }}
        queueCount={
          queue.filter((q) => q.status !== 'completed').length +
          generationJobs.filter((j) => ['queued', 'running', 'failed', 'unknown_outcome'].includes(j.status)).length
        }
      />

      <div className="flex-1 flex flex-col min-w-0 h-full">
        <TopBar
          lang={lang}
          desktopEnv={desktopEnv}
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
          onOpenCommand={openCommandPalette}
          onOpenHelp={() => {
            if (helpOpen) setHelpOpen(false);
            else openHelp(contextualHelpTopicForSection());
          }}
          onOpenShortcuts={() => openHelp('keyboard-shortcuts')}
          onOpenWhatsNew={() => openAbout('whats-new')}
          onOpenAbout={() => openAbout('overview')}
          onOpenSettings={() => {
            setOpenCuratorInSettings(false);
            setSection('account');
          }}
          onOpenBugReport={() => openAbout('report-bug')}
          onCheckUpdate={() => void handleCheckUpdate()}
          inspectorOpen={inspectorOpen}
          onToggleInspector={() => setInspectorOpen((o) => !o)}
        />

        {!isTauriRuntime() && (
          <div className="shrink-0 px-4 py-1.5 bg-amber-500/15 border-b border-amber-500/30 text-[11.5px] text-amber-200 text-center">
            {lang === 'cs'
              ? 'Prohlížečový náhled — data a akce jsou simulované a po obnovení stránky se neuloží. Pro plnou funkčnost použijte nativní desktopovou aplikaci.'
              : 'Browser preview mode — data and actions are simulated and not persisted across reloads. Use the native desktop app for real engine access.'}
          </div>
        )}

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
                  <div className="flex items-center justify-between gap-2 pb-1 flex-wrap">
                    <div className="flex items-center gap-2.5 flex-wrap">
                      <span className="text-[11px] font-mono text-[#687283]">
                        {sessionTakes.length} {lang === 'cs' ? 'verzí v projektu' : 'take(s) in project'}
                      </span>
                      <div className="relative" ref={eqMenuRef}>
                        <button
                          type="button"
                          aria-haspopup="menu"
                          aria-expanded={eqMenuOpen}
                          onClick={() => setEqMenuOpen((o) => !o)}
                          className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[11.5px] text-[#C4CBD6] hover:text-white transition"
                        >
                          <AudioWaveform className="w-3.5 h-3.5 text-[#FF8A3D]" />
                          <span>
                            EQ:{' '}
                            {WAVEFORM_STYLE_OPTIONS.find((o) => o.id === waveformStyle)?.shortLabel[lang] ?? 'Ribbon'}
                          </span>
                          <ChevronDown
                            className={`w-3 h-3 text-[#687283] transition-transform ${eqMenuOpen ? 'rotate-180' : ''}`}
                          />
                        </button>
                        {eqMenuOpen && (
                          <div
                            role="menu"
                            aria-label={lang === 'cs' ? 'Styl EQ křivky' : 'EQ waveform style'}
                            className="absolute left-0 mt-1.5 w-72 rounded-xl bg-[#111318] border border-white/[0.14] shadow-2xl p-1.5 z-40 space-y-0.5"
                          >
                            {WAVEFORM_STYLE_OPTIONS.map((opt) => {
                              const active = waveformStyle === opt.id;
                              return (
                                <button
                                  key={opt.id}
                                  type="button"
                                  role="menuitemradio"
                                  aria-checked={active}
                                  onClick={() => {
                                    setWaveformStyle(opt.id);
                                    setEqMenuOpen(false);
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
                    </div>
                    <div className="flex items-center gap-1.5 flex-wrap">
                      <button
                        type="button"
                        onClick={async () => {
                          if (!activeSessionId) return;
                          try {
                            const picked = await desktopApi.pickLocalAudio();
                            if (!picked) return;
                            const imported = await desktopApi.importLocalAudio({
                              session_id: activeSessionId,
                              file_path: picked,
                            });
                            await refreshCore();
                            setSelectedTakeId(imported.id);
                            showToast(
                              lang === 'cs'
                                ? 'Audio importováno (originál uložen beze změny).'
                                : 'Audio imported (original preserved untouched).',
                            );
                          } catch (e) {
                            const msg = e instanceof Error ? e.message : String(e);
                            showToast(msg);
                            if (msg.includes('FFMPEG_REQUIRED_FOR_CODEC')) openHelp('video-export');
                          }
                        }}
                        className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[11.5px] text-[#C4CBD6] hover:text-white transition"
                      >
                        <Upload className="w-3.5 h-3.5 text-indigo-400" />
                        {lang === 'cs' ? 'Importovat audio' : 'Import Audio'}
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          setMixerCtx({ open: true, parentTake: selectedTake, stems: [] })
                        }
                        className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[11.5px] text-[#C4CBD6] hover:text-white transition"
                      >
                        <SlidersHorizontal className="w-3.5 h-3.5 text-[#FF8A3D]" />
                        {lang === 'cs' ? 'Mixer / DAW' : 'Mixer / DAW'}
                      </button>
                      <button
                        type="button"
                        onClick={() => setCompareOpen(true)}
                        className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[11.5px] text-[#C4CBD6] hover:text-white transition"
                      >
                        <GitCompare className="w-3.5 h-3.5 text-sky-400" />
                        {lang === 'cs' ? 'Porovnat modely' : 'Compare Models'}
                      </button>
                      <button
                        type="button"
                        onClick={() => setLabsOpen(true)}
                        className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[11.5px] text-[#C4CBD6] hover:text-white transition"
                      >
                        <FlaskConical className="w-3.5 h-3.5 text-purple-400" />
                        {lang === 'cs' ? 'Labs 2.0' : 'Labs 2.0'}
                      </button>
                      {sessionTakes.length > 0 && (
                        <button
                          type="button"
                          onClick={() => setVersionTreeOpen(true)}
                          className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[11.5px] text-[#C4CBD6] hover:text-white transition"
                        >
                          <GitBranch className="w-3.5 h-3.5 text-[#FF8A3D]" />
                          {lang === 'cs' ? 'Strom verzí' : 'Version Tree'}
                        </button>
                      )}
                    </div>
                  </div>
                  {sessionTakes.map((take, idx) => {
                    const parentTake = take.parent_take_id
                      ? (allTakes.find((t) => t.id === take.parent_take_id) ?? null)
                      : null;
                    const assignedSlot =
                      ((['A', 'B', 'C', 'D'] as SlotId[]).find((s) => slotMap[s] === take.id) ?? null);
                    const takeUrl = mediaUrlFromPath(take.file_path);
                    const isLoadedThis =
                      slotMap[transport.activeSlot] === take.id ||
                      (Boolean(takeUrl) && transport.activeUrl === takeUrl);
                    const effectiveDur =
                      isLoadedThis && transport.duration > 0 ? transport.duration : take.duration_sec;
                    const progress =
                      isLoadedThis && effectiveDur > 0
                        ? Math.max(0, Math.min(1, transport.currentTime / effectiveDur))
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
                        currentAccountId={account?.user.id ?? null}
                        cloudStatusUnverified={isTrackUnverified(take.published_track_id)}
                        isAnchor={isAnchor}
                        assignedSlot={assignedSlot}
                        progress={progress}
                        currentTime={isLoadedThis ? transport.currentTime : 0}
                        totalDuration={effectiveDur}
                        waveformStyle={waveformStyle}
                        isPlaying={isLoadedThis && transport.isPlaying}
                        isLoadedActive={isLoadedThis}
                        onSelect={() => setSelectedTakeId(take.id)}
                        onPlay={(ratio) => {
                          if (ratio === undefined && isLoadedThis) {
                            void audioEngine.play();
                          } else {
                            assignAndPlay(take, assignedSlot ?? 'A', ratio, true);
                          }
                        }}
                        onSeek={(ratio) => {
                          if (isLoadedThis) {
                            audioEngine.seek(ratio * effectiveDur);
                          } else {
                            assignAndPlay(take, assignedSlot ?? 'A', ratio, true);
                          }
                        }}
                        onPause={() => audioEngine.pause()}
                        onStop={() => audioEngine.stop()}
                        onAssignSlot={(slot) => assignAndPlay(take, slot)}
                        onFork={() => {
                          setForkTake(take);
                          setPrompt(take.prompt);
                        }}
                        onGenerateSimilar={() => setSimilarTake(take)}
                        onToggleApprove={() => {
                          void desktopApi.approveTake(take.id, !take.approved).then(refreshCore);
                        }}
                        onOpenPublishHelp={() => openHelp('library-curator')}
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
                  sessionId={activeSessionId}
                  provider={activeProvider}
                  styleDna={activeStyleDna}
                  pinnedVideoDuration={activeSession?.pinned_video_duration_sec ?? null}
                  forkLabel={forkTake ? (lang === 'cs' ? forkTake.title_cs : forkTake.title_en) : null}
                  forkSeed={forkTake}
                  onClearFork={() => setForkTake(null)}
                  revisionOfTrackId={revisionSeed?.trackId ?? null}
                  revisionLabel={revisionSeed?.label ?? null}
                  onClearRevision={() => setRevisionSeed(null)}
                  templateSeed={templateSeed}
                  onClearTemplateSeed={() => setTemplateSeed(null)}
                  onOpenTemplates={() => setTemplatesOpen(true)}
                  prompt={prompt}
                  onPromptChange={setPrompt}
                  isGenerating={isGenerating}
                  onGenerate={(p) => void handleGenerate(p)}
                  onEnhancePrompt={async (args) => {
                    const targetSessionId = activeSessionIdRef.current;
                    const origPrompt = args.prompt;
                    try {
                      const enhanced = await desktopApi.copilotEnhancePrompt({
                        ...args,
                        session_id: targetSessionId,
                      });
                      if (activeSessionIdRef.current === targetSessionId && promptRef.current === origPrompt) {
                        setPrompt(enhanced);
                      } else if (
                        targetSessionId &&
                        sessionDraftsRef.current[targetSessionId]?.prompt === origPrompt
                      ) {
                        sessionDraftsRef.current[targetSessionId] = {
                          ...sessionDraftsRef.current[targetSessionId],
                          prompt: enhanced,
                        };
                      }
                    } catch (e) {
                      if (activeSessionIdRef.current === targetSessionId) {
                        showToast(e instanceof Error ? e.message : String(e));
                      }
                    }
                  }}
                  onDraftLyrics={(args) =>
                    desktopApi.copilotDraftLyrics({
                      ...args,
                      session_id: activeSessionIdRef.current,
                    })
                  }
                />
              </main>

              {inspectorOpen && (
                <InspectorPanel
                  lang={lang}
                  take={selectedTake}
                  cuts={cuts}
                  providers={providers}
                  account={account}
                  isTrackUnverified={isTrackUnverified}
                  pinnedVideoPath={activeSession?.pinned_video_path ?? null}
                  pinnedVideoDuration={activeSession?.pinned_video_duration_sec ?? null}
                  onSetPinnedVideo={(path, dur) => {
                    if (!activeSessionId) return;
                    if (path === null && dur === null) {
                      void desktopApi
                        .updateSession({ id: activeSessionId, clear_pinned_video: true })
                        .then(refreshCore);
                    } else {
                      void desktopApi
                        .updateSession({
                          id: activeSessionId,
                          pinned_video_path: path,
                          pinned_video_duration_sec: dur,
                        })
                        .then(refreshCore);
                    }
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
                    const targetTakeId = args.parent_take_id;
                    await desktopApi.createSocialCut(args);
                    if (selectedTakeIdRef.current === targetTakeId) {
                      const nextCuts = await desktopApi.listCuts(targetTakeId);
                      if (selectedTakeIdRef.current === targetTakeId) setCuts(nextCuts);
                    }
                  }}
                  onDeleteCut={async (cutId) => {
                    const targetTakeId = selectedTakeIdRef.current;
                    await desktopApi.trashCut(cutId);
                    if (targetTakeId && selectedTakeIdRef.current === targetTakeId) {
                      const nextCuts = await desktopApi.listCuts(targetTakeId);
                      if (selectedTakeIdRef.current === targetTakeId) setCuts(nextCuts);
                    }
                    await refreshCore();
                    showToast(lang === 'cs' ? 'Výřez přesunut do koše.' : 'Cut moved to Trash.');
                  }}
                  onDeleteTake={async (takeId) => {
                    await desktopApi.trashTake(takeId);
                    setSelectedTakeId(null);
                    await refreshCore();
                    showToast(lang === 'cs' ? 'Skladba přesunuta do koše.' : 'Take moved to Trash.');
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
                  onOpenHelpTopic={(topic) => openHelp(topic)}
                  onVerifyStatuses={() => runStatusSync()}
                  onVideoRenderingChange={setIsRenderingVideo}
                  onSaveAnnotations={async (args) => {
                    await desktopApi.updateTakeAnnotations(args);
                    await refreshCore();
                  }}
                  onStartRevision={(revTake) => {
                    if (!revTake.published_track_id) return;
                    setForkTake(revTake);
                    setPrompt(revTake.prompt);
                    setRevisionSeed({
                      trackId: revTake.published_track_id,
                      label: lang === 'cs' ? revTake.title_cs : revTake.title_en,
                    });
                    showToast(
                      lang === 'cs'
                        ? 'Vytváříte opravenou verzi (původní záznam zůstane beze změny).'
                        : 'Creating a revised version (original record stays untouched).',
                    );
                  }}
                  onOpenEditor={(edTake) => setEditorTake(edTake)}
                  onOpenMixer={(mxTake, mxStems) =>
                    setMixerCtx({ open: true, parentTake: mxTake, stems: mxStems })
                  }
                  onOpenAiAssist={(aiTake) => setAiAssistTake(aiTake)}
                  onOpenVideoTimeline={() => setVideoTimelineOpen(true)}
                  waveformStyle={waveformStyle}
                  onPublish={async (args) => {
                    const targetTakeId = args.take_id;
                    try {
                      const res = await desktopApi.publishTrack({
                        take_id: targetTakeId,
                        cut_id: args.cut_id,
                        target_visibility: args.target_visibility,
                        attestations: {
                          attest_ai_generated: args.attest_ai,
                          attest_no_third_party_copyright: args.attest_copyright,
                          attest_license_grant: args.attest_license,
                        },
                        expected_source_sha256: args.expected_source_sha256 ?? null,
                      });
                      setSyncAttempted(true);
                      if (res.status_verified === false) {
                        setVerifiedTrackIds((prev) => {
                          const next = new Set(prev);
                          next.delete(res.track_id);
                          return next;
                        });
                        showToast(
                          lang === 'cs'
                            ? 'Server nedostupný — zobrazen poslední známý (neověřený) stav.'
                            : 'Server unreachable — showing last known (unverified) status.',
                        );
                      } else {
                        setVerifiedTrackIds((prev) => {
                          const next = new Set(prev);
                          next.add(res.track_id);
                          return next;
                        });
                      }
                      return res;
                    } finally {
                      if (selectedTakeIdRef.current === targetTakeId) {
                        const nextCuts = await desktopApi.listCuts(targetTakeId).catch(() => []);
                        if (selectedTakeIdRef.current === targetTakeId) setCuts(nextCuts);
                      }
                      await refreshCore();
                      await refreshAccount();
                    }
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
              sessions={sessions}
              collections={collections}
              savedFilters={savedFilters}
              onRefreshLibraryMeta={refreshLibraryMeta}
              onRefreshTakes={refreshCore}
              onOpenTakeInSession={(takeId, sessId) => {
                setActiveSessionId(sessId);
                setSelectedTakeId(takeId);
                setSection('studio');
              }}
              currentAccountId={account?.user.id ?? null}
              isTrackUnverified={isTrackUnverified}
              onTracksSynced={handleTracksSynced}
              onTracksSyncFailed={handleTracksSyncFailed}
              onSyncStatuses={() => runStatusSync()}
              onPlayTake={(take) => assignAndPlay(take, 'A')}
            />
          )}

          {section === 'queue' && (
            <QueueView
              lang={lang}
              items={queue}
              generationJobs={generationJobs}
              queuePaused={queuePaused}
              onToggleQueuePaused={() => setQueuePaused((p) => !p)}
              onRunGenerationJob={handleRunGenerationJob}
              onCancelGenerationJob={async (jobId) => {
                await desktopApi.cancelGenerationJob(jobId);
                await refreshCore();
              }}
              onClearFinishedGenerationJobs={async () => {
                await desktopApi.clearFinishedGenerationJobs();
                await refreshCore();
              }}
              takes={allTakes}
              cuts={allCuts}
              sessions={sessions}
              currentAccountId={account?.user.id ?? null}
              isTrackUnverified={isTrackUnverified}
              onOpenTake={(takeId, sessId) => {
                if (sessId) setActiveSessionId(sessId);
                setSelectedTakeId(takeId);
                setSection('studio');
              }}
              onVerifyStatuses={() => runStatusSync()}
              onRetry={async (id) => {
                try {
                  await desktopApi.retryUploadItem(id);
                  showToast(lang === 'cs' ? 'Upload úspěšně zopakován.' : 'Upload retried successfully.');
                } catch (e) {
                  showToast(e instanceof Error ? e.message : String(e));
                } finally {
                  await refreshCore();
                  await refreshAccount();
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
              onTracksSynced={handleTracksSynced}
              onTracksSyncFailed={handleTracksSyncFailed}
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
              appIdentity={appIdentity}
              identityError={identityError}
              updateInfo={updateInfo}
              updateStatus={updateStatus}
              lastUpdateCheckAt={lastUpdateCheckAt}
              updateError={updateError}
              updateProgress={updateProgress}
              checkingUpdate={checkingUpdate}
              installingUpdate={installingUpdate}
              onCheckUpdate={handleCheckUpdate}
              onInstallUpdate={handleInstallUpdate}
              onOpenAbout={(tab) => openAbout(tab ?? 'overview')}
              onOpenHelp={() => openHelp(contextualHelpTopicForSection())}
              onOpenTrash={() => setTrashOpen(true)}
              onOpenBackup={() => setBackupOpen(true)}
              onVerifyStatuses={() => runStatusSync()}
              trashCount={trashCount}
            />
          )}

          <HelpPanel
            lang={lang}
            open={helpOpen}
            topicId={helpTopicId}
            desktopEnv={desktopEnv}
            onSelectTopic={setHelpTopicId}
            onClose={() => setHelpOpen(false)}
            onAction={handleHelpAction}
            onOpenAboutTab={(tab) => openAbout(tab)}
          />
        </div>

        <TransportBar
          lang={lang}
          snap={transport}
          onTogglePlay={() => audioEngine.toggle()}
          onPlay={() => void audioEngine.play()}
          onPause={() => audioEngine.pause()}
          onStop={() => audioEngine.stop()}
          onSeek={(sec) => audioEngine.seek(sec)}
          onSelectSlot={(slot) => audioEngine.selectSlot(slot)}
          onToggleLoop={() => audioEngine.toggleLoop()}
          onToggleLoudnessMatch={() => audioEngine.toggleLoudnessMatch()}
        />
      </div>

      <CommandPalette lang={lang} open={commandOpen} onClose={closeCommandPalette} items={commands} />

      <AboutDialog
        lang={lang}
        open={aboutOpen}
        tab={aboutTab}
        onChangeTab={setAboutTab}
        onClose={closeAbout}
        appIdentity={appIdentity}
        identityError={identityError}
        updateInfo={updateInfo}
        updateStatus={updateStatus}
        lastUpdateCheckAt={lastUpdateCheckAt}
        updateError={updateError}
        checkingUpdate={checkingUpdate}
        onCheckUpdate={handleCheckUpdate}
        onInstallUpdate={handleInstallUpdate}
        installingUpdate={installingUpdate}
        onOpenExternal={(url) => void desktopApi.openExternalUrl(url)}
        onOpenHelp={() => {
          closeAbout();
          openHelp(contextualHelpTopicForSection());
        }}
      />

      <TrashModal
        lang={lang}
        open={trashOpen}
        onClose={() => setTrashOpen(false)}
        onChanged={async () => {
          await refreshCore();
        }}
      />

      <BackupModal
        lang={lang}
        open={backupOpen}
        session={activeSession}
        onClose={() => setBackupOpen(false)}
        onRestored={async (restored) => {
          await refreshCore();
          setActiveSessionId(restored.id);
          setSection('studio');
          showToast(
            lang === 'cs'
              ? `Projekt „${restored.title}“ obnoven ze zálohy.`
              : `Project "${restored.title}" restored from backup.`,
          );
        }}
      />

      <VersionTreeModal
        open={versionTreeOpen}
        lang={lang}
        sessionTitle={activeSession?.title ?? ''}
        takes={sessionTakes}
        cuts={cuts}
        selectedTakeId={selectedTake?.id ?? null}
        currentAccountId={account?.user.id ?? null}
        isTrackUnverified={isTrackUnverified}
        onClose={() => setVersionTreeOpen(false)}
        onSelectTake={(take) => setSelectedTakeId(take.id)}
        onForkTake={(take) => {
          setForkTake(take);
          setPrompt(take.prompt);
        }}
        onSaveAnnotations={async (args) => {
          await desktopApi.updateTakeAnnotations(args);
          await refreshCore();
        }}
      />

      <AudioEditorModal
        open={Boolean(editorTake)}
        lang={lang}
        take={editorTake}
        onClose={() => setEditorTake(null)}
        onRenderedTake={async (created) => {
          setSelectedTakeId(created.id);
          await refreshCore();
        }}
      />

      <MultitrackMixerModal
        open={mixerCtx.open}
        lang={lang}
        sessionId={activeSessionId ?? ''}
        sessionTitle={activeSession?.title ?? ''}
        parentTake={mixerCtx.parentTake}
        initialStems={mixerCtx.stems}
        sessionTakes={sessionTakes}
        onClose={() => setMixerCtx((prev) => ({ ...prev, open: false }))}
        onRenderedTake={async (created) => {
          setSelectedTakeId(created.id);
          await refreshCore();
        }}
      />

      <AiAssistModal
        open={Boolean(aiAssistTake)}
        lang={lang}
        take={aiAssistTake}
        onClose={() => setAiAssistTake(null)}
        onCutSaved={async (takeId) => {
          if (selectedTakeIdRef.current === takeId) {
            const nextCuts = await desktopApi.listCuts(takeId);
            if (selectedTakeIdRef.current === takeId) setCuts(nextCuts);
          }
          await refreshCore();
        }}
        onDerivedTakeCreated={async (created) => {
          setSelectedTakeId(created.id);
          await refreshCore();
        }}
      />

      <SimilarTrackModal
        open={Boolean(similarTake)}
        lang={lang}
        sessionId={activeSessionId ?? ''}
        take={similarTake}
        providers={providers}
        defaultProviderId={activeProviderId}
        onClose={() => setSimilarTake(null)}
        onGenerate={handleGenerateSimilar}
      />

      <PromptTemplatesModal
        open={templatesOpen}
        lang={lang}
        onClose={() => setTemplatesOpen(false)}
        onApplyTemplate={(tpl) => {
          setPrompt(tpl.prompt);
          setTemplateSeed(tpl);
          showToast(
            lang === 'cs'
              ? `Šablona „${tpl.name}“ použita.`
              : `Template "${tpl.name}" applied.`,
          );
        }}
      />

      <ModelCompareModal
        open={compareOpen}
        lang={lang}
        sessionId={activeSessionId}
        providers={providers.filter((p) => p.enabled)}
        onClose={() => setCompareOpen(false)}
        onRefresh={refreshCore}
      />

      <VideoTimelineModal
        open={videoTimelineOpen}
        lang={lang}
        sessionId={activeSessionId ?? ''}
        videoPath={activeSession?.pinned_video_path ?? null}
        videoDurationSec={activeSession?.pinned_video_duration_sec ?? 30}
        sessionTakes={sessionTakes}
        onClose={() => setVideoTimelineOpen(false)}
        onOpenHelp={() => openHelp('video-export')}
      />

      <PrototypesModal
        open={labsOpen}
        lang={lang}
        sessionId={activeSessionId}
        sessionTakes={sessionTakes}
        onClose={() => setLabsOpen(false)}
      />

      {toast && (
        <div className="fixed bottom-16 right-5 z-50 px-4 py-2.5 rounded-lg bg-[#171A22] border border-[#FF5A36]/40 text-[12.5px] text-white shadow-xl max-w-sm">
          {toast}
        </div>
      )}
    </div>
  );
};
