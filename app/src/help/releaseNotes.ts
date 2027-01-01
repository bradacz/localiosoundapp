import type { Lang } from '../i18n/strings';

export interface BundledReleaseNote {
  version: string;
  date: string;
  highlights: string[];
}

const RELEASE_NOTES: Record<Lang, BundledReleaseNote[]> = {
  cs: [
    {
      version: '1.2.1',
      date: '2027-01-01',
      highlights: [
        'Projektová záloha standardně vynechá hlasové studio. Před exportem lze zkontrolovat seznam souborů a velikost archivu.',
        'Mixér ověřuje práva všech slyšitelných stop. Přenosy vyžadují souhlas aktuálního účtu.',
        'Audioknihy a dabing nabízejí volbu jazyků, ochranu při přepisu, kontrolu chybějících vět a export videa v celé délce.',
        'Spolehlivější přepínání skladeb, obnovení fronty, smyčky videa, náhled masteringu a zpracování příkazů MCP.',
      ],
    },
    {
      version: '1.2.0',
      date: '2026-12-31',
      highlights: [
        'Voice Studio (Voice Lab, Audiobook Studio & Video Dabing · EN-first, CS-ready): lokální klonování lidských hlasů (nahrávka přes mikrofon s VU metrem nebo import WAV/MP3, 24 kHz mono příprava & SNR QA), povinný souhlas vlastníka hlasu (CONSENT_REQUIRED) a tvrdá blokace soukromých hlasů (voice:*) z veřejné knihovny.',
        'Audiobook Studio: import .txt / .md / .epub, rozdělení na kapitoly a věty, EN/CS textový normalizátor + Slovník výslovnosti, LLM Auto-Cast postav, Whisper STT QA (kontrola WER), přehrávání kapitoly a export ACX M4B s kapitolami (-20 LUFS), Podcast MP3 nebo Master WAV.',
        'Video Dabing Studio: 4krokový postup s Demucs/DSP separací M&E (hudba a efekty), Whisper STT + diarizací mluvčích, LLM zkrácením replik na stopáž (Isochrony), synchronizovaným poslechem (Original / Dub Only / Dub + M&E) a exportem MP4 s bezpečným atempo (0,88–1,15×).',
        'Lokální CLI Agenti jako Zero-API-Key Co-pilot (ve stylu T3 Code): automatická detekce přihlášených lokálních CLI (Google Antigravity `agy`, Gemini CLI `gemini`, Claude Code `claude`, OpenAI Codex `codex`) bez sdílení API klíčů a bez shell injection.',
        'Google Colab GPU integrace (pro Google AI Pro 200 Compute Units/měsíc): 1-klik export připravených .ipynb notebooků + ZIP pro Speaker Adapter a dávkový GPU render audioknih (Chatterbox / Kokoro) + 1-klik import checkpointů a WAV segmentů zpět do Studia (se Zip-Slip ochranou).',
        'Vestavěný AI Producent (tlačítko AI Agent v TopBar / ⌘K): kontextový chat napojený na vybraného CLI agenta nebo LLM s klikatelnými návrhy akcí (Style DNA, Composer prompt, Auto-Cast, pravidla výslovnosti, Colab export) — nikdy se nespouští bez potvrzení kliknutím.',
        'Holistický UI/UX redesign celého Studia (sjednocená Style DNA lišta, zjednodušený Composer, doménové záložky v AI Engine Hubu, světlý i tmavý režim), rozšíření MCP serveru na 24 nástrojů (+4 hlasové), Backup Manifest v2 (hudba + hlasy bez tajných klíčů) a lokální Python Voice Worker (voice-worker/server.py).',
      ],
    },
    {
      version: '1.1.0',
      date: '2026-12-27',
      highlights: [
        'Upgrade Google Lyria na Gemini API v1beta: podpora modelů Lyria 4 (45–300 s, vokály/texty a přímá audio reference), Lyria 3.5 (15–180 s), Lyria 3 Pro Preview a Lyria 3 Clip Preview (30 s) se zachováním zpětné kompatibility pro legacy Vertex AI (lyria-002).',
        'Živý test připojení pro Gemini API v1beta a oddělený odkaz na fakturaci (AI Studio vs. Cloud Console pro legacy Vertex).',
        'Delší skladby pro ostatní modely: zvýšené výchozí limity délky (ACE-Step/RunPod/ComfyUI 600 s, fal.ai/Replicate/Suno 480 s, Local CLI/Custom HTTP 1200 s) + volitelné pole „Max. délka skladby“ (10–1800 s) u každého range poskytovatele.',
        'Delší časové limity síťových požadavků a pollingu, rozšířené předvolby délek v Composeru, Podobné skladbě, porovnání modelů i šablonách a navýšený limit slov pro texty písní.',
        'Vestavěný lokální MCP server (Streamable HTTP + --mcp stdio) s 20 nástroji a 3 zdroji pro Codex, Antigravity a Claude (v Nastavení, ve výchozím stavu vypnutý, s Bearer tokenem v OS Keychainu, limitem variant a zákazem veřejného publikování i vysypání koše) + doprovodný balíček agent-plugin/.',
      ],
    },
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
      version: '1.2.1',
      date: '2027-01-01',
      highlights: [
        'Project backups exclude Voice Studio by default. Review files and archive size before export.',
        'Mixes retain restrictions from all audible tracks. Upload retries require consent from the current account.',
        'Audiobooks and dubbing now include language selection, safer imports, missing speech checks and full-length video output.',
        'Improved playback switching, queue resume, video looping, mastering previews and MCP request handling.',
      ],
    },
    {
      version: '1.2.0',
      date: '2026-12-31',
      highlights: [
        'Voice Studio (Voice Lab, Audiobook Studio & Video Dubbing · EN-first, CS-ready): local zero-shot voice cloning (live mic recording with VU meter or WAV/MP3 upload, 24 kHz mono prep & SNR QA), mandatory voice owner consent (CONSENT_REQUIRED), and hard blocking of private voices (voice:*) from public catalog publishing.',
        'Audiobook Studio: .txt / .md / .epub import, chapter & sentence chunking, EN/CS text normalization + Pronunciation Dictionary, LLM Auto-Cast, Whisper STT QA (WER verification), chapter playback, and ACX M4B export with chapters (-20 LUFS), Podcast MP3, or Master WAV.',
        'Video Dubbing Studio: 4-step workflow with Demucs/DSP M&E (Music & Effects) stem separation, Whisper STT + speaker diarization, LLM Isochrony slot shortening, synced Original / Dub Only / Dub + M&E monitoring, and MP4 export with clamped atempo (0.88–1.15x).',
        'Local Subscription CLI Agents (Zero-API-Key Co-pilot): auto-detects locally signed-in Google Antigravity (`agy`), Gemini CLI (`gemini`), Claude Code (`claude`), and OpenAI Codex (`codex`) CLIs directly without shell injection or extra API keys.',
        'Google Colab GPU Workflows (for Google AI Pro Compute Units): 1-click export of ready-to-run .ipynb notebooks + ZIP bundles for Speaker Adapters and batch GPU Audiobook rendering (Chatterbox / Kokoro) + 1-click checkpoint & WAV import back into Studio (with pre-flight Zip-Slip validation).',
        'Built-in AI Producer Agent (`AI Agent` button in TopBar / ⌘K): context-aware chat powered by your chosen CLI Agent or LLM proposing clickable Studio actions (Style DNA, Music Composer prompts, Auto-Cast, pronunciation rules, Colab exports) — never runs without your click.',
        'Holistic Studio UI/UX redesign (merged Style DNA bar, streamlined 2-row Composer, tabbed AI Engine Hub, Dark & Light teal tokens), MCP server expanded to 24 tools (+4 voice tools), Backup Manifest v2 (music + voices without secrets), and companion Python Voice Worker (voice-worker/server.py).',
      ],
    },
    {
      version: '1.1.0',
      date: '2026-12-27',
      highlights: [
        'Upgraded Google Lyria to Gemini API v1beta: supports Lyria 4 (45–300s, vocals/lyrics & direct audio reference), Lyria 3.5 (15–180s), Lyria 3 Pro Preview, and Lyria 3 Clip Preview (30s), keeping backward compatibility for legacy Vertex AI (lyria-002).',
        'Live connection check for Gemini API v1beta and accurate billing links (AI Studio vs. Cloud Console for legacy Vertex).',
        'Longer tracks across other models: raised default max durations (ACE-Step/RunPod/ComfyUI 600s, fal.ai/Replicate/Suno 480s, Local CLI/Custom HTTP 1200s) plus optional per-provider max duration override (10–1800s).',
        'Extended request/polling timeouts, expanded duration presets in Composer, Similar Style, Model Compare, and Templates, and raised lyric word cap for full-length songs.',
        'Built-in local MCP server (Streamable HTTP + --mcp stdio) exposing 20 tools and 3 resources for Codex, Antigravity, and Claude (in Settings, disabled by default, OS Keychain Bearer token, variant cap, and hard exclusion of public publishing and Trash emptying) plus companion agent-plugin/ pack.',
      ],
    },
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
