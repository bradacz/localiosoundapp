import React, { useEffect, useRef, useState } from 'react';
import {
  Bug,
  Check,
  Copy,
  ExternalLink,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  X,
} from 'lucide-react';
import type {
  AppIdentity,
  AppUpdateCheckResult,
  DiagnosticsSnapshot,
  UpdateCheckStatus,
} from '../types';
import { desktopApi } from '../lib/ipc';
import { getBundledReleaseNotes } from '../help/releaseNotes';
import { getPrivacyUrl, SAFE_EXTERNAL_URLS, SUPPORT_EMAIL } from '../lib/actions';
import type { Lang } from '../i18n/strings';

export type AboutTab = 'overview' | 'whats-new' | 'licenses' | 'diagnostics' | 'report-bug';

interface AboutDialogProps {
  lang: Lang;
  open: boolean;
  tab: AboutTab;
  onChangeTab: (tab: AboutTab) => void;
  onClose: () => void;
  appIdentity: AppIdentity | null;
  identityError: boolean;
  updateInfo: AppUpdateCheckResult | null;
  updateStatus: UpdateCheckStatus;
  lastUpdateCheckAt: string | null;
  updateError: string | null;
  checkingUpdate: boolean;
  onCheckUpdate: () => Promise<void>;
  onInstallUpdate?: () => Promise<void>;
  installingUpdate?: boolean;
  onOpenExternal: (url: string) => void;
  onOpenHelp: () => void;
}

const MIT_TEXT = `MIT License

Copyright (c) 2026 Localio Labs s.r.o.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

const BUNDLED_LIBS = [
  'Tauri 2 (Apache-2.0 / MIT)',
  'React 19 (MIT)',
  'Vite 6 & Tailwind CSS 4 (MIT)',
  'Lucide Icons (ISC)',
  'Rust / Tokio / Serde / Reqwest / Rusqlite (MIT / Apache-2.0)',
  'Keyring crate (MIT / Apache-2.0)',
];

export function formatIdentityVersionLabel(
  identity: AppIdentity | null,
  identityError: boolean,
  lang: Lang,
): string {
  const cs = lang === 'cs';
  if (identityError || !identity) {
    return cs ? 'Verzi se nepodařilo načíst' : 'Could not load version';
  }
  if (identity.install_type === 'browser_preview' || identity.channel === 'preview') {
    return cs ? 'Náhled rozhraní' : 'UI Preview';
  }
  if (identity.build_number) {
    return cs
      ? `Verze ${identity.version} · sestavení ${identity.build_number}`
      : `Version ${identity.version} · build ${identity.build_number}`;
  }
  return cs
    ? `Verze ${identity.version} · vývojové sestavení`
    : `Version ${identity.version} · development build`;
}

export const AboutDialog: React.FC<AboutDialogProps> = ({
  lang,
  open,
  tab,
  onChangeTab,
  onClose,
  appIdentity,
  identityError,
  updateInfo,
  updateStatus,
  lastUpdateCheckAt,
  updateError,
  checkingUpdate,
  onCheckUpdate,
  onInstallUpdate,
  installingUpdate = false,
  onOpenExternal,
  onOpenHelp,
}) => {
  const cs = lang === 'cs';
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const diagTextRef = useRef<HTMLTextAreaElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);
  const [diag, setDiag] = useState<DiagnosticsSnapshot | null>(null);
  const [diagVisible, setDiagVisible] = useState(false);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [clipboardError, setClipboardError] = useState(false);

  useEffect(() => {
    if (open && !wasOpenRef.current) {
      prevFocusRef.current = document.activeElement as HTMLElement | null;
      dialogRef.current?.focus();
    } else if (!open && wasOpenRef.current) {
      const target = prevFocusRef.current;
      prevFocusRef.current = null;
      if (target && target.isConnected && target.tagName !== 'BODY') {
        window.setTimeout(() => target.focus(), 0);
      }
    }
    wasOpenRef.current = open;
    if (open) {
      setClipboardError(false);
      setCopiedKey(null);
    }
  }, [open, tab]);

  if (!open) return null;

  const versionLabel = formatIdentityVersionLabel(appIdentity, identityError, lang);
  const releaseNotes = getBundledReleaseNotes(lang);

  const copyText = async (key: string, text: string) => {
    setClipboardError(false);
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      window.setTimeout(() => setCopiedKey((c) => (c === key ? null : c)), 2500);
    } catch {
      setClipboardError(true);
      diagTextRef.current?.focus();
      diagTextRef.current?.select();
    }
  };

  const loadDiagnostics = async () => {
    setDiagVisible(true);
    try {
      const snap = await desktopApi.getSafeDiagnostics(lang);
      setDiag(snap);
    } catch {
      setDiag(null);
    }
  };

  const tabs: Array<{ id: AboutTab; label: string }> = [
    { id: 'overview', label: cs ? 'Přehled' : 'Overview' },
    { id: 'whats-new', label: cs ? 'Co je nového' : 'What’s New' },
    { id: 'licenses', label: cs ? 'Licence' : 'Licenses' },
    { id: 'diagnostics', label: cs ? 'Diagnostika' : 'Diagnostics' },
    { id: 'report-bug', label: cs ? 'Nahlásit chybu' : 'Report a Bug' },
  ];

  const updateStatusLabel = () => {
    switch (updateStatus) {
      case 'checking':
        return cs ? 'Probíhá kontrola aktualizací…' : 'Checking for updates…';
      case 'up_to_date':
        return cs ? 'Používáte aktuální verzi.' : 'You are running the latest version.';
      case 'available':
        return cs
          ? `Dostupná nová verze v${updateInfo?.version ?? ''}.`
          : `New version v${updateInfo?.version ?? ''} is available.`;
      case 'error':
        return updateError || (cs ? 'Kontrola aktualizací selhala.' : 'Update check failed.');
      case 'managed_external':
        return cs
          ? 'Aktualizace jsou spravovány externě (typ balíčku / vývojová verze).'
          : 'Updates are managed externally for this package format or dev build.';
      case 'unconfigured':
        return cs
          ? 'Kontrola aktualizací není v tomto sestavení povolena.'
          : 'Update checks are not enabled in this build.';
      case 'idle':
      default:
        return cs ? 'Zatím nezkontrolováno.' : 'Not checked yet.';
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="about-dialog-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation();
            onClose();
            return;
          }
          if (e.key === 'Tab' && dialogRef.current) {
            const focusable = Array.from(
              dialogRef.current.querySelectorAll<HTMLElement>(
                'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
              ),
            ).filter((el) => el.offsetParent !== null);
            if (focusable.length === 0) return;
            const first = focusable[0];
            const last = focusable[focusable.length - 1];
            if (e.shiftKey && (document.activeElement === first || document.activeElement === dialogRef.current)) {
              e.preventDefault();
              last.focus();
            } else if (!e.shiftKey && document.activeElement === last) {
              e.preventDefault();
              first.focus();
            }
          }
        }}
        className="w-full max-w-[620px] max-h-[85vh] bg-[#111318] border border-white/[0.14] rounded-2xl shadow-2xl flex flex-col overflow-hidden focus:outline-none"
      >
        {/* Header */}
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-10 h-10 rounded-xl bg-gradient-to-br from-[#FF5A36] to-[#FF8A3D] flex items-center justify-center shrink-0">
              <Sparkles className="w-5 h-5 text-white" />
            </div>
            <div className="min-w-0">
              <h2 id="about-dialog-title" className="text-[16px] font-bold text-white truncate">
                LocalioSound Studio
              </h2>
              <p className="text-[12px] font-mono text-[#9AA3B2] truncate">{versionLabel}</p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={cs ? 'Zavřít' : 'Close'}
            className="p-1.5 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.08]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Tabs */}
        <div
          role="tablist"
          aria-label={cs ? 'Sekce informací o aplikaci' : 'About dialog sections'}
          className="px-4 pt-2 border-b border-white/[0.07] flex gap-1 overflow-x-auto shrink-0"
        >
          {tabs.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={tab === t.id}
              onClick={() => {
                onChangeTab(t.id);
                if (t.id === 'diagnostics' && !diag) void loadDiagnostics();
              }}
              className={`px-3 py-2 text-[12px] font-medium border-b-2 whitespace-nowrap transition ${
                tab === t.id
                  ? 'border-[#FF5A36] text-white'
                  : 'border-transparent text-[#9AA3B2] hover:text-white'
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        {/* Content */}
        <div className="flex-1 overflow-y-auto p-5 space-y-4 text-[12.5px]">
          {tab === 'overview' && (
            <>
              <div className="grid grid-cols-2 gap-2.5 text-[12px]">
                <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.06]">
                  <div className="text-[#687283] text-[10.5px] uppercase">{cs ? 'Vydavatel' : 'Publisher'}</div>
                  <div className="text-white mt-0.5">{appIdentity?.publisher ?? 'Localio Labs s.r.o.'}</div>
                </div>
                <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.06]">
                  <div className="text-[#687283] text-[10.5px] uppercase">{cs ? 'Kanál' : 'Channel'}</div>
                  <div className="text-white font-mono mt-0.5">{appIdentity?.channel ?? 'unknown'}</div>
                </div>
                <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.06]">
                  <div className="text-[#687283] text-[10.5px] uppercase">{cs ? 'Datum sestavení' : 'Build date'}</div>
                  <div className="text-white font-mono mt-0.5">{appIdentity?.build_date ?? '—'}</div>
                </div>
                <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.06]">
                  <div className="text-[#687283] text-[10.5px] uppercase">{cs ? 'Systém / Balíček' : 'OS / Package'}</div>
                  <div className="text-white font-mono mt-0.5">
                    {appIdentity
                      ? `${appIdentity.os_family} (${appIdentity.arch}) · ${appIdentity.install_type}`
                      : '—'}
                  </div>
                </div>
              </div>

              {/* Shared update status */}
              <div className="p-3.5 rounded-lg bg-[#090A0D] border border-white/[0.07] space-y-2">
                <div className="flex items-center justify-between gap-2 flex-wrap">
                  <div>
                    <div className="font-medium text-white">{cs ? 'Aktualizace' : 'Updates'}</div>
                    <div className="text-[11.5px] text-[#9AA3B2] mt-0.5">{updateStatusLabel()}</div>
                    {lastUpdateCheckAt && (
                      <div className="text-[10.5px] font-mono text-[#687283] mt-0.5">
                        {cs ? 'Poslední kontrola: ' : 'Last checked: '}
                        {new Date(lastUpdateCheckAt).toLocaleString(cs ? 'cs-CZ' : 'en-US')}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={checkingUpdate || installingUpdate}
                      onClick={() => void onCheckUpdate()}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] disabled:opacity-40 border border-white/[0.1] text-[12px] text-white"
                    >
                      <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdate ? 'animate-spin' : ''}`} />
                      {cs ? 'Zkontrolovat' : 'Check'}
                    </button>
                    {updateStatus === 'available' && onInstallUpdate && (
                      <button
                        type="button"
                        disabled={installingUpdate}
                        onClick={() => void onInstallUpdate()}
                        className="px-3 py-1.5 rounded-md bg-[#FF5A36] hover:bg-[#FF6E4E] text-[12px] font-semibold text-white"
                      >
                        {cs ? 'Nainstalovat' : 'Install'}
                      </button>
                    )}
                  </div>
                </div>
              </div>

              {/* Verified links */}
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => onOpenExternal(SAFE_EXTERNAL_URLS.website)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
                >
                  <ExternalLink className="w-3.5 h-3.5" /> localiosound.com
                </button>
                <button
                  type="button"
                  onClick={() => onOpenExternal(SAFE_EXTERNAL_URLS.repository)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
                >
                  <ExternalLink className="w-3.5 h-3.5" /> GitHub
                </button>
                <button
                  type="button"
                  onClick={() => onOpenExternal(getPrivacyUrl(lang))}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
                >
                  <ShieldCheck className="w-3.5 h-3.5" /> {cs ? 'Zásady soukromí' : 'Privacy Policy'}
                </button>
                <button
                  type="button"
                  onClick={onOpenHelp}
                  className="px-3 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
                >
                  {cs ? 'Otevřít nápovědu' : 'Open Help'}
                </button>
              </div>

              <div className="text-[11px] text-[#687283] pt-1">
                © 2026 Localio Labs s.r.o. · {cs ? 'Licence MIT' : 'MIT License'} ·{' '}
                {cs ? 'Podpora: ' : 'Support: '}
                {SUPPORT_EMAIL}
              </div>
            </>
          )}

          {tab === 'whats-new' && (
            <div className="space-y-4">
              {updateInfo?.available && updateInfo.version && updateInfo.notes && (
                <div className="p-3.5 rounded-lg bg-[#FF5A36]/10 border border-[#FF5A36]/30 space-y-1.5">
                  <div className="font-semibold text-white">
                    {cs ? `Nová verze v${updateInfo.version}` : `Available version v${updateInfo.version}`}
                  </div>
                  <p className="text-[#E5E7EB] whitespace-pre-wrap leading-relaxed">{updateInfo.notes}</p>
                </div>
              )}
              {releaseNotes.map((rn) => (
                <section key={rn.version} className="space-y-2">
                  <div className="flex items-center justify-between">
                    <h3 className="text-[14px] font-semibold text-white">v{rn.version}</h3>
                    <span className="text-[11px] font-mono text-[#687283]">{rn.date}</span>
                  </div>
                  <ul className="list-disc pl-5 space-y-1.5 text-[#C4CBD6]">
                    {rn.highlights.map((h) => (
                      <li key={h}>{h}</li>
                    ))}
                  </ul>
                </section>
              ))}
            </div>
          )}

          {tab === 'licenses' && (
            <div className="space-y-4">
              <div className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.06] text-[12px] text-[#C4CBD6]">
                {cs
                  ? 'Zdrojový kód aplikace LocalioSound Studio je šířen pod licencí MIT. Podmínky AI modelů a užití vygenerované hudby se řídí licencí příslušného poskytovatele a pravidly knihovny.'
                  : 'LocalioSound Studio source code is distributed under the MIT License. AI model terms and generated music rights are governed by each provider license and library rules.'}
              </div>
              <pre className="p-3 rounded-lg bg-[#090A0D] border border-white/[0.06] text-[11px] font-mono text-[#9AA3B2] whitespace-pre-wrap overflow-x-auto max-h-[200px]">
                {MIT_TEXT}
              </pre>
              <div className="space-y-1.5">
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                  {cs ? 'Hlavní přibalené knihovny' : 'Key bundled libraries'}
                </h3>
                <ul className="list-disc pl-5 space-y-1 text-[#C4CBD6] text-[12px]">
                  {BUNDLED_LIBS.map((lib) => (
                    <li key={lib}>{lib}</li>
                  ))}
                </ul>
              </div>
            </div>
          )}

          {tab === 'diagnostics' && (
            <div className="space-y-3">
              <p className="text-[#9AA3B2] leading-relaxed">
                {cs
                  ? 'Technické údaje se nikdy neodesílají automaticky. Neobsahují klíče, tokeny, e-mail, názvy projektů, zadání, audio ani místní cesty k souborům.'
                  : 'Diagnostics are never sent automatically. They exclude API keys, tokens, emails, project names, prompts, audio, and local file paths.'}
              </p>

              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => void copyText('version', versionLabel)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-white"
                >
                  {copiedKey === 'version' ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
                  {cs ? 'Kopírovat verzi' : 'Copy version'}
                </button>
                <button
                  type="button"
                  onClick={() => void loadDiagnostics()}
                  className="px-3 py-1.5 rounded-md bg-[#FF5A36]/15 hover:bg-[#FF5A36]/25 border border-[#FF5A36]/35 text-[12px] text-[#FF8A3D]"
                >
                  {diagVisible
                    ? cs
                      ? 'Obnovit technické údaje'
                      : 'Refresh technical details'
                    : cs
                      ? 'Zobrazit technické údaje'
                      : 'Show technical details'}
                </button>
              </div>

              {diagVisible && (
                <div className="space-y-2">
                  <textarea
                    ref={diagTextRef}
                    readOnly
                    rows={11}
                    value={diag?.summary_text ?? (cs ? 'Načítám…' : 'Loading…')}
                    aria-label={cs ? 'Náhled technických údajů' : 'Diagnostics preview'}
                    className="w-full rounded-lg bg-[#090A0D] border border-white/[0.1] p-3 font-mono text-[11.5px] text-[#E5E7EB] resize-none focus:outline-none"
                  />
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={!diag}
                      onClick={() => diag && void copyText('diag', diag.summary_text)}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.08] hover:bg-white/[0.14] disabled:opacity-40 text-[12px] text-white"
                    >
                      {copiedKey === 'diag' ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
                      {cs ? 'Kopírovat technické údaje' : 'Copy diagnostics'}
                    </button>
                    {clipboardError && (
                      <span className="text-[11px] text-amber-300">
                        {cs
                          ? 'Schránka není dostupná — text byl označen pro ruční zkopírování.'
                          : 'Clipboard unavailable — text selected for manual copy.'}
                      </span>
                    )}
                  </div>
                </div>
              )}
            </div>
          )}

          {tab === 'report-bug' && (
            <div className="space-y-3">
              <div className="flex items-start gap-2.5 p-3 rounded-lg bg-[#090A0D] border border-white/[0.07]">
                <Bug className="w-4 h-4 text-[#FF8A3D] shrink-0 mt-0.5" />
                <p className="text-[#C4CBD6] leading-relaxed">
                  {cs
                    ? 'Hlášení chyby vyžaduje vaši akci. Nejprve můžete zkopírovat bezpečné technické údaje na záložce Diagnostika a vložit je do nového problému na GitHubu nebo e-mailu.'
                    : 'Submitting a bug report requires your explicit action. Copy safe technical details from the Diagnostics tab first, then paste them into a GitHub issue or email.'}
                </p>
              </div>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => {
                    onChangeTab('diagnostics');
                    void loadDiagnostics();
                  }}
                  className="px-3 py-1.5 rounded-md bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.1] text-[12px] text-white"
                >
                  {cs ? '1. Připravit diagnostiku' : '1. Prepare diagnostics'}
                </button>
                <button
                  type="button"
                  onClick={() => onOpenExternal(SAFE_EXTERNAL_URLS.reportBug)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-[#FF5A36] hover:bg-[#FF6E4E] text-[12px] font-semibold text-white"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  {cs ? '2. Otevřít GitHub Issues' : '2. Open GitHub Issues'}
                </button>
                <button
                  type="button"
                  onClick={() => void copyText('email', SUPPORT_EMAIL)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.08] text-[12px] text-[#C4CBD6]"
                >
                  {copiedKey === 'email' ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
                  {SUPPORT_EMAIL}
                </button>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
