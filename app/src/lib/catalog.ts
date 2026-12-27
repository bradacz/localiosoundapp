export type GenreId =
  | 'radio'
  | 'jazz'
  | 'rock'
  | 'pop'
  | 'melancholy'
  | 'cinematic'
  | 'electronic'
  | 'acoustic'
  | 'sport'
  | 'ambient'
  | 'lofi';

export interface GenreDef {
  id: GenreId;
  label: { en: string; cs: string };
  description: { en: string; cs: string };
}

export const LIBRARY_GENRES: GenreDef[] = [
  {
    id: 'radio',
    label: { en: 'Vintage Radio', cs: 'Staré rádio' },
    description: {
      en: 'Jazz, waltz and rockabilly with the sound of an old radio.',
      cs: 'Jazz, valčík a rockabilly se zvukem starého rozhlasového přijímače.',
    },
  },
  {
    id: 'jazz',
    label: { en: 'Jazz', cs: 'Jazz' },
    description: {
      en: 'From 1920s clarinet and Charleston to relaxed piano and saxophone.',
      cs: 'Od klarinetu a charlestonu 20. let po klidný klavír a saxofon.',
    },
  },
  {
    id: 'rock',
    label: { en: 'Rock', cs: 'Rock' },
    description: {
      en: 'Garage riffs, blues guitar and rolling surf rhythms.',
      cs: 'Garážové riffy, bluesová kytara a rytmus surf rocku.',
    },
  },
  {
    id: 'pop',
    label: { en: 'Pop', cs: 'Pop' },
    description: {
      en: 'Danceable disco bass, acoustic pop and eighties synths.',
      cs: 'Taneční disco basa, akustický pop a syntezátory 80. let.',
    },
  },
  {
    id: 'melancholy',
    label: { en: 'Melancholy', cs: 'Melancholie' },
    description: {
      en: 'Solo piano, slow strings and wistful electric guitar.',
      cs: 'Sólový klavír, pomalé smyčce a zasněná elektrická kytara.',
    },
  },
  {
    id: 'cinematic',
    label: { en: 'Cinematic', cs: 'Filmová' },
    description: {
      en: 'Tension builds, piano motifs, and decisive final chords for brand reveals.',
      cs: 'Gradace napětí, klavírní motivy a výrazné závěrečné akordy pro odhalení produktu.',
    },
  },
  {
    id: 'electronic',
    label: { en: 'Electronic', cs: 'Elektronika' },
    description: {
      en: 'Immediate synth hooks from second one for SaaS demos and app reels.',
      cs: 'Okamžitý elektronický motiv od první sekundy pro ukázky aplikací a produktů.',
    },
  },
  {
    id: 'acoustic',
    label: { en: 'Acoustic', cs: 'Akustická' },
    description: {
      en: 'Warm brushed grooves, Rhodes chords, and organic feel for cafes and retail.',
      cs: 'Teplý akustický základ, Rhodes akordy a příjemný rytmus pro gastro a lokální značky.',
    },
  },
  {
    id: 'sport',
    label: { en: 'Sport & Action', cs: 'Sport' },
    description: {
      en: 'High-energy 124–134 BPM drives built for fast cuts and outdoor motion.',
      cs: 'Silný rytmus 124–134 BPM od první vteřiny pro akční sestřihy a sport.',
    },
  },
  {
    id: 'ambient',
    label: { en: 'Ambient', cs: 'Ambient' },
    description: {
      en: 'Calm architectural dynamics with wide headroom for spoken walkthroughs.',
      cs: 'Klidná dynamika bez náhlých skoků s dostatkem prostoru pro komentář.',
    },
  },
  {
    id: 'lofi',
    label: { en: 'Lo-Fi', cs: 'Lo-Fi' },
    description: {
      en: 'Laid-back studio beats for behind-the-scenes, craft, and founder stories.',
      cs: 'Uvolněné studiové beaty pro zákulisní videa, řemeslo a příběhy značek.',
    },
  },
];

export function maxLyricWordsForDuration(durationSec: number): number {
  if (durationSec === 15) return 50;
  if (durationSec === 30) return 100;
  return Math.max(15, Math.min(2500, Math.round(durationSec * 3.4)));
}

export type PublicLibraryEligibility = 'eligible_for_public_library' | 'private_library_only';

const PUBLIC_LIBRARY_ELIGIBLE_PROVIDERS = new Set<string>([
  'localiosound-cloud',
  'byok:runpod-acestep',
  'local:acestep-mps',
  'local:acestep-mlx',
  'local:acestep-cuda',
  'local:comfyui-acestep',
  'byok:fal-acestep',
  'byok:replicate-acestep',
  'byok:lyria',
  'byok:stable-audio',
]);

export function providerPublicLibraryEligibility(providerOrigin: string): PublicLibraryEligibility {
  const normalized = typeof providerOrigin === 'string' ? providerOrigin.trim().toLowerCase() : '';
  return PUBLIC_LIBRARY_ELIGIBLE_PROVIDERS.has(normalized)
    ? 'eligible_for_public_library'
    : 'private_library_only';
}
