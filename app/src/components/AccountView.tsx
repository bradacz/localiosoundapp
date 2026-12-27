import React, { useEffect, useRef, useState } from 'react';
import { ChevronDown, Download, HardDrive, Laptop, LogOut, Monitor, Moon, RefreshCw, Settings, ShieldCheck, Sun, Trash2 } from 'lucide-react';
import type {
  AccountOverview,
  AppIdentity,
  AppUpdateCheckResult,
  AppUpdateProgressEvent,
  CuratorQueueItem,
  DesktopDeviceInfo,
  MyDesktopTrack,
  PkceStartInfo,
  StorageStats,
  ThemeMode,
  UpdateCheckStatus,
} from '../types';
import { desktopApi } from '../lib/ipc';
import { formatIdentityVersionLabel, type AboutTab } from './AboutDialog';
import { CuratorView } from './CuratorView';
import { McpSettingsCard } from './McpSettingsCard';
import type { Lang } from '../i18n/strings';

interface AccountViewProps {
  lang: Lang;
  account: AccountOverview | null;
  storage: StorageStats | null;
  themeMode: ThemeMode;
  onChangeTheme: (mode: ThemeMode) => void;
  curatorItems: CuratorQueueItem[];
  initialOpenCurator?: boolean;
  autoStartSignInToken?: number;
  onRefresh: () => Promise<void>;
  onTracksSynced?: (syncedIds: string[]) => Promise<void>;
  onTracksSyncFailed?: () => void;
  onRefreshCurator: () => Promise<void>;
  onCuratorReview: (trackId: string, decision: 'approve' | 'reject', note?: string) => Promise<void>;
  onCleanupStorage: () => Promise<number>;
  appIdentity?: AppIdentity | null;
  identityError?: boolean;
  updateInfo?: AppUpdateCheckResult | null;
  updateStatus?: UpdateCheckStatus;
  lastUpdateCheckAt?: string | null;
  updateError?: string | null;
  updateProgress?: AppUpdateProgressEvent | null;
  checkingUpdate?: boolean;
  installingUpdate?: boolean;
  onCheckUpdate?: () => Promise<void>;
  onInstallUpdate?: () => Promise<void>;
  onOpenAbout?: (tab?: AboutTab) => void;
  onOpenHelp?: () => void;
  onOpenTrash?: () => void;
  onOpenBackup?: () => void;
  onVerifyStatuses?: () => Promise<void>;
  trashCount?: number;
}

function fmtMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const AccountView: React.FC<AccountViewProps> = ({
  lang,
  account,
  storage,
  themeMode,
  onChangeTheme,
  curatorItems,
  initialOpenCurator = false,
  autoStartSignInToken = 0,
  onRefresh,
  onTracksSynced,
  onTracksSyncFailed,
  onRefreshCurator,
  onCuratorReview,
  onCleanupStorage,
  appIdentity = null,
  identityError = false,
  updateInfo = null,
  updateStatus = 'idle',
  lastUpdateCheckAt = null,
  updateError = null,
  updateProgress = null,
  checkingUpdate = false,
  installingUpdate = false,
  onCheckUpdate,
  onInstallUpdate,
  onOpenAbout,
  onOpenHelp,
  onOpenTrash,
  onOpenBackup,
  onVerifyStatuses,
  trashCount = 0,
}) => {
  const [pkce, setPkce] = useState<PkceStartInfo | null>(null);
  const [authCode, setAuthCode] = useState('');
  const [cloudUrl, setCloudUrl] = useState<string>('https://localiosound.com');
  const [devices, setDevices] = useState<DesktopDeviceInfo[]>([]);
  const [myTracks, setMyTracks] = useState<MyDesktopTrack[]>([]);
  const [myTracksCursor, setMyTracksCursor] = useState<string | null>(null);
  const [myTracksHasMore, setMyTracksHasMore] = useState(false);
  const [myTracksFilter, setMyTracksFilter] = useState<'all' | 'pending_review' | 'approved' | 'rejected' | 'private'>('all');
  const [loadingMoreTracks, setLoadingMoreTracks] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [confirmCleanup, setConfirmCleanup] = useState(false);
  const lastAutoTokenRef = useRef(0);

  useEffect(() => {
    void desktopApi.getCloudUrl().then(setCloudUrl).catch(() => {});
  }, []);

  useEffect(() => {
    if (autoStartSignInToken <= 0 || autoStartSignInToken === lastAutoTokenRef.current) return;
    if (account || pkce) return;
    lastAutoTokenRef.current = autoStartSignInToken;
    void desktopApi
      .authBeginPkce(lang)
      .then((info) => {
        setPkce(info);
        setMsg(null);
      })
      .catch((e) => {
        setMsg(e instanceof Error ? e.message : String(e));
      });
  }, [autoStartSignInToken, account, pkce, lang]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void desktopApi
      .onDesktopAuthComplete((payload) => {
        if (!active) return;
        if (payload.ok) {
          setPkce(null);
          setAuthCode('');
          void onRefresh();
          setMsg(lang === 'cs' ? 'Účet úspěšně připojen!' : 'Account connected!');
        } else {
          setMsg(
            payload.error ||
              (lang === 'cs'
                ? 'Přihlášení přes prohlížeč selhalo. Zkuste to znovu nebo vložte kód ručně.'
                : 'Browser sign-in failed. Retry or paste the code manually.'),
          );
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
  }, [lang, onRefresh]);

  useEffect(() => {
    if (!pkce?.loopback_active) return;
    const onFocus = () => {
      void onRefresh();
    };
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, [pkce?.loopback_active, onRefresh]);

  const loadMyTracksPage = async (cursor?: string | null) => {
    if (!account) {
      setMyTracks([]);
      setMyTracksCursor(null);
      setMyTracksHasMore(false);
      return;
    }
    if (cursor) setLoadingMoreTracks(true);
    try {
      const page = await desktopApi.fetchMyDesktopTracksPage({ limit: 25, cursor: cursor ?? undefined });
      const incoming = page.items || [];
      setMyTracks((prev) => {
        if (!cursor) return incoming;
        const seen = new Set(prev.map((x) => x.id));
        return [...prev, ...incoming.filter((x) => !seen.has(x.id))];
      });
      setMyTracksCursor(page.next_cursor ?? null);
      setMyTracksHasMore(Boolean(page.has_more && page.next_cursor));
    } catch {
      onTracksSyncFailed?.();
      setMsg(
        lang === 'cs'
          ? 'Nepodařilo se načíst historii skladeb ze serveru. Zobrazují se poslední známé údaje.'
          : 'Could not load track history from the server. Showing last known data.',
      );
    } finally {
      setLoadingMoreTracks(false);
    }
  };

  const loadAccountExtras = async () => {
    if (!account) {
      setDevices([]);
      setMyTracks([]);
      setMyTracksCursor(null);
      setMyTracksHasMore(false);
      return;
    }
    const [devRes] = await Promise.all([
      desktopApi.listDesktopDevices().catch(() => ({ devices: [] })),
      loadMyTracksPage(null),
      onVerifyStatuses
        ? onVerifyStatuses()
        : (async () => {
            try {
              const tracksRes = await desktopApi.fetchMyDesktopTracks();
              await onTracksSynced?.(tracksRes.synced_track_ids ?? (tracksRes.items || []).map((i) => i.id));
            } catch {
              onTracksSyncFailed?.();
              setMsg(
                lang === 'cs'
                  ? 'Nepodařilo se ověřit aktuální stav skladeb na serveru. Zobrazují se poslední známé údaje.'
                  : 'Could not verify track status with the server. Showing last known data.',
              );
            }
          })(),
    ]);
    setDevices(devRes.devices || []);
  };

  useEffect(() => {
    void loadAccountExtras();
  }, [account?.user.id]);

  const isCurator = account?.user.role === 'curator' || account?.user.role === 'superadmin';

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-6 max-w-4xl">
      <h1 className="text-[22px] font-bold text-white font-display flex items-center gap-2">
        <Settings className="w-5 h-5 text-[#FF5A36]" />
        {lang === 'cs' ? 'Nastavení & Účet' : 'Settings & Account'}
      </h1>

      {msg && (
        <div className="px-3.5 py-2 rounded-lg bg-[#FF5A36]/12 border border-[#FF5A36]/30 text-[12.5px] text-[#FF8A3D]">
          {msg}
        </div>
      )}

      {account ? (
        <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-4">
          <div className="flex items-start justify-between">
            <div>
              <div className="text-[16px] font-semibold text-white">{account.user.email}</div>
              <div className="text-[12px] font-mono text-[#9AA3B2] mt-0.5">
                {account.plan.name} · {account.creditsBalance} {lang === 'cs' ? 'kreditů' : 'credits'} · role: {account.user.role}
                {account.user.mfaVerified ? ' · MFA ✓' : ''}
              </div>
            </div>
            <button
              type="button"
              onClick={async () => {
                await desktopApi.authLogout();
                await onRefresh();
              }}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.1] text-[12px] text-[#C4CBD6]"
            >
              <LogOut className="w-3.5 h-3.5" /> {lang === 'cs' ? 'Odhlásit' : 'Sign out'}
            </button>
          </div>

          <div className="text-[12px] font-mono text-[#9AA3B2]">
            {lang === 'cs' ? 'Soukromé cloud úložiště: ' : 'Private cloud storage: '}
            {account.privateStorage.trackCount} / {account.privateStorage.maxTracks}{' '}
            {lang === 'cs' ? 'skladeb' : 'tracks'} · {fmtMb(account.privateStorage.usedBytes)} /{' '}
            {fmtMb(account.privateStorage.maxBytes)}
          </div>

          {/* Connected Devices */}
          <div className="pt-3 border-t border-white/[0.07] space-y-2">
            <h3 className="text-[12px] font-semibold text-white flex items-center gap-1.5">
              <Laptop className="w-3.5 h-3.5 text-[#FF8A3D]" />
              {lang === 'cs' ? 'Připojená desktopová zařízení' : 'Connected desktop devices'}
            </h3>
            <div className="space-y-1.5">
              {devices.filter((d) => !d.revoked_at).map((d) => (
                <div
                  key={d.id}
                  className="flex items-center justify-between px-3 py-2 rounded-lg bg-[#090A0D] border border-white/[0.06] text-[12px]"
                >
                  <div>
                    <span className="text-white font-medium">{d.device_name}</span>
                    {d.current && <span className="ml-2 text-[10px] font-mono text-emerald-400">current</span>}
                    {d.mfa_verified && <span className="ml-2 text-[10px] font-mono text-sky-300">MFA</span>}
                  </div>
                  <button
                    type="button"
                    onClick={async () => {
                      await desktopApi.revokeDesktopDevice(d.id);
                      await loadAccountExtras();
                      await onRefresh();
                    }}
                    className="text-[11px] text-rose-300 hover:text-rose-200"
                  >
                    {lang === 'cs' ? 'Odhlásit' : 'Revoke'}
                  </button>
                </div>
              ))}
            </div>
          </div>
        </section>
      ) : (
        <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-3">
          <div className="text-[15px] font-semibold text-white">
            {lang === 'cs' ? 'Přihlášení k účtu LocalioSound (volitelné)' : 'Sign in to LocalioSound Account (optional)'}
          </div>
          <p className="text-[12.5px] text-[#9AA3B2]">
            {lang === 'cs'
              ? 'Lokální generování hudby a zvuků i vlastní AI fungují bez přihlášení. Účet připojte pouze pokud chcete LocalioSound Cloud, soukromou synchronizaci nebo volitelně nahrávat skladby do knihovny.'
              : 'Local music/sound generation and custom AI work without signing in. Connect an account only if you want LocalioSound Cloud, private sync, or optional library publishing.'}
          </p>
          <div className="text-[11px] font-mono text-[#687283]">
            {lang === 'cs' ? 'Cílový server: ' : 'Target server: '}
            <span className="text-[#9AA3B2]">{cloudUrl}</span>
          </div>

          {!pkce ? (
            <button
              type="button"
              onClick={async () => {
                try {
                  const info = await desktopApi.authBeginPkce(lang);
                  setPkce(info);
                } catch (e) {
                  setMsg(e instanceof Error ? e.message : String(e));
                }
              }}
              className="px-4 py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] text-[12.5px] font-semibold text-white"
            >
              {lang === 'cs'
                ? 'Přihlásit se přes prohlížeč (E-mail, Google, Apple)'
                : 'Sign in via browser (Email, Google, Apple)'}
            </button>
          ) : (
            <div className="space-y-2.5">
              <div className="text-[11px] font-mono text-[#9AA3B2] break-all bg-[#090A0D] p-2.5 rounded border border-white/[0.06]">
                {pkce.loopback_active && (
                  <div className="text-emerald-400 mb-1">
                    ✓ {lang === 'cs' ? 'Prohlížeč byl otevřen — po potvrzení se aplikace přihlásí automaticky.' : 'Browser opened — app will sign in automatically after approval.'}
                  </div>
                )}
                {pkce.auth_url}
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void desktopApi.openExternalUrl(pkce.auth_url)}
                  className="px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.1] text-[11.5px] text-[#C4CBD6]"
                >
                  {lang === 'cs' ? 'Znovu otevřít prohlížeč' : 'Reopen browser'}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setPkce(null);
                    setAuthCode('');
                  }}
                  className="px-3 py-1.5 rounded-md bg-white/[0.04] hover:bg-white/[0.08] text-[11.5px] text-[#9AA3B2]"
                >
                  {lang === 'cs' ? 'Zrušit' : 'Cancel'}
                </button>
              </div>
              <div className="flex gap-2">
                <input
                  value={authCode}
                  onChange={(e) => setAuthCode(e.target.value)}
                  placeholder={lang === 'cs' ? 'Vložte autorizační kód (lsc_...)' : 'Paste authorization code (lsc_...)'}
                  className="flex-1 bg-[#090A0D] border border-white/[0.08] rounded-md px-3 py-2 text-[12.5px] font-mono text-white"
                />
                <button
                  type="button"
                  disabled={!authCode.trim()}
                  onClick={async () => {
                    try {
                      await desktopApi.authExchangeCode({
                        code: authCode,
                        code_verifier: pkce.code_verifier,
                        redirect_uri: pkce.redirect_uri,
                      });
                      setPkce(null);
                      setAuthCode('');
                      await onRefresh();
                      setMsg(lang === 'cs' ? 'Účet úspěšně připojen!' : 'Account connected!');
                    } catch (e) {
                      setMsg(e instanceof Error ? e.message : String(e));
                    }
                  }}
                  className="px-4 py-2 rounded-md bg-emerald-500/20 border border-emerald-500/40 text-[12px] font-medium text-emerald-300 disabled:opacity-40"
                >
                  {lang === 'cs' ? 'Dokončit' : 'Complete'}
                </button>
              </div>
            </div>
          )}
        </section>
      )}

      {/* Appearance / Theme */}
      <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 flex items-center justify-between gap-4 flex-wrap">
        <div>
          <h2 className="text-[14px] font-semibold text-white">
            {lang === 'cs' ? 'Vzhled aplikace' : 'Appearance'}
          </h2>
          <p className="text-[12px] text-[#9AA3B2] mt-0.5">
            {lang === 'cs' ? 'Zvolte tmavý, světlý nebo systémový motiv.' : 'Choose dark, light, or system theme.'}
          </p>
        </div>
        <div className="flex items-center gap-1 p-1 rounded-lg bg-[#090A0D] border border-white/[0.07]">
          {(
            [
              { id: 'dark', label: lang === 'cs' ? 'Tmavý' : 'Dark', icon: <Moon className="w-3.5 h-3.5" /> },
              { id: 'light', label: lang === 'cs' ? 'Světlý' : 'Light', icon: <Sun className="w-3.5 h-3.5" /> },
              { id: 'system', label: lang === 'cs' ? 'Systém' : 'System', icon: <Monitor className="w-3.5 h-3.5" /> },
            ] as { id: ThemeMode; label: string; icon: React.ReactNode }[]
          ).map((opt) => (
            <button
              key={opt.id}
              type="button"
              onClick={() => onChangeTheme(opt.id)}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-md text-[12px] font-medium transition ${
                themeMode === opt.id
                  ? 'bg-[#FF5A36] text-white'
                  : 'text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]'
              }`}
            >
              {opt.icon}
              {opt.label}
            </button>
          ))}
        </div>
      </section>

      {/* App Updates (Bunny.net CDN) */}
      <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-3">
        <div className="flex items-start justify-between gap-4 flex-wrap">
          <div className="space-y-1">
            <div className="flex items-center gap-2 flex-wrap">
              <h2 className="text-[14px] font-semibold text-white">
                {lang === 'cs' ? 'Aktualizace aplikace' : 'App Updates'}
              </h2>
              <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-white/[0.06] border border-white/[0.08] text-[#9AA3B2]">
                {formatIdentityVersionLabel(appIdentity, identityError, lang)}
              </span>
              <span
                className={`text-[10.5px] font-mono px-2 py-0.5 rounded border ${
                  updateInfo?.configured && appIdentity?.auto_update_supported !== false
                    ? 'bg-emerald-500/15 border-emerald-500/30 text-emerald-300'
                    : 'bg-white/[0.04] border-white/[0.08] text-[#687283]'
                }`}
              >
                {appIdentity?.install_type === 'browser_preview'
                  ? lang === 'cs'
                    ? 'Náhled rozhraní'
                    : 'UI Preview'
                  : appIdentity?.auto_update_supported === false
                    ? appIdentity.install_type
                    : updateInfo?.configured
                      ? 'Bunny.net CDN'
                      : lang === 'cs'
                        ? 'Nenastaveno'
                        : 'Not configured'}
              </span>
            </div>
            <p className="text-[12px] text-[#9AA3B2]">
              {updateStatus === 'checking'
                ? lang === 'cs'
                  ? 'Probíhá kontrola aktualizací…'
                  : 'Checking for updates…'
                : updateStatus === 'error'
                  ? updateError ||
                    (lang === 'cs' ? 'Kontrola aktualizací selhala.' : 'Update check failed.')
                  : updateStatus === 'available' && updateInfo?.version
                    ? lang === 'cs'
                      ? `Je dostupná nová verze v${updateInfo.version}.`
                      : `New version v${updateInfo.version} is available.`
                    : updateStatus === 'up_to_date' && updateInfo
                      ? lang === 'cs'
                        ? `Používáte nejnovější verzi v${updateInfo.current_version}.`
                        : `You are running the latest version v${updateInfo.current_version}.`
                      : updateStatus === 'managed_external'
                        ? lang === 'cs'
                          ? 'Aktualizace jsou spravovány externě (správce balíčků / vývojové sestavení).'
                          : 'Updates are managed externally for this package format or development build.'
                        : updateStatus === 'unconfigured'
                          ? lang === 'cs'
                            ? 'Kontrola aktualizací není v tomto sestavení povolena.'
                            : 'Update checks are not enabled in this build.'
                          : lang === 'cs'
                            ? 'Zatím nezkontrolováno.'
                            : 'Not checked yet.'}
            </p>
            {lastUpdateCheckAt && (
              <div className="text-[10.5px] font-mono text-[#687283]">
                {lang === 'cs' ? 'Poslední kontrola: ' : 'Last checked: '}
                {new Date(lastUpdateCheckAt).toLocaleString(lang === 'cs' ? 'cs-CZ' : 'en-US')}
              </div>
            )}
            {updateInfo?.endpoint && (
              <div className="text-[11px] font-mono text-[#687283] truncate max-w-md">
                {(() => {
                  try {
                    return new URL(updateInfo.endpoint).host;
                  } catch {
                    return updateInfo.endpoint;
                  }
                })()}
              </div>
            )}
          </div>
          {onCheckUpdate && (
            <button
              type="button"
              disabled={checkingUpdate || installingUpdate}
              onClick={() => void onCheckUpdate()}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] disabled:opacity-40 border border-white/[0.1] text-[12px] font-medium text-white transition"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdate ? 'animate-spin' : ''}`} />
              {checkingUpdate
                ? lang === 'cs'
                  ? 'Kontroluji…'
                  : 'Checking…'
                : lang === 'cs'
                  ? 'Zkontrolovat aktualizace'
                  : 'Check for updates'}
            </button>
          )}
        </div>

        {updateInfo?.available && updateInfo.version && (
          <div className="p-4 rounded-lg bg-[#FF5A36]/10 border border-[#FF5A36]/30 space-y-3">
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <div>
                <div className="text-[13px] font-semibold text-white">
                  {lang === 'cs'
                    ? `Dostupná nová verze v${updateInfo.version}`
                    : `New version v${updateInfo.version} available`}
                </div>
                {updateInfo.pub_date && (
                  <div className="text-[11px] font-mono text-[#9AA3B2]">
                    {updateInfo.pub_date}
                  </div>
                )}
              </div>
              {onInstallUpdate && appIdentity?.auto_update_supported !== false && (
                <button
                  type="button"
                  disabled={installingUpdate}
                  onClick={() => void onInstallUpdate()}
                  className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-md bg-[#FF5A36] hover:bg-[#FF6E4E] disabled:opacity-50 text-[12px] font-semibold text-white transition"
                >
                  <Download className="w-3.5 h-3.5" />
                  {installingUpdate
                    ? lang === 'cs'
                      ? 'Instaluji…'
                      : 'Installing…'
                    : lang === 'cs'
                      ? 'Stáhnout a nainstalovat'
                      : 'Download & Install'}
                </button>
              )}
              {appIdentity && !appIdentity.auto_update_supported && (
                <span className="text-[11px] font-mono text-amber-300">
                  {lang === 'cs'
                    ? `Balíček ${appIdentity.install_type}: aktualizujte ručně.`
                    : `${appIdentity.install_type} package: update manually.`}
                </span>
              )}
            </div>

            {updateInfo.notes && (
              <p className="text-[12px] text-[#E5E7EB] whitespace-pre-wrap leading-relaxed">
                {updateInfo.notes}
              </p>
            )}

            {(installingUpdate || updateProgress) && (
              <div className="space-y-1">
                <div className="flex items-center justify-between text-[11px] font-mono text-[#9AA3B2]">
                  <span>
                    {updateProgress?.phase === 'installing'
                      ? lang === 'cs'
                        ? 'Instaluji balíček…'
                        : 'Installing package…'
                      : updateProgress?.phase === 'restarting'
                        ? lang === 'cs'
                          ? 'Restartuji aplikaci…'
                          : 'Restarting app…'
                        : lang === 'cs'
                          ? 'Stahuji aktualizaci…'
                          : 'Downloading update…'}
                  </span>
                  <span>
                    {updateProgress?.progress_pct != null ? `${updateProgress.progress_pct}%` : ''}
                  </span>
                </div>
                <div className="h-1.5 rounded-full bg-white/[0.1] overflow-hidden">
                  <div
                    className="h-full bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] transition-all"
                    style={{ width: `${updateProgress?.progress_pct ?? 10}%` }}
                  />
                </div>
              </div>
            )}
          </div>
        )}

        {!updateInfo?.configured && (
          <div className="text-[11.5px] text-[#9AA3B2] bg-[#090A0D] border border-white/[0.06] rounded-lg px-3 py-2">
            {appIdentity?.install_type === 'deb'
              ? lang === 'cs'
                ? 'U instalace DEB probíhá aktualizace přes správce balíčků nebo stažením novějšího souboru DEB.'
                : 'For DEB packages, update via your package manager or download the newer DEB installer.'
              : appIdentity?.install_type === 'msi'
                ? lang === 'cs'
                  ? 'U instalace MSI stáhněte novější instalátor z oficiálního zdroje.'
                  : 'For MSI installations, download the newer installer from the official release page.'
                : lang === 'cs'
                  ? 'Pro toto sestavení není automatická aktualizace aktivní.'
                  : 'Automatic updates are not active for this build.'}
          </div>
        )}
      </section>

      {/* Local Disk Storage Management */}
      <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-3">
        <h2 className="text-[14px] font-semibold text-white flex items-center gap-2">
          <HardDrive className="w-4 h-4 text-[#FF8A3D]" />
          {lang === 'cs' ? 'Lokální úložiště & Cache' : 'Local Storage & Cache'}
        </h2>
        {storage && (
          <div className="flex items-center justify-between flex-wrap gap-3">
            <div className="text-[12px] font-mono text-[#9AA3B2]">
              {lang === 'cs' ? 'Celkem: ' : 'Total: '}
              <b className="text-white">{fmtMb(storage.total_bytes)}</b> ({storage.take_count}{' '}
              {lang === 'cs' ? 'pokusů' : 'takes'}, {storage.approved_count}{' '}
              {lang === 'cs' ? 'vybraných' : 'kept'}) · {lang === 'cs' ? 'Nevybrané: ' : 'Unkept: '}
              {fmtMb(storage.unapproved_bytes)} ({storage.unapproved_count})
            </div>
            {confirmCleanup ? (
              <div className="w-full p-3 rounded-lg bg-rose-500/10 border border-rose-500/30 space-y-2 text-[12px]">
                <div className="text-rose-200">
                  {lang === 'cs'
                    ? `Opravdu trvale smazat ${storage.unapproved_count} nevybraných skladeb (${fmtMb(storage.unapproved_bytes)})? Chráněné položky (vybrané, publikované, kotvy Style DNA a položky ve frontě) zůstanou zachovány.`
                    : `Permanently delete ${storage.unapproved_count} unkept takes (${fmtMb(storage.unapproved_bytes)})? Kept, published, Style DNA anchors, and queued uploads are protected.`}
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={async () => {
                      const removed = await onCleanupStorage();
                      setConfirmCleanup(false);
                      setMsg(
                        lang === 'cs'
                          ? `Smazáno ${removed} nevybraných pokusů.`
                          : `Removed ${removed} unkept takes.`,
                      );
                    }}
                    className="px-3 py-1 rounded bg-rose-500 hover:bg-rose-600 text-white font-medium"
                  >
                    {lang === 'cs' ? 'Potvrdit smazání' : 'Confirm delete'}
                  </button>
                  <button
                    type="button"
                    onClick={() => setConfirmCleanup(false)}
                    className="px-3 py-1 rounded bg-white/[0.06] text-[#C4CBD6] hover:text-white"
                  >
                    {lang === 'cs' ? 'Zrušit' : 'Cancel'}
                  </button>
                </div>
              </div>
            ) : (
              <button
                type="button"
                disabled={storage.unapproved_count === 0}
                onClick={() => setConfirmCleanup(true)}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-rose-500/15 hover:bg-rose-500/25 disabled:opacity-40 border border-rose-500/30 text-[12px] text-rose-300"
              >
                <Trash2 className="w-3.5 h-3.5" />
                {lang === 'cs' ? 'Uklidit nevybrané' : 'Clean unkept'}
              </button>
            )}
          </div>
        )}
        <div className="pt-2 border-t border-white/[0.06] flex flex-wrap gap-2">
          {onOpenTrash && (
            <button
              type="button"
              onClick={onOpenTrash}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-white"
            >
              <Trash2 className="w-3.5 h-3.5 text-[#FF8A3D]" />
              {lang === 'cs' ? `Koš (${trashCount})` : `Trash (${trashCount})`}
            </button>
          )}
          {onOpenBackup && (
            <button
              type="button"
              onClick={onOpenBackup}
              className="px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-white"
            >
              {lang === 'cs' ? 'Záloha a obnova projektu…' : 'Project Backup & Restore…'}
            </button>
          )}
        </div>
      </section>

      {/* Optional Public Library & Curator Review Section (only in Settings, collapsed by default) */}
      {account && (
        <details
          open={initialOpenCurator}
          className="group bg-[#111318] border border-white/[0.08] rounded-xl overflow-hidden"
        >
          <summary className="px-5 py-4 cursor-pointer list-none flex items-center justify-between gap-3 hover:bg-white/[0.02] transition">
            <span className="flex items-center gap-2 text-[14px] font-semibold text-white">
              <ShieldCheck className="w-4 h-4 text-[#FF5A36]" />
              {lang === 'cs'
                ? 'Veřejná knihovna & kurátorské schvalování (volitelné)'
                : 'Public Library & Curator Review (optional)'}
            </span>
            <span className="flex items-center gap-2 shrink-0">
              {isCurator && curatorItems.length > 0 && (
                <span className="text-[11px] font-mono px-1.5 py-0.5 rounded bg-[#FF5A36]/20 text-[#FF8A3D]">
                  {curatorItems.length}
                </span>
              )}
              <span className="text-[11.5px] font-mono text-[#9AA3B2]">
                {account.contributorTrust.approvedCount} / {account.contributorTrust.requiredCount}
              </span>
              <ChevronDown className="w-4 h-4 text-[#687283] transition-transform group-open:rotate-180" />
            </span>
          </summary>

          <div className="px-5 pb-5 pt-2 border-t border-white/[0.06] space-y-5">
            <div className="p-4 rounded-lg bg-[#090A0D] border border-white/[0.07] space-y-2">
              <div className="flex items-center justify-between text-[13px]">
                <span className="text-white font-medium">
                  {lang === 'cs' ? 'Trust status pro veřejnou knihovnu' : 'Public Library Trust Status'}
                </span>
                <span className="font-mono text-white">
                  {account.contributorTrust.approvedCount} / {account.contributorTrust.requiredCount}
                </span>
              </div>
              <div className="h-2 rounded-full bg-white/[0.07] overflow-hidden">
                <div
                  className="h-full bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D]"
                  style={{
                    width: `${Math.min(
                      100,
                      (account.contributorTrust.approvedCount /
                        Math.max(1, account.contributorTrust.requiredCount)) *
                        100,
                    )}%`,
                  }}
                />
              </div>
              <div className="text-[11.5px] text-[#9AA3B2]">
                {account.contributorTrust.canDirectPublish
                  ? lang === 'cs'
                    ? '✓ Ověřený přispěvatel — skladby z licencovaných modelů se publikují přímo.'
                    : '✓ Trusted contributor — eligible tracks publish directly.'
                  : lang === 'cs'
                    ? 'Platí jen pokud chcete publikovat do veřejné knihovny. Po 10 schválených skladbách se odemkne přímá publikace.'
                    : 'Applies only if you choose to publish to the public library. Direct publishing unlocks at 10 approved tracks.'}
              </div>
            </div>

            {myTracks.length > 0 && (() => {
              const filteredTracks = myTracks.filter((mt) => {
                if (myTracksFilter === 'all') return true;
                if (myTracksFilter === 'private') return mt.visibility === 'project_private' && mt.review_status === 'approved';
                return mt.review_status === myTracksFilter;
              });
              return (
              <div className="space-y-2">
                <div className="flex items-center justify-between gap-2 flex-wrap">
                  <h3 className="text-[12px] font-semibold text-white">
                    {lang === 'cs' ? 'Moje nahrané skladby & stav schválení' : 'My uploaded tracks & review status'}
                  </h3>
                  <div className="flex items-center gap-1 flex-wrap text-[10.5px]">
                    {(
                      [
                        ['all', lang === 'cs' ? 'Vše' : 'All'],
                        ['pending_review', lang === 'cs' ? 'Čeká' : 'Pending'],
                        ['approved', lang === 'cs' ? 'Schváleno' : 'Approved'],
                        ['rejected', lang === 'cs' ? 'Zamítnuto' : 'Rejected'],
                        ['private', lang === 'cs' ? 'Soukromé' : 'Private'],
                      ] as const
                    ).map(([fid, flabel]) => (
                      <button
                        key={fid}
                        type="button"
                        onClick={() => setMyTracksFilter(fid)}
                        className={`px-2 py-0.5 rounded border ${
                          myTracksFilter === fid
                            ? 'bg-[#FF5A36]/20 border-[#FF5A36]/40 text-white'
                            : 'bg-white/[0.04] border-white/[0.08] text-[#9AA3B2] hover:text-white'
                        }`}
                      >
                        {flabel}
                      </button>
                    ))}
                    {onVerifyStatuses && (
                      <button
                        type="button"
                        onClick={() => void onVerifyStatuses()}
                        className="ml-1 px-2 py-0.5 rounded bg-white/[0.06] hover:bg-white/[0.12] text-white"
                      >
                        {lang === 'cs' ? 'Ověřit nyní' : 'Verify now'}
                      </button>
                    )}
                  </div>
                </div>
                <div className="space-y-1.5">
                  {filteredTracks.map((mt) => (
                    <div
                      key={mt.id}
                      className="px-3 py-2 rounded-lg bg-[#090A0D] border border-white/[0.06] text-[12px] space-y-0.5"
                    >
                      <div className="flex items-center justify-between">
                        <span className="text-white font-medium">{lang === 'cs' ? mt.title_cs : mt.title_en}</span>
                        <span
                          className={`text-[10.5px] font-mono px-1.5 py-0.5 rounded ${
                            mt.review_status === 'approved'
                              ? 'bg-emerald-500/15 text-emerald-300'
                              : mt.review_status === 'rejected'
                                ? 'bg-rose-500/15 text-rose-300'
                                : 'bg-amber-500/15 text-amber-300'
                          }`}
                        >
                          {mt.review_status}
                        </span>
                      </div>
                      <div className="text-[10.5px] font-mono text-[#687283]">
                        {mt.visibility} · {mt.duration_sec}s ({mt.duration_bucket})
                      </div>
                      {mt.review_note && (
                        <div className="text-[11px] text-amber-300">
                          {lang === 'cs' ? 'Poznámka kurátora: ' : 'Curator note: '}
                          {mt.review_note}
                        </div>
                      )}
                    </div>
                  ))}
                  {filteredTracks.length === 0 && (
                    <div className="py-3 text-center text-[11.5px] text-[#687283]">
                      {lang === 'cs' ? 'Žádné skladby pro zvolený filtr.' : 'No tracks match this filter.'}
                    </div>
                  )}
                </div>
                {myTracksHasMore && (
                  <button
                    type="button"
                    disabled={loadingMoreTracks}
                    onClick={() => void loadMyTracksPage(myTracksCursor)}
                    className="w-full py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08] text-[11.5px] text-white"
                  >
                    {loadingMoreTracks
                      ? lang === 'cs'
                        ? 'Načítám…'
                        : 'Loading…'
                      : lang === 'cs'
                        ? 'Načíst další'
                        : 'Load more'}
                  </button>
                )}
              </div>
              );
            })()}

            {isCurator && (
              <div className="pt-3 border-t border-white/[0.07]">
                <CuratorView
                  embedded
                  lang={lang}
                  items={curatorItems}
                  onRefresh={onRefreshCurator}
                  onReview={onCuratorReview}
                />
              </div>
            )}
          </div>
        </details>
      )}

      <McpSettingsCard lang={lang} />

      {/* Windows-style expandable About section at bottom of Settings */}
      <details className="group bg-[#111318] border border-white/[0.08] rounded-xl overflow-hidden">
        <summary className="px-5 py-4 cursor-pointer list-none flex items-center justify-between gap-3 hover:bg-white/[0.02] transition">
          <div className="min-w-0">
            <div className="text-[14px] font-semibold text-white">
              {lang === 'cs' ? 'O aplikaci LocalioSound Studio' : 'About LocalioSound Studio'}
            </div>
            <div className="text-[11.5px] font-mono text-[#9AA3B2] mt-0.5">
              {formatIdentityVersionLabel(appIdentity, identityError, lang)}
            </div>
          </div>
          <ChevronDown className="w-4 h-4 text-[#687283] transition-transform group-open:rotate-180 shrink-0" />
        </summary>
        <div className="px-5 pb-5 pt-2 border-t border-white/[0.06] space-y-3 text-[12px]">
          <div className="text-[#9AA3B2]">
            © 2026 Localio Labs s.r.o. · MIT · {appIdentity?.os_family ?? '—'} ({appIdentity?.arch ?? '—'})
          </div>
          <div className="flex flex-wrap gap-2">
            {onOpenAbout && (
              <>
                <button
                  type="button"
                  onClick={() => onOpenAbout('overview')}
                  className="px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-white"
                >
                  {lang === 'cs' ? 'Otevřít O aplikaci' : 'Open About'}
                </button>
                <button
                  type="button"
                  onClick={() => onOpenAbout('whats-new')}
                  className="px-3 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[#C4CBD6]"
                >
                  {lang === 'cs' ? 'Co je nového' : 'What’s New'}
                </button>
                <button
                  type="button"
                  onClick={() => onOpenAbout('diagnostics')}
                  className="px-3 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[#C4CBD6]"
                >
                  {lang === 'cs' ? 'Diagnostika' : 'Diagnostics'}
                </button>
              </>
            )}
            {onOpenHelp && (
              <button
                type="button"
                onClick={onOpenHelp}
                className="px-3 py-1.5 rounded-md bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 border border-[#FF5A36]/35 text-[#FF8A3D]"
              >
                {lang === 'cs' ? 'Nápověda (offline)' : 'Help (offline)'}
              </button>
            )}
          </div>
        </div>
      </details>
    </div>
  );
};
