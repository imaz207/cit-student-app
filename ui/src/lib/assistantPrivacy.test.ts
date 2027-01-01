import { describe, expect, it } from 'vitest';
import { privacyHint } from './assistantPrivacy';

describe('assistant privacy hint', () => {
  it('does not claim contact messages are hidden when they are included', () => {
    const hint = privacyHint(true, true);
    expect(hint.kind).toBe('ok');
    expect(hint.text).toContain('رسائل التواصل مشمولة بنصها الكامل');
    expect(hint.text).not.toContain('البيانات الشخصية مخفية');
  });

  it('states that contact messages are excluded by default', () => {
    const hint = privacyHint(true, false);
    expect(hint.text).toContain('رسائل التواصل غير مشمولة');
    expect(hint.text).toContain('رسائلك تُرسل كما تكتبها');
  });

  it('warns when structured identity redaction is disabled', () => {
    expect(privacyHint(false, false).kind).toBe('warn');
    expect(privacyHint(false, true).kind).toBe('warn');
  });
});
