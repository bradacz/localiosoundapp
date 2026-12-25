import React, { useEffect, useRef, useState } from 'react';
import { ChevronDown, Download, HardDrive, Laptop, LogOut, Monitor, Moon, RefreshCw, Settings, ShieldCheck, Sun, Trash2 } from 'lucide-react';
import type {
  AccountOverview,
  AppUpdateCheckResult,
  AppUpdateProgressEvent,
  CuratorQueueItem,
  DesktopDeviceInfo,
  MyDesktopTrack,
  PkceStartInfo,
  StorageStats,
  ThemeMode,
} from '../types';
import { desktopApi } from '../lib/ipc';
import { CuratorView } from './CuratorView';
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
  onRefreshCurator: () => Promise<void>;
  onCuratorReview: (trackId: string, decision: 'approve' | 'reject', note?: string) => Promise<void>;
  onCleanupStorage: () => Promise<number>;
  updateInfo?: AppUpdateCheckResult | null;
  updateProgress?: AppUpdateProgressEvent | null;
  checkingUpdate?: boolean;
  installingUpdate?: boolean;
  onCheckUpdate?: () => Promise<void>;
  onInstallUpdate?: () => Promise<void>;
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
  onRefreshCurator,
  onCuratorReview,
  onCleanupStorage,
  updateInfo = null,
  updateProgress = null,
  checkingUpdate = false,
  installingUpdate = false,
  onCheckUpdate,
  onInstallUpdate,
}) => {
  const [pkce, setPkce] = useState<PkceStartInfo | null>(null);
  const [authCode, setAuthCode] = useState('');
  const [cloudUrl, setCloudUrl] = useState<string>('https://localiosound.com');
  const [devices, setDevices] = useState<DesktopDeviceInfo[]>([]);
  const [myTracks, setMyTracks] = useState<MyDesktopTrack[]>([]);
  const [msg, setMsg] = useState<string | null>(null);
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

  const loadAccountExtras = async () => {
    if (!account) {
      setDevices([]);
      setMyTracks([]);
      return;
    }
    const [devRes, tracksRes] = await Promise.all([
      desktopApi.listDesktopDevices().catch(() => ({ devices: [] })),
      desktopApi.fetchMyDesktopTracks().catch(() => ({ items: [] })),
    ]);
    setDevices(devRes.devices || []);
    setMyTracks(tracksRes.items || []);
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
                v{updateInfo?.current_version ?? '1.0.0'}
              </span>
              <span
                className={`text-[10.5px] font-mono px-2 py-0.5 rounded border ${
                  updateInfo?.configured
                    ? 'bg-emerald-500/15 border-emerald-500/30 text-emerald-300'
                    : 'bg-white/[0.04] border-white/[0.08] text-[#687283]'
                }`}
              >
                {updateInfo?.configured
                  ? 'Bunny.net CDN'
                  : lang === 'cs'
                    ? 'Nenastaveno'
                    : 'Not configured'}
              </span>
            </div>
            <p className="text-[12px] text-[#9AA3B2]">
              {!updateInfo
                ? lang === 'cs'
                  ? 'Kontrola nových verzí přes Bunny.net CDN.'
                  : 'Check for new releases via Bunny.net CDN.'
                : !updateInfo.configured
                  ? lang === 'cs'
                    ? 'Auto-updater není v tomto buildu nakonfigurován.'
                    : 'Auto-updater is not configured in this build.'
                  : updateInfo.available && updateInfo.version
                    ? lang === 'cs'
                      ? `Je dostupná nová verze v${updateInfo.version}.`
                      : `New version v${updateInfo.version} is available.`
                    : lang === 'cs'
                      ? `Používáte nejnovější verzi v${updateInfo.current_version}.`
                      : `You are running the latest version v${updateInfo.current_version}.`}
            </p>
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
              {onInstallUpdate && (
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
            {lang === 'cs'
              ? 'Pro zapnutí automatických aktualizací nastavte Bunny.net Pull Zone URL a veřejný podpisový klíč v GitHub Variables/Secrets (viz RELEASING.md).'
              : 'To enable auto-updates, configure your Bunny.net Pull Zone URL and public signing key in GitHub Variables/Secrets (see RELEASING.md).'}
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
            <button
              type="button"
              disabled={storage.unapproved_count === 0}
              onClick={async () => {
                const removed = await onCleanupStorage();
                setMsg(
                  lang === 'cs'
                    ? `Smazáno ${removed} nevybraných pokusů.`
                    : `Removed ${removed} unkept takes.`,
                );
              }}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-rose-500/15 hover:bg-rose-500/25 disabled:opacity-40 border border-rose-500/30 text-[12px] text-rose-300"
            >
              <Trash2 className="w-3.5 h-3.5" />
              {lang === 'cs' ? 'Uklidit nevybrané' : 'Clean unkept'}
            </button>
          </div>
        )}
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

            {myTracks.length > 0 && (
              <div className="space-y-2">
                <h3 className="text-[12px] font-semibold text-white">
                  {lang === 'cs' ? 'Moje nahrané skladby & stav schválení' : 'My uploaded tracks & review status'}
                </h3>
                <div className="space-y-1.5">
                  {myTracks.map((mt) => (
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
                </div>
              </div>
            )}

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
    </div>
  );
};
