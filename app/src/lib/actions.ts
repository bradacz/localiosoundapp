import type { Lang } from '../i18n/strings';

export type DesktopEnvKind = 'macos' | 'windows' | 'gnome' | 'kde' | 'linux_other';

export interface ShortcutEntry {
  id: string;
  keys: string;
  label: string;
  context: string;
}

export const SAFE_EXTERNAL_URLS = {
  website: 'https://localiosound.com',
  privacyCs: 'https://localiosound.com/cs/gdpr/',
  privacyEn: 'https://localiosound.com/privacy/',
  repository: 'https://github.com/bradacz/localiosoundapp',
  reportBug: 'https://github.com/bradacz/localiosoundapp/issues/new',
} as const;

export const SUPPORT_EMAIL = 'support@localiobuzz.com';

export function getPrivacyUrl(lang: Lang): string {
  return lang === 'cs' ? SAFE_EXTERNAL_URLS.privacyCs : SAFE_EXTERNAL_URLS.privacyEn;
}

export function normalizeSearchText(raw: string): string {
  return raw
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .trim();
}

export function getShortcutDefinitions(lang: Lang, desktopEnv: DesktopEnvKind): ShortcutEntry[] {
  const isMac = desktopEnv === 'macos';
  const mod = isMac ? '⌘' : 'Ctrl+';
  const cs = lang === 'cs';
  const helpKeys = isMac ? '⌘?' : 'F1';

  return [
    {
      id: 'command-palette',
      keys: `${mod}K`,
      label: cs ? 'Otevřít paletu příkazů' : 'Open command palette',
      context: cs ? 'Všude' : 'Global',
    },
    {
      id: 'settings',
      keys: `${mod},`,
      label: cs ? 'Otevřít Nastavení & Účet' : 'Open Settings & Account',
      context: cs ? 'Všude' : 'Global',
    },
    {
      id: 'help',
      keys: helpKeys,
      label: cs ? 'Otevřít nápovědu pro aktuální pohled' : 'Open contextual help',
      context: cs ? 'Všude' : 'Global',
    },
    {
      id: 'shortcuts',
      keys: isMac ? '⌘K → Zkratky' : 'Ctrl+?',
      label: cs ? 'Přehled klávesových zkratek' : 'Keyboard shortcuts overview',
      context: cs ? 'Všude' : 'Global',
    },
    {
      id: 'generate',
      keys: `${mod}↵`,
      label: cs ? 'Odeslat zadání a generovat skladbu' : 'Submit prompt and generate track',
      context: cs ? 'Pole zadání' : 'Prompt box',
    },
    {
      id: 'play-pause',
      keys: cs ? 'Mezerník' : 'Space',
      label: cs ? 'Přehrát / Pozastavit' : 'Play / Pause',
      context: cs ? 'Mimo textová pole a dialogy' : 'Outside text fields & dialogs',
    },
    {
      id: 'slots',
      keys: '1 / 2 / 3 / 4',
      label: cs ? 'Přepnout slot porovnání A / B / C / D' : 'Switch A / B / C / D comparison slot',
      context: cs ? 'Studio' : 'Studio',
    },
    {
      id: 'loop',
      keys: 'L',
      label: cs ? 'Zapnout / Vypnout smyčku přehrávání' : 'Toggle playback loop',
      context: cs ? 'Studio' : 'Studio',
    },
    {
      id: 'approve',
      keys: 'A',
      label: cs ? 'Označit / Zrušit výběr skladby (hvězdička)' : 'Toggle keep/star on selected take',
      context: cs ? 'Studio' : 'Studio',
    },
    {
      id: 'navigate-takes',
      keys: '↑ / ↓',
      label: cs ? 'Předchozí / Další skladba v projektu' : 'Previous / Next take in session',
      context: cs ? 'Studio' : 'Studio',
    },
    {
      id: 'escape',
      keys: 'Esc',
      label: cs ? 'Zavřít nejvyšší otevřený dialog nebo panel' : 'Close topmost dialog or panel',
      context: cs ? 'Všude' : 'Global',
    },
  ];
}
