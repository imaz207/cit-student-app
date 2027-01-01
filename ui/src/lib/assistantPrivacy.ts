// Shared wording for the assistant privacy indicator. Kept in a pure helper so
// the four settings combinations are covered by unit tests.

export interface PrivacyHint {
  kind: 'ok' | 'warn';
  text: string;
}

export function privacyHint(redactPersonal: boolean, includeContact: boolean): PrivacyHint {
  if (!redactPersonal) {
    return {
      kind: 'warn',
      text: 'إخفاء حقول الهوية متوقف — تُرسل بياناتك ورسائل التواصل وفق إعداداتك.',
    };
  }
  if (includeContact) {
    return {
      kind: 'ok',
      text: 'حقول الهوية المنظّمة مخفية — رسائل التواصل مشمولة بنصها الكامل.',
    };
  }
  return {
    kind: 'ok',
    text: 'حقول الهوية المنظّمة مخفية، ورسائل التواصل غير مشمولة. رسائلك تُرسل كما تكتبها.',
  };
}
