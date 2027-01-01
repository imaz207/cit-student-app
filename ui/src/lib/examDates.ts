// Shared exam date presentation used by the Exams screen and PDF export.

import {
  AR_MONTHS,
  countdownAr,
  daysUntilPortalDate,
  formatDateObj,
  parsePortalDate,
  weekdayAr,
} from './format';

export interface ExamDateParts {
  day: string;
  month: string;
  weekday: string;
  full: string;
}

export function examDateParts(exam: {
  date: string | null;
  weekday?: string | null;
}): ExamDateParts | null {
  const d = parsePortalDate(exam.date);
  if (!d) return null;
  return {
    day: String(d.getDate()),
    month: AR_MONTHS[d.getMonth()] ?? '',
    weekday: exam.weekday || weekdayAr(d),
    full: formatDateObj(d),
  };
}

export function examDaysLabel(exam: { date: string | null }): string {
  const days = daysUntilPortalDate(exam.date);
  if (days === null) return '';
  if (days < 0) return 'انتهى';
  return countdownAr(days);
}
