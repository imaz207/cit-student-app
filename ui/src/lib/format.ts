// Formatting helpers for Arabic (Libyan) dates, numbers and text.

export const AR_MONTHS = [
  'يناير',
  'فبراير',
  'مارس',
  'أبريل',
  'مايو',
  'يونيو',
  'يوليو',
  'أغسطس',
  'سبتمبر',
  'أكتوبر',
  'نوفمبر',
  'ديسمبر',
];

/** Indexed by `Date.getDay()`: 0 = Sunday. */
export const AR_WEEKDAYS = [
  'الأحد',
  'الاثنين',
  'الثلاثاء',
  'الأربعاء',
  'الخميس',
  'الجمعة',
  'السبت',
];

function pad2(n: number): string {
  return n < 10 ? `0${n}` : `${n}`;
}

export function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

export function today(): Date {
  return startOfDay(new Date());
}

/** Parse an ISO date `YYYY-MM-DD` as a local date. */
export function parseIsoDate(value: string | null | undefined): Date | null {
  if (!value) return null;
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})/.exec(value.trim());
  if (!m) return null;
  const year = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  const d = new Date(year, month - 1, day);
  if (d.getFullYear() !== year || d.getMonth() !== month - 1 || d.getDate() !== day) {
    return null;
  }
  return d;
}

/** Parse a portal date `dd/mm/yyyy` as a local date. */
export function parsePortalDate(value: string | null | undefined): Date | null {
  if (!value) return null;
  const m = /^(\d{1,2})\/(\d{1,2})\/(\d{4})/.exec(value.trim());
  if (!m) return null;
  const day = Number(m[1]);
  const month = Number(m[2]);
  const year = Number(m[3]);
  const d = new Date(year, month - 1, day);
  if (d.getFullYear() !== year || d.getMonth() !== month - 1 || d.getDate() !== day) {
    return null;
  }
  return d;
}

export function formatDateObj(d: Date): string {
  return `${d.getDate()} ${AR_MONTHS[d.getMonth()]} ${d.getFullYear()}`;
}

export function weekdayAr(d: Date): string {
  return AR_WEEKDAYS[d.getDay()];
}

/** `2026-09-01` -> `1 سبتمبر 2026` (returns the input when unparseable). */
export function formatIsoDate(value: string | null | undefined): string {
  const d = parseIsoDate(value);
  return d ? formatDateObj(d) : (value ?? '');
}

/** `02/01/2027` -> `2 يناير 2027` (returns the input when unparseable). */
export function formatPortalDate(value: string | null | undefined): string {
  const d = parsePortalDate(value);
  return d ? formatDateObj(d) : (value ?? '');
}

/** Whole days from `from` (default: today) until `date`. Negative if past. */
export function daysUntilDate(date: Date, from: Date = today()): number {
  const a = Date.UTC(date.getFullYear(), date.getMonth(), date.getDate());
  const b = Date.UTC(from.getFullYear(), from.getMonth(), from.getDate());
  return Math.round((a - b) / 86_400_000);
}

export function daysUntilPortalDate(value: string | null | undefined): number | null {
  const d = parsePortalDate(value);
  return d ? daysUntilDate(d) : null;
}

/** Mirrors the backend's Arabic countdown wording. */
export function countdownAr(days: number): string {
  if (days === 0) return 'اليوم';
  if (days === 1) return 'غداً';
  if (days === 2) return 'بعد يومين';
  if (days < 0) {
    const n = Math.abs(days);
    return `مضى ${n} ${n <= 10 ? 'أيام' : 'يوماً'}`;
  }
  return days <= 10 ? `بعد ${days} أيام` : `بعد ${days} يوماً`;
}

export function formatClock(ts: number): string {
  const d = new Date(ts * 1000);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/** `28 ديسمبر 2026، 14:32` */
export function formatDateTime(ts: number | null | undefined): string {
  if (!ts) return '—';
  const d = new Date(ts * 1000);
  return `${formatDateObj(d)}، ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/** Compact timestamp for lists: اليوم / أمس / 28 ديسمبر / 28/12/2026 */
export function formatRelativeShort(ts: number): string {
  const d = new Date(ts * 1000);
  const now = new Date();
  const diff = daysUntilDate(startOfDay(d), startOfDay(now));
  if (diff === 0) return 'اليوم';
  if (diff === -1) return 'أمس';
  if (d.getFullYear() === now.getFullYear()) {
    return `${d.getDate()} ${AR_MONTHS[d.getMonth()]}`;
  }
  return `${pad2(d.getDate())}/${pad2(d.getMonth() + 1)}/${d.getFullYear()}`;
}

/** Format a number without noisy floating point tails. */
/** Prefer non-empty text, falling back to a formatted number or an em dash. */
export function textOrNum(text: string, num: number | null | undefined): string {
  const t = (text ?? '').trim();
  if (t.length > 0) return t;
  return num === null || num === undefined ? '—' : fmtNum(num);
}

export function fmtNum(value: number | null | undefined, maxDigits = 2): string {
  if (value === null || value === undefined || Number.isNaN(value)) return '—';
  if (Number.isInteger(value)) return String(value);
  const rounded = Number(value.toFixed(maxDigits));
  return String(rounded);
}

export function fmtText(value: string | null | undefined, fallback = '—'): string {
  const v = (value ?? '').trim();
  return v.length > 0 ? v : fallback;
}

export function clampPercent(value: number | null | undefined): number {
  if (value === null || value === undefined || Number.isNaN(value)) return 0;
  return Math.max(0, Math.min(100, value));
}

/** Split a slot like `08:30 - 09:30` into its two parts. */
export function splitSlot(slot: string): [string, string] {
  const parts = slot.split(/\s*[-–—]\s*/);
  if (parts.length >= 2) return [parts[0], parts[1]];
  return [slot, ''];
}

export function splitLines(text: string | null | undefined): string[] {
  return (text ?? '')
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

/**
 * Dashboard text panels arrive as concatenated portal text
 * (`0%المنجزة: 0 من 21المتاحة للتنزيل: 10 | غير المتاحة: 11`). Split them into
 * readable lines for display and PDF output.
 */
export function formatPanelLines(text: string | null | undefined): string[] {
  let s = (text ?? '').trim();
  if (!s) return [];
  s = s.replace(/\s*\|\s*/g, '\n');
  s = s.replace(/(?=(?:خريف|ربيع|صيف)\s+\d{4}\/\d{2})/g, '\n');
  s = s.replace(
    /(?=(?:غير المتاحة|(?<!غير )المتاحة للتنزيل|(?<!غير )المتاحة:|المنجزة:|المقررات المتبقية:|المتبقية:))/g,
    '\n',
  );
  return s
    .split(/\n+/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

export type PlanStateKey = 'done' | 'open' | 'pending' | 'other';

/** Normalise the portal's plan row state (`done` / `open` / `pending`). */
export function planStateKey(state: string | null | undefined): PlanStateKey {
  const s = (state ?? '').trim().toLowerCase();
  if (s === 'done' || /(منجز|مكتمل|مجتاز|ناجح)/.test(s)) return 'done';
  if (s === 'open' || /(متاح|متوفر)/.test(s)) return 'open';
  if (s === 'pending' || /(غير متاح|مغلق|ممنوع|يتطلب)/.test(s)) return 'pending';
  return 'other';
}

export function planStateLabel(state: string | null | undefined): string {
  const k = planStateKey(state);
  if (k === 'done') return 'منجز';
  if (k === 'open') return 'متاح';
  if (k === 'pending') return 'غير متاح';
  return (state ?? '').trim() || '—';
}

export interface PlanAvailability {
  /** Arabic label to display. */
  text: string;
  /** Prerequisite course name when the portal marks the row with `*`. */
  requires: string | null;
  open: boolean;
}

/** Format the plan's availability cell (`متاح`, `*-رياضـة I`, ...). */
export function planAvailability(item: {
  availability?: string | null;
  state?: string | null;
}): PlanAvailability {
  const raw = (item.availability ?? '').trim();
  const cleaned = raw
    .replace(/^\*+\s*[-–—]?\s*/, '')
    .replace(/^[-–—]\s*/, '')
    .trim();
  if (raw.includes('*') && cleaned) {
    return { text: `يتطلب: ${cleaned}`, requires: cleaned, open: false };
  }
  const k = planStateKey(item.state);
  if (k === 'open' || /متاح|متوفر/.test(raw)) {
    return { text: raw || 'متاح', requires: null, open: true };
  }
  return { text: raw || '—', requires: null, open: false };
}

/** Arabic-tolerant normalisation (mirrors `normalize_ar` in cit-ai). */
export function normalizeAr(input: string): string {
  return input
    .replace(/[\u064B-\u0652\u0670\u0640]/g, '')
    .replace(/[أإآٱ]/g, 'ا')
    .replace(/[ىئ]/g, 'ي')
    .replace(/ؤ/g, 'و')
    .replace(/ة/g, 'ه')
    .replace(/[\u0660-\u0669]/g, (c) => String(c.charCodeAt(0) - 0x0660))
    .replace(/[\u06F0-\u06F9]/g, (c) => String(c.charCodeAt(0) - 0x06f0))
    .toLowerCase()
    .replace(/\s+/g, ' ')
    .trim();
}

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return '؟';
  if (parts.length === 1) return parts[0].slice(0, 2);
  return `${parts[0][0]}${parts[1][0]}`;
}

/** Short label for a section key. */
export const SECTION_LABELS: Record<string, string> = {
  dashboard: 'الرئيسية',
  timetable: 'جدول المحاضرات',
  exams: 'الامتحانات',
  courses: 'المقررات',
  transcript: 'كشف الدرجات',
  plan: 'الخطة الدراسية',
  contact: 'التواصل',
  result: 'النتيجة',
};

export const STATUS_LABELS: Record<string, string> = {
  fresh: 'محدّث',
  blocked: 'محجوب',
  unavailable: 'غير متاح',
  failed: 'فشل',
  running: 'قيد التحديث',
  pending: 'بانتظار',
};

export const ATTENDANCE_LABELS: Record<string, string> = {
  present: 'حاضر',
  absent: 'غائب',
  other: 'غير محدد',
};

export const TOOL_LABELS: Record<string, string> = {
  get_overview: 'نظرة عامة',
  get_timetable: 'جدول المحاضرات',
  get_exams: 'جدول الامتحانات',
  list_courses: 'قائمة المقررات',
  get_attendance: 'الحضور والغياب',
  get_lectures: 'المحاضرات',
  get_coursework: 'أعمال الفصل',
  get_transcript: 'كشف الدرجات',
  get_plan: 'الخطة الدراسية',
  get_today_briefing: 'ملخص اليوم',
  evaluate_absence: 'تقييم الحرمان',
  get_announcements: 'إعلانات الكلية',
  simulate_gpa: 'حساب المعدل المتوقع',
  get_contact_messages: 'رسائل التواصل',
  sync_now: 'تحديث البيانات من المنظومة',
  navigate: 'فتح شاشة',
};

/** Arabic label for an absence level (as emitted by cit-core). */
export const ABSENCE_LEVEL_LABELS: Record<string, string> = {
  safe: 'آمن',
  near: 'قريب من الحد',
  deprived: 'محروم',
  unknown: 'غير معروف',
};

/** Format a website date (`dd/mm/yyyy`) or ISO date for announcement cards. */
export function formatAnnouncementDate(
  dateText: string | null | undefined,
  publishedAt: string | null | undefined,
): string {
  const portal = formatPortalDate(dateText);
  if (portal) return portal;
  if (publishedAt) return formatIsoDate(publishedAt);
  return (dateText ?? '').trim();
}

const MODEL_WORDS: Record<string, string> = {
  gpt: 'GPT',
  deepseek: 'DeepSeek',
  claude: 'Claude',
  gemini: 'Gemini',
  qwen: 'Qwen',
  llama: 'Llama',
  mistral: 'Mistral',
  mixtral: 'Mixtral',
  kimi: 'Kimi',
  glm: 'GLM',
  grok: 'Grok',
  gemma: 'Gemma',
  phi: 'Phi',
  sonar: 'Sonar',
  oss: 'OSS',
  vl: 'VL',
  ai: 'AI',
  minimax: 'MiniMax',
  codestral: 'Codestral',
  pixtral: 'Pixtral',
  nemotron: 'Nemotron',
  command: 'Command',
  nova: 'Nova',
  granite: 'Granite',
  yi: 'Yi',
  instruct: 'Instruct',
  chat: 'Chat',
  coder: 'Coder',
  flash: 'Flash',
  pro: 'Pro',
  max: 'Max',
  plus: 'Plus',
  turbo: 'Turbo',
  mini: 'Mini',
  nano: 'Nano',
  lite: 'Lite',
  fast: 'Fast',
  ultra: 'Ultra',
  reasoning: 'Reasoning',
  preview: 'Preview',
  latest: 'Latest',
  thinking: 'Thinking',
  vision: 'Vision',
  r1: 'R1',
  '4o': '4o',
  o1: 'o1',
  o3: 'o3',
  o4: 'o4',
};

/**
 * Human-friendly display name for a model id, e.g.
 * `deepseek-v4.1-flash:free` -> `DeepSeek V4.1 Flash (مجاني)`.
 * Used in pickers so users see readable names instead of raw ids.
 */
export function modelDisplayName(id: string | null | undefined): string {
  const raw = (id ?? '').trim();
  if (!raw) return '—';
  const parts = raw.split('/');
  let name = parts[parts.length - 1];
  let free = false;
  const colon = name.indexOf(':');
  if (colon > 0) {
    const head = name.slice(0, colon);
    const suffix = name.slice(colon + 1).toLowerCase();
    if (suffix === 'free') {
      free = true;
      name = head;
    } else if (
      suffix === 'beta' ||
      suffix === 'latest' ||
      suffix === 'preview' ||
      suffix === 'cloud' ||
      suffix === 'nitro' ||
      suffix === 'exacto'
    ) {
      name = head;
    } else if (/^\d+(\.\d+)?b$/.test(suffix)) {
      name = `${head} ${suffix}`;
    } else {
      name = `${head} ${suffix}`;
    }
  }
  const tokens = name.split(/[-_\s]+/).filter(Boolean);
  const pretty = tokens.map((tok) => {
    const lower = tok.toLowerCase();
    if (MODEL_WORDS[lower]) return MODEL_WORDS[lower];
    const compact = /^([a-z]+)(\d.*)$/i.exec(tok);
    if (compact && MODEL_WORDS[compact[1].toLowerCase()]) {
      return MODEL_WORDS[compact[1].toLowerCase()] + compact[2];
    }
    if (/^v\d/i.test(tok)) return `V${tok.slice(1)}`;
    if (/^[a-z]\d+(\.\d+)?[a-z]?$/i.test(tok)) {
      const m = /^([a-z])(\d+.*)$/i.exec(tok);
      if (m) {
        const lead = m[1].toLowerCase();
        return lead === 'o' || lead === 'r' ? lower : lead.toUpperCase() + m[2];
      }
    }
    if (/^\d+(\.\d+)?[bkm]$/i.test(tok)) return tok.toUpperCase();
    if (/^\d/.test(tok)) return tok;
    return tok[0].toUpperCase() + tok.slice(1);
  });
  let out = pretty.join(' ');
  if (free) out += ' (مجاني)';
  return out || raw;
}
