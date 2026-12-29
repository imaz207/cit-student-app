// Pure helpers for the Ctrl+K quick search palette. Results are built only
// from data already cached in the app store — no extra network calls.

import { normalizeAr } from './format';
import type { Screen } from './stores/app.svelte';

export type SearchKind = 'screen' | 'course' | 'announcement' | 'action';

export type SearchAction =
  | { type: 'screen'; screen: Screen }
  | { type: 'course'; key: string }
  | { type: 'announcement'; id: number }
  | { type: 'action'; action: 'sync' | 'theme' | 'lock' | 'settings' };

export interface SearchResult {
  id: string;
  kind: SearchKind;
  title: string;
  subtitle: string;
  icon: string;
  score: number;
  action: SearchAction;
}

export interface SearchCourse {
  key: string;
  code: string;
  name: string;
}

export interface SearchAnnouncement {
  id: number;
  title: string;
  category: string;
  excerpt: string;
}

export interface SearchContext {
  screens: { screen: Screen; title: string }[];
  courses: SearchCourse[];
  announcements: SearchAnnouncement[];
  hasPin: boolean;
}

export const KIND_LABELS: Record<SearchKind, string> = {
  screen: 'شاشة',
  course: 'مقرر',
  announcement: 'إعلان',
  action: 'إجراء',
};

export function kindLabel(kind: SearchKind): string {
  return KIND_LABELS[kind] ?? kind;
}

/** Score how well `needle` (already normalised) matches `text`. */
function scoreText(needle: string, text: string, base = 1): number {
  const hay = normalizeAr(text);
  if (!hay || !needle) return 0;
  if (hay === needle) return base + 6;
  if (hay.startsWith(needle)) return base + 4;
  if (hay.split(/\s+/).some((word) => word.startsWith(needle))) return base + 3;
  if (hay.includes(needle)) return base + 2;
  return 0;
}

export function buildSearchResults(query: string, ctx: SearchContext): SearchResult[] {
  const q = normalizeAr(query);
  const out: SearchResult[] = [];

  // ---- screens
  for (const s of ctx.screens) {
    const score = q ? scoreText(q, s.title) : 2;
    if (!q || score > 0) {
      out.push({
        id: `screen:${s.screen}`,
        kind: 'screen',
        title: s.title,
        subtitle: 'الانتقال إلى الشاشة',
        icon: 'grid',
        score,
        action: { type: 'screen', screen: s.screen },
      });
    }
  }

  // ---- quick actions
  const actions: { id: 'sync' | 'theme' | 'lock' | 'settings'; title: string; subtitle: string; icon: string }[] = [
    { id: 'sync', title: 'تحديث البيانات من المنظومة', subtitle: 'إجراء', icon: 'refresh' },
    { id: 'theme', title: 'تبديل المظهر (فاتح / داكن)', subtitle: 'إجراء', icon: 'moon' },
    { id: 'settings', title: 'فتح الإعدادات', subtitle: 'إجراء', icon: 'settings' },
  ];
  if (ctx.hasPin) {
    actions.push({ id: 'lock', title: 'قفل التطبيق', subtitle: 'إجراء', icon: 'lock' });
  }
  for (const a of actions) {
    const score = q ? Math.max(scoreText(q, a.title, 1), scoreText(q, a.subtitle, 0)) : 1;
    if (!q || score > 0) {
      out.push({
        id: `action:${a.id}`,
        kind: 'action',
        title: a.title,
        subtitle: a.subtitle,
        icon: a.icon,
        score,
        action: { type: 'action', action: a.id },
      });
    }
  }

  // ---- courses
  if (ctx.courses.length > 0) {
    const matched: SearchResult[] = [];
    for (const c of ctx.courses) {
      const nameScore = q ? scoreText(q, c.name, 2) : 0;
      const codeScore = q ? scoreText(q, c.code, 2) : 0;
      const score = Math.max(nameScore, codeScore);
      if (q && score === 0) continue;
      matched.push({
        id: `course:${c.key}`,
        kind: 'course',
        title: c.name || c.code,
        subtitle: [c.code, 'فتح في المقررات'].filter(Boolean).join(' · '),
        icon: 'book',
        score: q ? score : 1,
        action: { type: 'course', key: c.key },
      });
    }
    matched.sort((a, b) => b.score - a.score);
    out.push(...matched.slice(0, q ? 6 : 3));
  }

  // ---- announcements
  if (ctx.announcements.length > 0) {
    const matched: SearchResult[] = [];
    for (const a of ctx.announcements) {
      const titleScore = q ? scoreText(q, a.title, 2) : 0;
      const catScore = q ? scoreText(q, a.category, 1) : 0;
      const exScore = q ? scoreText(q, a.excerpt, 0) : 0;
      const score = Math.max(titleScore, catScore, exScore);
      if (q && score === 0) continue;
      matched.push({
        id: `ann:${a.id}`,
        kind: 'announcement',
        title: a.title,
        subtitle: [a.category, 'عرض تفاصيل الإعلان'].filter(Boolean).join(' · '),
        icon: 'megaphone',
        score: q ? score : 1,
        action: { type: 'announcement', id: a.id },
      });
    }
    matched.sort((a, b) => b.score - a.score);
    out.push(...matched.slice(0, q ? 6 : 2));
  }

  // When searching, rank every group by score; with an empty query keep the
  // natural group order (screens, actions, courses, announcements).
  if (q) out.sort((a, b) => b.score - a.score);
  return out.slice(0, 16);
}
