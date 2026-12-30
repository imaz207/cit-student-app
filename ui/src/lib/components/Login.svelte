<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../stores/app.svelte';
  import { SECTION_KEYS, type AccountRecord } from '../types';
  import { SECTION_LABELS, formatRelativeShort, initials } from '../format';
  import Icon from './Icon.svelte';

  let studentId = $state('');
  let password = $state('');
  let showPassword = $state(false);
  let formError = $state<string | null>(null);
  let forgetId = $state<string | null>(null);
  let savedBusyId = $state<string | null>(null);
  let sidInput = $state<HTMLInputElement | null>(null);

  onMount(() => {
    if (!app.loginRunning) sidInput?.focus();
  });

  const runningSection = $derived(app.runningSection);
  const doneCount = $derived(app.completedSections);

  function sectionState(key: string): 'pending' | 'running' | 'done' | 'error' {
    const l = app.live[key];
    if (!l) return 'pending';
    if (l.state === 'running') return 'running';
    return l.outcome?.kind === 'fresh' ? 'done' : 'error';
  }

  async function submit(event?: SubmitEvent): Promise<void> {
    event?.preventDefault();
    if (app.loginRunning) return;
    formError = null;
    if (!studentId.trim()) {
      formError = 'أدخل رقم القيد أولاً.';
      return;
    }
    if (!password) {
      formError = 'أدخل كلمة المرور.';
      return;
    }
    const ok = await app.login(studentId, password);
    if (ok) {
      password = '';
    }
  }

  async function loginSaved(acc: AccountRecord): Promise<void> {
    if (app.loginRunning) return;
    formError = null;
    savedBusyId = acc.accountId;
    try {
      const ok = await app.loginSaved(acc.accountId);
      if (ok) password = '';
    } finally {
      savedBusyId = null;
    }
  }

  async function forget(accountId: string): Promise<void> {
    const ok = await app.forgetAccount(accountId);
    if (ok) forgetId = null;
  }
</script>

<div class="login">
  <div class="login-bg" aria-hidden="true">
    <div class="glow glow-1"></div>
    <div class="glow glow-2"></div>
  </div>

  <div class="login-wrap">
    <div class="login-hero">
      <img class="hero-logo" src="/logo.png" alt="" />
      <div class="hero-title">تطبيق الطالب</div>
      <div class="hero-sub">كلية التقنية الصناعية — مصراتة</div>
      <p class="hero-text">
        بوابة خفيفة وسريعة تجمع بياناتك الدراسية من منظومة الكلية في مكان واحد، تعمل دون اتصال
        بآخر نسخة محفوظة، مع مساعد ذكي يقرأ بياناتك ويجيبك عنها.
      </p>
      <ul class="hero-points">
        <li><Icon name="check" size={16} /> تسجيل دخول تلقائي في كل مرة</li>
        <li><Icon name="check" size={16} /> الجدول والامتحانات والمقررات والدرجات</li>
        <li><Icon name="check" size={16} /> مساعد ذكي بمفتاحك الخاص</li>
      </ul>
    </div>

    <form class="login-card" onsubmit={submit} novalidate>
      <div class="lc-head">
        <div class="lc-icon"><Icon name="cap" size={22} /></div>
        <div>
          <h1>تسجيل الدخول</h1>
          <p>استخدم رقم القيد وكلمة المرور الخاصة بمنظومة الكلية.</p>
        </div>
      </div>

      <div class="field">
        <label class="label" for="login-sid">رقم القيد</label>
        <div class="input-wrap">
          <span class="input-ic"><Icon name="user" size={17} /></span>
          <input
            id="login-sid"
            class="input with-icon login-input"
            type="text"
            inputmode="numeric"
            autocomplete="username"
            placeholder="اكتب رقم القيد"
            bind:value={studentId}
            bind:this={sidInput}
            disabled={app.loginRunning}
          />
        </div>
      </div>

      <div class="field">
        <label class="label" for="login-pass">كلمة المرور</label>
        <div class="input-wrap">
          <span class="input-ic"><Icon name="lock" size={17} /></span>
          <input
            id="login-pass"
            class="input with-icon with-action login-input"
            type={showPassword ? 'text' : 'password'}
            autocomplete="current-password"
            placeholder="اكتب كلمة المرور"
            bind:value={password}
            disabled={app.loginRunning}
          />
          <button
            type="button"
            class="input-action"
            onclick={() => (showPassword = !showPassword)}
            aria-label={showPassword ? 'إخفاء كلمة المرور' : 'إظهار كلمة المرور'}
            title={showPassword ? 'إخفاء كلمة المرور' : 'إظهار كلمة المرور'}
          >
            <Icon name={showPassword ? 'eye-off' : 'eye'} size={17} />
          </button>
        </div>
      </div>

      {#if app.loginError}
        <div class="alert alert-danger" role="alert">
          <Icon name="alert" size={17} />
          <span>{app.loginError}</span>
        </div>
      {/if}
      {#if formError}
        <div class="alert alert-danger" role="alert">
          <Icon name="alert" size={17} />
          <span>{formError}</span>
        </div>
      {/if}

      {#if app.loginRunning}
        <div class="progress-box">
          <div class="pb-head">
            <span class="row">
              <span class="spinner spinner-sm"></span>
              جارٍ جلب بياناتك من المنظومة…
            </span>
            <span class="num">{doneCount} / {SECTION_KEYS.length}</span>
          </div>
          <div class="progress">
            <div
              class="progress-bar"
              style="width: {Math.round((doneCount / SECTION_KEYS.length) * 100)}%"
            ></div>
          </div>
          <div class="sec-chips">
            {#each SECTION_KEYS as key (key)}
              {let st = $derived(sectionState(key))}
              <span
                class={{ 'sec-chip': true, 'is-pending': st === 'pending', 'is-running': st === 'running', 'is-done': st === 'done', 'is-error': st === 'error' }}
              >
                {#if st === 'running'}
                  <span class="spinner" style="width: 10px; height: 10px; border-width: 1.5px;"></span>
                {:else if st === 'done'}
                  <Icon name="check" size={12} />
                {:else if st === 'error'}
                  <Icon name="alert" size={12} />
                {/if}
                {SECTION_LABELS[key] ?? key}
              </span>
            {/each}
          </div>
        </div>
      {/if}

      <button type="submit" class="btn btn-primary btn-lg login-btn" disabled={app.loginRunning}>
        {#if app.loginRunning}
          <span class="spinner spinner-sm"></span>
          {runningSection ? `جارٍ جلب ${SECTION_LABELS[runningSection] ?? runningSection}…` : 'جارٍ تسجيل الدخول…'}
        {:else}
          <span class="flip"><Icon name="arrow-right" size={18} /></span>
          تسجيل الدخول
        {/if}
      </button>

      <p class="security-note">
        <Icon name="shield" size={15} />
        <span>
          تُحفظ بيانات الدخول مشفّرة في
          {app.isAndroid ? 'تخزين مشفّر بمفتاح Android Keystore' : 'Windows Credential Manager'} على
          هذا الجهاز فقط، ولا تُرسل إلا إلى موقع الكلية الرسمي.
        </span>
      </p>

      {#if app.savedAccounts.length > 0 && !app.loginRunning}
        <div class="saved">
          <div class="saved-title">حسابات محفوظة على هذا الجهاز</div>
          {#each app.savedAccounts as acc (acc.accountId)}
            <div class="saved-row">
              <button
                type="button"
                class="saved-main"
                onclick={() => loginSaved(acc)}
                disabled={app.loginRunning}
                title="الدخول بهذا الحساب"
              >
                <span class="saved-avatar">{initials(acc.displayName || acc.studentId)}</span>
                <span class="saved-info">
                  <span class="saved-name">{acc.displayName || 'حساب طالب'}</span>
                  <span class="saved-meta">
                    رقم القيد {acc.studentId} • آخر استخدام {formatRelativeShort(acc.lastUsedAt)}
                  </span>
                </span>
                {#if savedBusyId === acc.accountId && app.loginRunning}
                  <span class="spinner spinner-sm saved-go"></span>
                {:else}
                  <span class="saved-go" aria-hidden="true"><Icon name="chevron-left" size={17} /></span>
                {/if}
              </button>
              {#if forgetId === acc.accountId}
                <span class="saved-confirm">
                  <button type="button" class="btn btn-danger btn-sm" onclick={() => forget(acc.accountId)}>
                    حذف
                  </button>
                  <button type="button" class="btn btn-ghost btn-sm" onclick={() => (forgetId = null)}>
                    إلغاء
                  </button>
                </span>
              {:else}
                <button
                  type="button"
                  class="btn btn-ghost btn-sm btn-icon saved-del"
                  onclick={() => (forgetId = acc.accountId)}
                  title="حذف الحساب وبياناته من الجهاز"
                  aria-label="حذف الحساب من الجهاز"
                  disabled={app.loginRunning}
                >
                  <Icon name="trash" size={15} />
                </button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </form>
  </div>
</div>

<style>
  .login {
    position: relative;
    height: 100%;
    overflow-y: auto;
    display: flex;
    background: var(--login-bg);
    color: var(--text);
  }
  .login-bg {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .glow {
    position: absolute;
    border-radius: 50%;
    pointer-events: none;
  }
  .glow-1 {
    width: 560px;
    height: 560px;
    top: -220px;
    inset-inline-start: -160px;
    background: radial-gradient(circle, var(--login-glow-1), transparent 65%);
  }
  .glow-2 {
    width: 520px;
    height: 520px;
    bottom: -220px;
    inset-inline-end: -140px;
    background: radial-gradient(circle, var(--login-glow-2), transparent 65%);
  }

  .login-wrap {
    position: relative;
    z-index: 1;
    margin: auto;
    width: 100%;
    max-width: 1120px;
    padding: 40px 48px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 452px);
    gap: 56px;
    align-items: center;
  }

  .login-hero {
    min-width: 0;
  }
  .hero-logo {
    width: 68px;
    height: 68px;
    border-radius: 19px;
    box-shadow: 0 18px 44px -16px rgba(251, 146, 60, 0.75);
  }
  .hero-title {
    margin-top: 18px;
    font-size: 34px;
    font-weight: 800;
    line-height: 1.3;
    letter-spacing: 0;
    color: var(--text);
  }
  .hero-sub {
    font-size: 15.5px;
    font-weight: 600;
    color: var(--accent);
    margin-top: 2px;
  }
  .hero-text {
    margin-top: 16px;
    max-width: 430px;
    font-size: 14.5px;
    line-height: 1.95;
    color: var(--text-muted);
  }
  .hero-points {
    list-style: none;
    margin: 22px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: 13.5px;
    color: var(--text);
  }
  .hero-points li {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .hero-points :global(.icon) {
    color: var(--accent);
    flex: none;
  }

  .login-card {
    background: var(--bg-elevated);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 22px;
    padding: 28px 26px 22px;
    box-shadow: var(--shadow-lg);
    display: flex;
    flex-direction: column;
    gap: 15px;
  }
  .lc-head {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 2px;
  }
  .lc-icon {
    flex: none;
    width: 46px;
    height: 46px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
    box-shadow: 0 10px 22px -10px rgba(217, 82, 10, 0.7);
  }
  .lc-head h1 {
    font-size: 20px;
    font-weight: 800;
    line-height: 1.35;
  }
  .lc-head p {
    font-size: 12.5px;
    color: var(--text-muted);
    line-height: 1.6;
  }

  .input-wrap {
    position: relative;
  }
  .input-ic {
    position: absolute;
    inset-inline-start: 12px;
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    color: var(--text-faint);
    pointer-events: none;
  }
  .login-input {
    height: 44px;
  }
  .with-icon {
    padding-inline-start: 38px;
  }
  .with-action {
    padding-inline-end: 42px;
  }
  .input-action {
    position: absolute;
    inset-inline-end: 7px;
    top: 50%;
    transform: translateY(-50%);
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
  }
  .input-action:hover {
    background: var(--bg-soft);
    color: var(--text);
  }

  .alert {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 11px;
    font-size: 13px;
    line-height: 1.7;
  }
  .alert :global(.icon) {
    flex: none;
    margin-top: 3px;
  }
  .alert-danger {
    background: var(--danger-soft);
    color: var(--danger);
  }

  .progress-box {
    display: flex;
    flex-direction: column;
    gap: 9px;
    padding: 12px;
    border-radius: 12px;
    background: var(--bg-soft);
  }
  .pb-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .sec-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .sec-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg-elevated);
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
    line-height: 1.7;
  }
  .sec-chip.is-pending {
    opacity: 0.62;
  }
  .sec-chip.is-running {
    background: var(--accent-soft);
    border-color: transparent;
    color: var(--accent);
  }
  .sec-chip.is-done {
    background: var(--success-soft);
    border-color: transparent;
    color: var(--success);
  }
  .sec-chip.is-error {
    background: var(--warn-soft);
    border-color: transparent;
    color: var(--warn);
  }

  .login-btn {
    width: 100%;
    margin-top: 2px;
  }
  .flip {
    display: inline-flex;
    transform: scaleX(-1);
  }

  .security-note {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    font-size: 11.5px;
    line-height: 1.75;
    color: var(--text-faint);
  }
  .security-note :global(.icon) {
    flex: none;
    margin-top: 3px;
    color: var(--success);
  }

  .saved {
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding-top: 12px;
    border-top: 1px dashed var(--border);
  }
  .saved-title {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text-muted);
  }
  .saved-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    padding: 4px;
    border-radius: 12px;
    background: var(--bg-soft);
    border: 1px solid transparent;
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease;
  }
  .saved-row:hover {
    border-color: color-mix(in srgb, var(--accent) 35%, transparent);
    background: var(--accent-soft);
  }
  .saved-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 7px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: inherit;
    text-align: start;
    cursor: pointer;
    transition: background-color 0.15s ease;
  }
  .saved-main:hover:not(:disabled) .saved-go {
    color: var(--accent);
    transform: translateX(-2px);
  }
  .saved-main:disabled {
    cursor: default;
    opacity: 0.7;
  }
  .saved-avatar {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
    font-size: 12px;
    font-weight: 700;
  }
  .saved-info {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.5;
  }
  .saved-name {
    font-size: 13px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .saved-meta {
    font-size: 11px;
    color: var(--text-faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .saved-go {
    flex: none;
    display: inline-flex;
    color: var(--text-faint);
    transition:
      color 0.15s ease,
      transform 0.15s ease;
  }
  .saved-del {
    flex: none;
  }
  .saved-confirm {
    flex: none;
    display: flex;
    gap: 4px;
  }

  @media (max-width: 900px) {
    .login-wrap {
      grid-template-columns: minmax(0, 1fr);
      max-width: 480px;
      padding: 28px 20px;
    }
    .login-hero {
      display: none;
    }
  }
</style>
