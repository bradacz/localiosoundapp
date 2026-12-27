import type { Lang } from '../i18n/strings';

export type PublishStatusTone = 'private' | 'pending' | 'public' | 'rejected';

export interface PublishStatusDisplay {
  label: string;
  shortLabel: string;
  tone: PublishStatusTone;
}

export function describePublishStatus(args: {
  review_status?: string | null;
  published_visibility?: string | null;
  lang: Lang;
  unverified?: boolean;
}): PublishStatusDisplay {
  const { review_status, published_visibility, lang, unverified = false } = args;
  let tone: PublishStatusTone;
  let label: string;
  let shortLabel: string;

  if (review_status === 'pending_review') {
    tone = 'pending';
    label = lang === 'cs' ? 'Čeká na schválení' : 'Pending Review';
    shortLabel = lang === 'cs' ? '⏳ Čeká' : '⏳ Pending';
  } else if (review_status === 'revoked') {
    tone = 'rejected';
    label = lang === 'cs' ? 'Odvoláno' : 'Revoked';
    shortLabel = lang === 'cs' ? '⊘ Odvoláno' : '⊘ Revoked';
  } else if (review_status === 'rejected') {
    tone = 'rejected';
    label = lang === 'cs' ? 'Zamítnuto' : 'Rejected';
    shortLabel = lang === 'cs' ? '✕ Zamítnuto' : '✕ Rejected';
  } else if (published_visibility === 'social_library') {
    tone = 'public';
    label = lang === 'cs' ? 'Veřejná knihovna' : 'Public Library';
    shortLabel = lang === 'cs' ? '✓ Veřejné' : '✓ Public';
  } else {
    tone = 'private';
    label = lang === 'cs' ? 'Soukromá knihovna' : 'Private Library';
    shortLabel = lang === 'cs' ? '✓ Soukromé' : '✓ Private';
  }

  if (unverified) {
    label = lang === 'cs' ? `${label} (neověřeno)` : `${label} (unverified)`;
    shortLabel = `${shortLabel} ?`;
  }

  return { label, shortLabel, tone };
}

export function isCuratorMetadataOwnedByAccount(
  entity:
    | { published_track_id?: string | null; verified_account_id?: string | null }
    | null
    | undefined,
  currentAccountId: string | null | undefined,
  isUnverified: boolean,
): boolean {
  if (!entity?.published_track_id || !currentAccountId) return false;
  if (entity.verified_account_id) {
    return entity.verified_account_id === currentAccountId;
  }
  // Legacy records without verified_account_id are shown only when freshly verified in this session
  return !isUnverified;
}

export function publishStatusBadgeClasses(tone: PublishStatusTone): string {
  switch (tone) {
    case 'pending':
      return 'bg-amber-500/15 text-amber-300';
    case 'rejected':
      return 'bg-rose-500/15 text-rose-300';
    case 'public':
      return 'bg-emerald-500/15 text-emerald-300';
    case 'private':
    default:
      return 'bg-sky-500/15 text-sky-300';
  }
}
