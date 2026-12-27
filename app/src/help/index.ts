import type { Lang } from '../i18n/strings';
import { normalizeSearchText } from '../lib/actions';
import { CS_HELP_ARTICLES } from './cs/articles';
import { EN_HELP_ARTICLES } from './en/articles';
import type { HelpArticle, HelpTopicId } from './types';

export function listHelpArticles(lang: Lang): HelpArticle[] {
  return lang === 'cs' ? CS_HELP_ARTICLES : EN_HELP_ARTICLES;
}

export function getHelpArticle(
  id: HelpTopicId,
  lang: Lang,
): { article: HelpArticle; fallbackUsed: boolean } | null {
  const primary = listHelpArticles(lang).find((a) => a.id === id);
  if (primary) return { article: primary, fallbackUsed: false };
  const fallback = EN_HELP_ARTICLES.find((a) => a.id === id);
  if (fallback) return { article: fallback, fallbackUsed: lang !== 'en' };
  return null;
}

export function searchHelpArticles(query: string, lang: Lang): HelpArticle[] {
  const q = normalizeSearchText(query);
  const articles = listHelpArticles(lang);
  if (!q) return articles;

  const scored: Array<{ article: HelpArticle; score: number }> = [];
  for (const article of articles) {
    const title = normalizeSearchText(article.title);
    const summary = normalizeSearchText(article.summary);
    const synonyms = article.synonyms.map(normalizeSearchText);
    const body = normalizeSearchText(
      [article.goal, ...article.prerequisites, ...article.steps, ...article.troubleshooting].join(' '),
    );

    let score = 0;
    if (title === q) score += 100;
    else if (title.includes(q)) score += 60;
    if (synonyms.some((s) => s === q)) score += 55;
    else if (synonyms.some((s) => s.includes(q))) score += 35;
    if (summary.includes(q)) score += 25;
    if (body.includes(q)) score += 10;

    if (score > 0) scored.push({ article, score });
  }

  scored.sort((a, b) => b.score - a.score);
  return scored.map((s) => s.article);
}
