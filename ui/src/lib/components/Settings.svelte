<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, toApiError } from '../api';
  import { app, UI_SCALE_OPTIONS } from '../stores/app.svelte';
  import {
    SECTION_LABELS,
    STATUS_LABELS,
    fmtText,
    formatDateTime,
    fmtNum,
    initials,
  } from '../format';
  import { SECTION_KEYS } from '../types';
  import type { Note } from '../stores/aiSettingsDraft.svelte';
  import Icon from './Icon.svelte';
  import SettingsAssistant from './SettingsAssistant.svelte';
  import SettingsPin from './SettingsPin.svelte';
  import SettingsReminders from './SettingsReminders.svelte';

  // --------------------------------------------------------------- account

  let confirmLogout = $state(false);
  let confirmForget = $state(false);
  let accountBusy = $state(false);

  const sectionRows = $derived(
    SECTION_KEYS.map((key) => {
      const st = app.sectionStatus(key);
      return { key, label: SECTION_LABELS[key] ?? key, kind: st.kind, message: st.message };
    }),
  );

  function statusLabel(kind: string): string {
    if (kind === 'unknown') return 'بانتظار التحديث';
    return STATUS_LABELS[kind] ?? kind;
  }

  function statusChipClass(kind: string): string {
    if (kind === 'fresh') return 'chip-success';
    if (kind === 'failed') return 'chip-danger';
    if (kind === 'blocked' || kind === 'unavailable') return 'chip-warn';
    if (kind === 'running') return 'chip-accent';
    return '';
  }

  // ------------------------------------------------------------------ init

  interface SettingsSection {
    key: string;
    title: string;
    desc: string;
    icon: string;
  }

  const SECTIONS: SettingsSection[] = [
    { key: 'account', title: 'الحساب والبيانات', desc: 'المزامنة والحساب المحفوظ وتسجيل الخروج', icon: 'user' },
    { key: 'appearance', title: 'المظهر', desc: 'الوضع، حجم الواجهة، الصورة الشخصية، والتحقق من التحديثات', icon: 'moon' },
    { key: 'study', title: 'الدراسة والحرمان', desc: 'حد الحرمان وطريقة حساب الغياب', icon: 'percent' },
    { key: 'reminders', title: 'التنبيهات والتذكيرات', desc: 'تذكير المحاضرات والامتحانات والإعلانات', icon: 'bell' },
    { key: 'pin', title: 'قفل التطبيق برمز PIN', desc: 'حماية التطبيق برمز سري محلي', icon: 'lock' },
    { key: 'assistant', title: 'المساعد الذكي', desc: 'المزوّد والمفتاح والموديل والأدوات', icon: 'sparkles' },
    { key: 'privacy', title: 'الخصوصية والأمان', desc: 'كيف تُحفظ بياناتك وما الذي يُرسل', icon: 'shield' },
  ];

  let activeSection = $state<string | null>(null);
  const activeSectionMeta = $derived(SECTIONS.find((s) => s.key === activeSection) ?? null);

  function scrollContentTop(): void {
    void tick().then(() => {
      document.querySelector<HTMLElement>('.content')?.scrollTo({ top: 0 });
    });
  }

  function openSection(key: string): void {
    activeSection = key;
    scrollContentTop();
  }

  function closeSection(): void {
    activeSection = null;
    scrollContentTop();
  }

  onMount(() => {
    const onBack = (e: Event): void => {
      if (app.isMobile && activeSection !== null) {
        e.preventDefault();
        closeSection();
      }
    };
    window.addEventListener('cit-back', onBack);
    return () => window.removeEventListener('cit-back', onBack);
  });

  // ------------------------------------------------------------ account UI

  async function doLogout(): Promise<void> {
    if (accountBusy) return;
    accountBusy = true;
    try {
      await app.logout();
    } finally {
      accountBusy = false;
    }
  }

  async function doForget(): Promise<void> {
    if (accountBusy || !app.accountId) return;
    accountBusy = true;
    try {
      await app.forgetAccount(app.accountId);
    } finally {
      accountBusy = false;
    }
  }

  // -------------------------------------------------------- study / absence

  let thresholdInput = $state('');
  let thresholdSynced = -1;
  let thresholdSaving = $state(false);
  let thresholdNote = $state<Note | null>(null);

  $effect(() => {
    const current = app.study.absenceThreshold;
    if (current !== thresholdSynced) {
      thresholdSynced = current;
      thresholdInput = String(current);
    }
  });

  const parsedThreshold = $derived(Number(String(thresholdInput).replace(',', '.')));
  const thresholdValid = $derived(
    Number.isFinite(parsedThreshold) && parsedThreshold > 0 && parsedThreshold <= 100,
  );
  const thresholdDirty = $derived(
    thresholdValid && Math.abs(parsedThreshold - app.study.absenceThreshold) > 1e-9,
  );

  async function saveThreshold(): Promise<void> {
    if (thresholdSaving || !thresholdValid) return;
    thresholdSaving = true;
    thresholdNote = null;
    try {
      const saved = await app.setAbsenceThreshold(parsedThreshold);
      if (!saved || app.locked) return;
      thresholdNote = { ok: true, text: 'تم حفظ حد الحرمان وإعادة تقييم المقررات.' };
      app.toast('success', 'تم حفظ حد الحرمان.');
    } catch (e) {
      if (!app.locked) thresholdNote = { ok: false, text: toApiError(e).message };
    } finally {
      thresholdSaving = false;
    }
  }


  // ---------------------------------------------------------------- feedback

  let feedbackBusy = $state(false);

  async function openFeedback(): Promise<void> {
    if (feedbackBusy) return;
    feedbackBusy = true;
    try {
      await api.openFeedback();
    } catch (e) {
      if (!app.locked) app.toast('error', toApiError(e).message, 6000);
    } finally {
      feedbackBusy = false;
    }
  }
</script>

<div class="page settings-page">
  {#if app.isMobile}
    <div class="settings-mobile-head">
      {#if activeSectionMeta}
        <button type="button" class="set-back" onclick={closeSection}>
          <Icon name="arrow-right" size={19} />
          <span>الإعدادات</span>
        </button>
        <h1 class="set-page-title">{activeSectionMeta.title}</h1>
      {:else}
        <div class="set-home-title">
          <span class="set-home-ic"><Icon name="settings" size={20} /></span>
          <div>
            <h1>الإعدادات</h1>
            <p>{app.studentName || 'تطبيق الطالب'}</p>
          </div>
        </div>
        <div class="settings-menu">
          {#each SECTIONS as s (s.key)}
            <button type="button" class="settings-row" onclick={() => openSection(s.key)}>
              <span class="settings-row-ic"><Icon name={s.icon} size={20} /></span>
              <span class="settings-row-text">
                <span class="settings-row-title">{s.title}</span>
                <span class="settings-row-desc">{s.desc}</span>
              </span>
              <span class="settings-row-arrow"><Icon name="chevron-left" size={18} /></span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <!-- ================================================================ account -->
  <section class={{ card: true, 'settings-section': true, active: activeSection === 'account' }}>
    <div class="card-head">
      <div class="card-title"><Icon name="user" size={18} /> الحساب والبيانات</div>
      <button
        type="button"
        class="btn btn-outline btn-sm"
        onclick={() => app.syncNow({ manual: true })}
        disabled={app.syncRunning}
      >
        {#if app.syncRunning}
          <span class="spinner spinner-sm"></span>
          جارٍ التحديث…
        {:else}
          <Icon name="refresh" size={15} /> تحديث الآن
        {/if}
      </button>
    </div>

    <div class="profile-strip">
      {#if app.cached?.photoDataUrl && app.showPhoto}
        <img class="avatar" src={app.cached.photoDataUrl} alt="" />
      {:else}
        <div class="avatar avatar-fallback">{initials(app.studentName || 'طالب')}</div>
      {/if}
      <div class="profile-info">
        <div class="profile-name">{fmtText(app.studentName, 'طالب')}</div>
        <div class="profile-chips">
          {#if app.account?.studentId}
            <span class="chip"><Icon name="user" size={12} /> {app.account.studentId}</span>
          {/if}
          {#if app.cached?.dashboard?.profile.department || app.account?.department}
            <span class="chip">
              <Icon name="cap" size={12} />
              {app.cached?.dashboard?.profile.department || app.account?.department}
            </span>
          {/if}
          {#if app.term}
            <span class="chip chip-accent"><Icon name="calendar" size={12} /> {app.term}</span>
          {/if}
        </div>
      </div>
      <div class="profile-sync">
        <div class="ps-label">آخر مزامنة ناجحة</div>
        <div class="ps-value">
          {app.cached?.lastSyncedAt ? formatDateTime(app.cached.lastSyncedAt) : 'لم تتم بعد'}
        </div>
      </div>
    </div>

    <div class="sub-head"><Icon name="refresh" size={15} /> حالة الأقسام</div>
    <div class="status-list">
      {#each sectionRows as row (row.key)}
        <div class="status-row">
          <div class="sr-main">
            <span class="sr-name">{row.label}</span>
            {#if row.message}
              <span class="sr-msg" title={row.message}>{row.message}</span>
            {/if}
          </div>
          <span class="chip {statusChipClass(row.kind)}">
            {#if row.kind === 'running'}
              <span class="spinner chip-spin"></span>
            {:else if row.kind === 'fresh'}
              <Icon name="check" size={12} />
            {:else if row.kind === 'failed' || row.kind === 'blocked'}
              <Icon name="alert" size={12} />
            {/if}
            {statusLabel(row.kind)}
          </span>
        </div>
      {/each}
    </div>

    <div class="danger-zone">
      <div class="action-row">
        <button
          type="button"
          class="btn btn-outline btn-sm"
          onclick={() => {
            confirmLogout = true;
            confirmForget = false;
          }}
          disabled={accountBusy || app.loginRunning}
        >
          <Icon name="logout" size={15} /> تسجيل الخروج
        </button>
        <button
          type="button"
          class="btn btn-danger btn-sm"
          onclick={() => {
            confirmForget = true;
            confirmLogout = false;
          }}
          disabled={accountBusy || app.loginRunning}
        >
          <Icon name="trash" size={15} /> حذف الحساب من الجهاز
        </button>
      </div>

      {#if confirmLogout}
        <div class="confirm-box">
          <Icon name="info" size={17} />
          <div class="confirm-text">
            <strong>تسجيل الخروج من الحساب؟</strong>
            <span>
              ستُغلق جلستك الحالية وتعود إلى شاشة الدخول. تبقى بيانات الدخول والبيانات المخزنة
              محفوظة، وسيُسجَّل الدخول تلقائياً في المرة القادمة.
            </span>
          </div>
          <div class="confirm-actions">
            <button type="button" class="btn btn-primary btn-sm" onclick={doLogout} disabled={accountBusy}>
              {#if accountBusy}<span class="spinner spinner-sm"></span>{/if}
              تسجيل الخروج
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => (confirmLogout = false)}
              disabled={accountBusy}
            >
              إلغاء
            </button>
          </div>
        </div>
      {/if}

      {#if confirmForget}
        <div class="confirm-box is-danger">
          <Icon name="alert" size={17} />
          <div class="confirm-text">
            <strong>حذف الحساب من هذا الجهاز نهائياً؟</strong>
            <span>
              سيُحذف الحساب وبيانات الدخول والبيانات المخزنة وسجل المحادثات من هذا الجهاز، مع
              الاحتفاظ بإعدادات المساعد ومفتاح API. لا يمكن التراجع عن هذا الإجراء.
            </span>
          </div>
          <div class="confirm-actions">
            <button
              type="button"
              class="btn btn-danger-solid btn-sm"
              onclick={doForget}
              disabled={accountBusy}
            >
              {#if accountBusy}<span class="spinner spinner-sm"></span>{/if}
              حذف نهائي
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => (confirmForget = false)}
              disabled={accountBusy}
            >
              إلغاء
            </button>
          </div>
        </div>
      {/if}
    </div>
  </section>

  <!-- ============================================================== appearance -->
  <section class={{ card: true, 'settings-section': true, active: activeSection === 'appearance' }}>
    <div class="card-head">
      <div class="card-title"><Icon name="moon" size={18} /> المظهر</div>
    </div>
    <div class="theme-opts" role="radiogroup" aria-label="مظهر التطبيق">
      <button
        type="button"
        class={{ 'theme-opt': true, active: app.theme === 'light' }}
        role="radio"
        aria-checked={app.theme === 'light'}
        onclick={() => app.setTheme('light')}
      >
        <span class="to-icon"><Icon name="sun" size={19} /></span>
        <span class="to-text">
          <span class="to-title">فاتح</span>
          <span class="to-desc">خلفية دافئة ومريحة نهاراً</span>
        </span>
      </button>
      <button
        type="button"
        class={{ 'theme-opt': true, active: app.theme === 'dark' }}
        role="radio"
        aria-checked={app.theme === 'dark'}
        onclick={() => app.setTheme('dark')}
      >
        <span class="to-icon"><Icon name="moon" size={19} /></span>
        <span class="to-text">
          <span class="to-title">داكن</span>
          <span class="to-desc">ألوان هادئة للاستخدام ليلاً</span>
        </span>
      </button>
    </div>

    <div class="scale-block">
      <div class="sub-head"><Icon name="edit" size={15} /> حجم الواجهة</div>
      <p class="hint scale-hint">
        اختر حجم الخط والعناصر في كل شاشات التطبيق. يُحفظ الاختيار على هذا الجهاز فقط، ولا تتأثر
        مستندات PDF المصدّرة بحجم الواجهة.
      </p>
      <div class="scale-opts" role="radiogroup" aria-label="حجم واجهة التطبيق">
        {#each UI_SCALE_OPTIONS as opt (opt.value)}
          <button
            type="button"
            class={{ 'scale-opt': true, active: app.uiScale === opt.value }}
            role="radio"
            aria-checked={app.uiScale === opt.value}
            onclick={() => app.setUiScale(opt.value)}
          >
            <span class="scale-sample" style="font-size: {13 * opt.scale}px">أ</span>
            <span class="scale-text">
              <span class="scale-label">{opt.label}</span>
              <span class="scale-percent num ltr">{opt.percent}%</span>
            </span>
          </button>
        {/each}
      </div>
    </div>

    <div class="pref-list">
      <label class="switch switch-row">
        <input
          type="checkbox"
          checked={app.showPhoto}
          onchange={(e) => app.setShowPhoto((e.target as HTMLInputElement).checked)}
        />
        <span class="switch-track"><span class="switch-thumb"></span></span>
        <span class="switch-text">
          <span class="switch-title">إظهار الصورة الشخصية</span>
          <span class="switch-desc">
            عند الإخفاء تُستبدل صورتك بالأحرف الأولى من اسمك. يُحفظ اختيارك لهذا الجهاز ويُطبَّق في
            كل مرة.
          </span>
        </span>
      </label>
      <label class="switch switch-row">
        <input
          type="checkbox"
          checked={app.checkUpdates}
          onchange={(e) => app.setCheckUpdates((e.target as HTMLInputElement).checked)}
        />
        <span class="switch-track"><span class="switch-thumb"></span></span>
        <span class="switch-text">
          <span class="switch-title">التحقق من وجود تحديثات عند التشغيل</span>
          <span class="switch-desc">
            طلب عام مجهول إلى GitHub لمعرفة آخر إصدار منشور؛ لا يُرسل أي من بياناتك. عند توفّر إصدار
            أحدث يظهر زر «إصدار جديد» في الشريط العلوي يفتح صفحة التنزيل في المتصفح.
          </span>
        </span>
      </label>
    </div>

    {#if !app.isMobile && !app.isAndroid}
      <div class="shortcuts">
        <div class="shortcuts-title">اختصارات لوحة المفاتيح</div>
        <div class="shortcut-list">
          <span class="shortcut"><kbd>Alt</kbd> + <kbd>1</kbd>…<kbd>9</kbd> التنقل بين الشاشات</span>
          <span class="shortcut"><kbd>Ctrl</kbd> + <kbd>K</kbd> البحث السريع</span>
          <span class="shortcut"><kbd>Esc</kbd> إغلاق البحث السريع أو المساعد العائم</span>
        </div>
      </div>
    {/if}
  </section>

  <!-- ============================================================ study / absence -->
  <section class={{ card: true, 'settings-section': true, active: activeSection === 'study' }}>
    <div class="card-head">
      <div class="card-title"><Icon name="percent" size={18} /> الدراسة والحرمان</div>
      <span class="chip chip-accent">
        الحد الحالي: <strong class="num">{fmtNum(app.study.absenceThreshold)}%</strong>
      </span>
    </div>
    <p class="lead muted">
      يُحسب الحرمان لكل مقرر على حدة، ولكل من النظري والعملي بشكل مستقل. يُعدّ الطالب محروماً من
      المقرر عندما تتجاوز نسبة غيابه الحد المحدد، أما التساوي مع الحد فليس حرماناً.
    </p>
    <div class="fields">
      <div class="field">
        <label class="label" for="absence-threshold">حد الحرمان (%)</label>
        <div class="threshold-row">
          <div class="threshold-input-wrap">
            <input
              id="absence-threshold"
              class="input input-ltr"
              type="number"
              min="0.5"
              max="100"
              step="0.5"
              value={thresholdInput}
              oninput={(e) => {
                thresholdInput = (e.target as HTMLInputElement).value;
                thresholdNote = null;
              }}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  void saveThreshold();
                }
              }}
              disabled={thresholdSaving}
              aria-label="حد الحرمان بالنسبة المئوية"
            />
            <span class="threshold-unit">%</span>
          </div>
          <button
            type="button"
            class="btn btn-primary"
            onclick={saveThreshold}
            disabled={!thresholdDirty || thresholdSaving}
          >
            {#if thresholdSaving}
              <span class="spinner spinner-sm"></span>
              جارٍ الحفظ…
            {:else}
              <Icon name="check" size={16} /> حفظ الحد
            {/if}
          </button>
        </div>
        {#if thresholdInput.trim().length > 0 && !thresholdValid}
          <p class="threshold-error">أدخل قيمة بين 0.5 و100.</p>
        {:else}
          <p class="hint">
            القيمة الافتراضية 25%. يُطبَّق الحد الجديد فوراً على مؤشر الحرمان في الرئيسية وقائمة
            المقررات، وتُحسب الساعات المتبقية قبل الوصول إلى الحد.
          </p>
        {/if}
        {#if thresholdNote}
          <div class={{ 'inline-note': true, 'is-ok': thresholdNote.ok, 'is-error': !thresholdNote.ok }}>
            <Icon name={thresholdNote.ok ? 'check' : 'alert'} size={14} />
            <span>{thresholdNote.text}</span>
          </div>
        {/if}
      </div>
    </div>
  </section>

  <SettingsReminders active={activeSection === 'reminders'} />

  <SettingsPin active={activeSection === 'pin'} />

  <SettingsAssistant active={activeSection === 'assistant'} />

  <!-- ================================================================ privacy -->
  <section class={{ card: true, 'privacy-card': true, 'settings-section': true, active: activeSection === 'privacy' }}>
    <div class="card-title"><Icon name="shield" size={18} /> الخصوصية والأمان</div>
    <ul class="privacy-list">
      <li>
        <Icon name="lock" size={15} />
        <span>
          كلمة مرور المنظومة ومفتاح API يُحفظان مشفّرين في
          {app.isAndroid ? 'تخزين مشفّر بمفتاح Android Keystore' : 'Windows Credential Manager'} على
          هذا الجهاز فقط.
        </span>
      </li>
      <li>
        <Icon name="shield" size={15} />
        <span>يتصل التطبيق بمنظومة الكلية عبر HTTPS وبالنطاق الرسمي فقط، ولا يكتب أي أداة تعدّل بياناتك في المنظومة.</span>
      </li>
      <li>
        <Icon name="sparkles" size={15} />
        <span>لا تُرسل بياناتك إلى المساعد الذكي إلا عند إرسال سؤال، وإلى عنوان الخدمة الذي أدخلته أنت.</span>
      </li>
      <li>
        <Icon name="globe" size={15} />
        <span>
          التحقق من التحديثات (يمكن إيقافه من المظهر) طلب عام مجهول إلى GitHub لمعرفة رقم آخر إصدار
          فقط، دون أي بيانات شخصية.
        </span>
      </li>
      <li>
        <Icon name="megaphone" size={15} />
        <span>
          إعلانات الكلية تُجلب من الموقع الرسمي <span class="ltr">cit.edu.ly</span> فقط وتُحفظ محلياً
          للاطلاع دون اتصال، ولا تحتوي صوراً ولا تُرسل أي بيانات حسابك.
        </span>
      </li>
    </ul>

    <div class="support-row">
      <div class="support-text">
        <div class="strong">هل لديك ملاحظة أو اقتراح؟</div>
        <div class="small muted">
          يفتح صفحة الملاحظات على GitHub في المتصفح دون إرسال أي بيانات تلقائياً. اكتب ملاحظتك بحرية
          دون إرفاق معلوماتك الشخصية.
        </div>
      </div>
      <button type="button" class="btn btn-outline" onclick={openFeedback} disabled={feedbackBusy}>
        {#if feedbackBusy}
          <span class="spinner spinner-sm"></span>
          جارٍ الفتح…
        {:else}
          <Icon name="message" size={16} /> إرسال ملاحظة
        {/if}
      </button>
    </div>
  </section>
</div>

<style>
  .settings-page {
    max-width: 1000px;
    gap: 18px;
  }

  /* --------------------------------------------------------------- account */
  .profile-strip {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    padding: 14px;
    border-radius: 14px;
    background: var(--bg-soft);
  }
  .avatar {
    flex: none;
    width: 56px;
    height: 56px;
    border-radius: 50%;
    object-fit: cover;
    background: var(--bg-soft-2);
  }
  .avatar-fallback {
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
    font-size: 18px;
    font-weight: 800;
  }
  .profile-info {
    flex: 1;
    min-width: 180px;
  }
  .profile-name {
    font-size: 18px;
    font-weight: 800;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }
  .profile-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }
  .profile-sync {
    flex: none;
    text-align: end;
    line-height: 1.5;
  }
  .ps-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-faint);
  }
  .ps-value {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }

  .sub-head {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-top: 18px;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
  }
  .sub-head :global(.icon) {
    color: var(--accent);
  }

  .status-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
    gap: 8px;
    margin-top: 10px;
  }
  .status-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-radius: 11px;
    background: var(--bg-soft);
    min-width: 0;
  }
  .sr-main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.5;
  }
  .sr-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }
  .sr-msg {
    font-size: 11.5px;
    color: var(--text-faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .status-row .chip {
    flex: none;
  }
  .chip-spin {
    width: 11px;
    height: 11px;
    border-width: 1.5px;
  }

  .danger-zone {
    margin-top: 18px;
    padding-top: 16px;
    border-top: 1px dashed var(--border);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .action-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .confirm-box {
    display: flex;
    align-items: flex-start;
    flex-wrap: wrap;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--text);
    font-size: 13px;
    line-height: 1.75;
  }
  .confirm-box > :global(.icon) {
    flex: none;
    margin-top: 3px;
    color: var(--accent);
  }
  .confirm-box.is-danger {
    background: var(--danger-soft);
  }
  .confirm-box.is-danger > :global(.icon) {
    color: var(--danger);
  }
  .confirm-text {
    flex: 1;
    min-width: 220px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text-muted);
  }
  .confirm-text strong {
    color: var(--text);
    font-weight: 700;
  }
  .confirm-actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    margin-inline-start: auto;
  }

  /* ------------------------------------------------------------ appearance */
  .theme-opts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 10px;
    max-width: 560px;
  }
  .theme-opt {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--bg-soft);
    color: var(--text);
    text-align: start;
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease,
      box-shadow 0.15s ease;
  }
  .theme-opt:hover {
    border-color: var(--border-strong);
  }
  .theme-opt.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .to-icon {
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    background: var(--bg-elevated);
    color: var(--text-muted);
    border: 1px solid var(--border);
  }
  .theme-opt.active .to-icon {
    background: var(--bg-elevated);
    color: var(--accent);
    border-color: transparent;
  }
  .to-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.5;
  }
  .to-title {
    font-size: 13.5px;
    font-weight: 700;
  }
  .to-desc {
    font-size: 12px;
    color: var(--text-faint);
  }
  .scale-block {
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px dashed var(--border);
    max-width: 640px;
  }
  .scale-hint {
    margin: 2px 0 10px;
    line-height: 1.7;
  }
  .scale-opts {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  .scale-opt {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 10px 6px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--bg-soft);
    color: var(--text);
    min-height: 68px;
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease,
      box-shadow 0.15s ease;
  }
  .scale-opt:hover {
    border-color: var(--border-strong);
  }
  .scale-opt.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .scale-sample {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: var(--bg-elevated);
    color: var(--accent);
    font-weight: 800;
    line-height: 1;
    border: 1px solid var(--border);
  }
  .scale-text {
    display: flex;
    flex-direction: column;
    align-items: center;
    line-height: 1.35;
  }
  .scale-label {
    font-size: 13px;
    font-weight: 700;
  }
  .scale-percent {
    font-size: 11px;
    color: var(--text-muted);
  }
  .pref-list {
    margin-top: 16px;
    padding-top: 16px;
    border-top: 1px dashed var(--border);
    max-width: 640px;
  }
  .shortcuts {
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px dashed var(--border);
    max-width: 640px;
  }
  .shortcuts-title {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text-muted);
    margin-bottom: 8px;
  }
  .shortcut-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .shortcut {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .shortcut kbd {
    display: inline-grid;
    place-items: center;
    min-width: 22px;
    height: 22px;
    padding: 0 5px;
    border-radius: 6px;
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    background: var(--bg-soft);
    color: var(--text);
    font-family: inherit;
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
    direction: ltr;
  }


  /* ------------------------------------------------- shared helpers */
  .lead {
    font-size: 13.5px;
    line-height: 1.9;
    margin-top: -4px;
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-top: 12px;
  }

  .inline-note {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    font-size: 12.5px;
    line-height: 1.7;
  }
  .inline-note :global(.icon) {
    flex: none;
    margin-top: 3px;
  }
  .inline-note.is-ok {
    color: var(--success);
  }
  .inline-note.is-error {
    color: var(--danger);
  }


  .switch-row {
    align-items: flex-start;
  }
  .switch-row :global(.switch-track) {
    margin-top: 2px;
  }


  /* --------------------------------------------------------------- privacy */
  .privacy-card {
    background: var(--bg-soft);
    box-shadow: none;
  }
  .privacy-list {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  .privacy-list li {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    font-size: 13px;
    line-height: 1.8;
    color: var(--text-muted);
  }
  .privacy-list :global(.icon) {
    flex: none;
    margin-top: 4px;
    color: var(--accent);
  }
  .support-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }
  .support-text {
    flex: 1 1 260px;
    min-width: 0;
    line-height: 1.75;
  }


  /* ------------------------------------------------------ study / reminders / PIN */
  .threshold-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .threshold-input-wrap {
    position: relative;
    flex: 0 0 150px;
    direction: ltr;
  }
  .threshold-input-wrap .input {
    padding-inline-end: 34px;
    height: 42px;
    font-weight: 700;
  }
  .threshold-unit {
    position: absolute;
    inset-inline-end: 12px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--text-faint);
    font-size: 13px;
    font-weight: 700;
    pointer-events: none;
  }
  .threshold-error {
    font-size: 12px;
    color: var(--danger);
    line-height: 1.6;
  }

  @media (max-width: 760px) {
    .profile-sync {
      text-align: start;
      width: 100%;
    }
  }

  /* -------------------------------------------------------- mobile settings */
  .settings-mobile-head {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .set-home-title {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 2px 2px 0;
  }
  .set-home-ic {
    width: 44px;
    height: 44px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
    flex: none;
  }
  .set-home-title h1 {
    font-size: 22px;
    font-weight: 800;
    color: var(--text);
    line-height: 1.3;
  }
  .set-home-title p {
    font-size: 13px;
    color: var(--text-muted);
  }
  .settings-menu {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .settings-row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 12px;
    border-radius: 16px;
    border: 1px solid var(--border);
    background: var(--bg-elevated);
    color: var(--text);
    font-family: inherit;
    text-align: start;
    box-shadow: var(--shadow-sm);
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease;
  }
  .settings-row:active {
    background: var(--bg-hover);
  }
  .settings-row-ic {
    flex: none;
    width: 42px;
    height: 42px;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .settings-row-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .settings-row-title {
    font-size: 15px;
    font-weight: 700;
    color: var(--text);
  }
  .settings-row-desc {
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-muted);
  }
  .settings-row-arrow {
    flex: none;
    display: inline-flex;
    color: var(--text-faint);
  }
  .set-back {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 36px;
    padding: 0 12px 0 8px;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: var(--accent);
    font-family: inherit;
    font-size: 14px;
    font-weight: 700;
  }
  .set-page-title {
    font-size: 21px;
    font-weight: 800;
    color: var(--text);
    padding: 0 2px;
  }
  @media (max-width: 899px) {
    .settings-page .settings-section {
      display: none;
    }
    .settings-page .settings-section.active {
      display: block;
    }
    .settings-page {
      gap: 12px;
    }
  }
</style>