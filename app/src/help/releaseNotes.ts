import type { Lang } from '../i18n/strings';

export interface BundledReleaseNote {
  version: string;
  date: string;
  highlights: string[];
}

const RELEASE_NOTES: Record<Lang, BundledReleaseNote[]> = {
  cs: [
    {
      version: '1.0.0',
      date: '2026-12-27',
      highlights: [
        'Lokální AI studio pro macOS, Windows a Linux s projekty, stromem verzí, porovnáváním A/B/C/D a porovnáním 2–4 modelů (včetně slepého testu).',
        'Odolná fronta generování s poctivým odhadem jednotek (lokální / kredity / BYOK neznámá), limitem na dávku a ochranou proti duplicitnímu účtování.',
        'Audio Studio & „Podobná skladba“: import WAV/MP3/FLAC/AAC/OGG (nedotčený originál, automatická detekce BPM a tóniny, blokace pro veřejnou knihovnu), dialog „Vygenerovat v podobném stylu“ s volnou délkou a vlastním tempem (i s přímou audio referencí u Local ACE-Step a RunPod), nedestruktivní editor na vzorek s Undo/Redo, Multitrack Mixer a export pro DAW.',
        '5 stylů EQ křivky & ovládání přehrávání: rozbalovací menu EQ (Horizon, Ribbon, Osc, Dual EQ, Jehly), 128bodové vyhlazené křivky s odlišnou barvou pro AI a import, samostatná tlačítka Play / Pause / Stop s živým časem a sjednocený 5sekční Inspektor s jedním polem Název.',
        'Lokální AI asistence: analýza BPM/tóniny/energie/sekcí (local_dsp_v1), Smart Cut (15/30/60 s), asistent masteringu s A/B náhledem a knihovna šablon bez tajných klíčů.',
        'Video Mix & časová osa videa: přesný 10–20s FFmpeg náhled s cache, více hudebních klipů, lokální detekce střihů a řeči a atomický export.',
        'Chytrá knihovna (kolekce, 1–5 hodnocení, štítky, uložené filtry, SHA-256 duplicity, hromadné tagy), přehled tvorby, koš s obnovou, přenositelná záloha .lsbackup.tar a kurátorské revize.',
        'Laboratoř 2.0 (detekce HW pro lokální modely, porovnání archivu a offline koncept pro LocalioBuzz), offline CS/EN nápověda a náhled bezpečné diagnostiky.',
      ],
    },
  ],
  en: [
    {
      version: '1.0.0',
      date: '2026-12-27',
      highlights: [
        'Local-first AI music studio for macOS, Windows, and Linux with sessions, Version Tree, A/B/C/D slots, and 2–4 model comparison (with Blind Mode).',
        'Durable generation queue with honest cost units (local / credits / BYOK unknown), batch credit cap, and restart double-billing protection.',
        'Audio Studio & Similar Style: WAV/MP3/FLAC/AAC/OGG import (untouched original, automatic BPM/key detection, blocked from public library), Generate in a Similar Style modal with custom length and tempo (transparent audio-to-audio ref on Local ACE-Step & RunPod), sample-accurate non-destructive editor with Undo/Redo, Multitrack Mixer, and DAW stem export.',
        '5 EQ waveform styles & playback controls: switchable EQ dropdown (Horizon, Ribbon, Osc, Dual EQ, Hairline), 128-point smooth curves with distinct AI vs. imported colors, explicit Play / Pause / Stop buttons with live elapsed time, and streamlined single-Title 5-section Inspector.',
        'Local AI assistance: BPM/key/energy/section analysis (local_dsp_v1), Smart Cut (15/30/60s), Mastering Assistant with loudness-matched A/B preview, and secret-free template library.',
        'Video Mix & multi-clip timeline: accurate 10–20s cached FFmpeg preview, local scene/speech analysis, local-first Music Cue Plan, and atomic export.',
        'Smart Library (collections, 1–5 ratings, color labels, saved filters, SHA-256 duplicates, bulk tags), Production Analytics, Trash with restore, portable .lsbackup.tar backup, and curator revisions.',
        'Labs 2.0 prototypes (hardware check for local models, archive conflict diff, and LocalioBuzz draft handoff), offline CS/EN Help Center, and privacy-safe diagnostics preview.',
      ],
    },
  ],
};

export function getBundledReleaseNotes(lang: Lang): BundledReleaseNote[] {
  return RELEASE_NOTES[lang] ?? RELEASE_NOTES.en;
}
