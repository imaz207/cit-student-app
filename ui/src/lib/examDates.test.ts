import { describe, expect, it } from 'vitest';
import { examDateParts, examDaysLabel } from './examDates';
import { textOrNum } from './format';

describe('shared formatting helpers', () => {
  it('parses portal exam dates consistently', () => {
    const parts = examDateParts({ date: '02/01/2027', weekday: 'السبت' });
    expect(parts).toMatchObject({ day: '2', weekday: 'السبت' });
    expect(parts?.month.length).toBeGreaterThan(0);
    expect(examDateParts({ date: 'bad' })).toBeNull();
  });

  it('labels past and future exams', () => {
    expect(examDaysLabel({ date: '01/01/2000' })).toBe('انتهى');
    expect(examDaysLabel({ date: null })).toBe('');
  });

  it('prefers text over the numeric fallback', () => {
    expect(textOrNum('  ', 12)).toBe('12');
    expect(textOrNum('نص', 12)).toBe('نص');
    expect(textOrNum('', null)).toBe('—');
  });
});
