<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, toApiError } from '../api';
  import { app, UI_SCALE_OPTIONS } from '../stores/app.svelte';
  import { assistant } from '../stores/assistant.svelte';
  import {
    SECTION_LABELS,
    STATUS_LABELS,
    fmtText,
    formatDateTime,
    fmtNum,
    initials,
    modelDisplayName,
    normalizeAr,
  } from '../format';
  import {
    SECTION_KEYS,
    type AiSettings,
    type ProviderPreset,
    type RemindersSettings,
    type ToolMode,
  } from '../types';
  import Icon from './Icon.svelte';

  interface Note {
    ok: boolean;
    text: string;
  }

  interface TestState {
    ok: boolean;
    message: string;
    modelsCount: number;
  }

  const toolModes: { value: ToolMode; label: string; desc: string }[] = [
    {
      value: 'auto',
      label: 'تلقائي',
      desc: 'يستخدم الأدوات إن دعمها المزوّد، وإلا يتحول تلقائياً لوضع السياق المختصر.',
    },
    {
      value: 'on',
      label: 'تشغيل دائماً',
      desc: 'يُلزم المساعد باستخدام الأدوات. مناسب للمزوّدات التي تدعم استدعاء الأدوات.',
    },
    {
      value: 'off',
      label: 'إيقاف',
      desc: 'بدون أدوات: يُرسل ملخص مختصر لبياناتك مع سؤالك في كل رسالة.',
    },
  ];

  function cloneSettings(s: AiSettings): AiSettings {
    return {
      providerId: s.providerId,
      baseUrl: s.baseUrl,
      model: s.model,
      toolMode: s.toolMode,
      includeContact: s.includeContact,
      redactPersonal: s.redactPersonal,
      customInstructions: s.customInstructions,
      models: [...s.models],
      supportsTools: s.supportsTools,
    };
  }

  // ------------------------------------------------------------- assistant

  let loaded = $state(assistant.settingsLoaded);
  let loadError = $state<string | null>(null);
  let draft = $state<AiSettings>(cloneSettings(assistant.settings));
  let baseline = $state(JSON.stringify(cloneSettings(assistant.settings)));

  let keyInput = $state('');
  let showKey = $state(false);
  let keyExists = $state(false);
  let keyMessage = $state<Note | null>(null);
  let confirmDeleteKey = $state(false);
  let savingKey = $state(false);

  let testing = $state(false);
  let listing = $state(false);
  let saving = $state(false);
  let testState = $state<TestState | null>(null);
  let modelMessage = $state<Note | null>(null);

  let modelPickerOpen = $state(false);
  let modelQuery = $state('');
  let manualModel = $state(false);
  let modelSearchInput = $state<HTMLInputElement | null>(null);

  let keyCheckProvider = '';

  const dirty = $derived(JSON.stringify(draft) !== baseline);
  const currentPreset = $derived<ProviderPreset | null>(
    assistant.presets.find((p) => p.id === draft.providerId) ?? null,
  );
  const isCustomProvider = $derived(currentPreset?.needsBaseUrl === true);
  const keyPlaceholder = $derived(currentPreset?.keyPlaceholder || 'مفتاح API');
  const hasProvider = $derived(draft.providerId.trim().length > 0);
  const ready = $derived(
    hasProvider && keyExists && draft.baseUrl.trim().length > 0 && draft.model.trim().length > 0,
  );
  const customCount = $derived(draft.customInstructions.length);
  const modelLabel = $derived(draft.model ? modelDisplayName(draft.model) : '');
  const showManualModel = $derived(manualModel || draft.models.length === 0);
  const filteredModels = $derived.by(() => {
    const q = normalizeAr(modelQuery);
    if (!q) return draft.models;
    return draft.models.filter(
      (id) => normalizeAr(id).includes(q) || normalizeAr(modelDisplayName(id)).includes(q),
    );
  });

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

  function syncFromSaved(): void {
    draft = cloneSettings(assistant.settings);
    baseline = JSON.stringify(cloneSettings(assistant.settings));
    if (assistant.savedProviderId === draft.providerId) {
      keyExists = assistant.hasApiKey;
    }
  }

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
    void (async () => {
      if (!assistant.settingsLoaded) {
        try {
          await assistant.refreshState();
        } catch (e) {
          loadError = toApiError(e).message;
        }
        syncFromSaved();
        loaded = true;
      }
    })();
    void loadReminders();
    void app.loadSecurity();
  });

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

  // Check whether a key is stored whenever the selected provider changes.
  $effect(() => {
    const pid = draft.providerId.trim();
    if (!loaded) return;
    if (!pid) {
      keyCheckProvider = '';
      keyExists = false;
      return;
    }
    if (pid === keyCheckProvider) return;
    keyCheckProvider = pid;
    void (async () => {
      try {
        const has = await api.assistantHasApiKey(pid);
        if (draft.providerId.trim() === pid) keyExists = has;
      } catch {
        /* ignore: treat as unknown / not stored */
      }
    })();
  });

  function snap(): AiSettings {
    return $state.snapshot(draft) as AiSettings;
  }

  async function reloadFromBackend(): Promise<void> {
    await assistant.refreshState();
    draft = cloneSettings(assistant.settings);
    baseline = JSON.stringify(cloneSettings(assistant.settings));
    if (assistant.savedProviderId === draft.providerId) {
      keyExists = assistant.hasApiKey;
    }
    modelPickerOpen = false;
    modelQuery = '';
    manualModel = false;
  }

  // ------------------------------------------------------------ assistant UI

  function selectProvider(providerId: string): void {
    const p = assistant.presets.find((x) => x.id === providerId);
    if (!p) {
      draft.providerId = '';
      draft.baseUrl = '';
      draft.model = '';
      draft.models = [];
      draft.supportsTools = null;
      keyExists = false;
      keyCheckProvider = '';
    } else {
      if (draft.providerId === p.id) return;
      draft.providerId = p.id;
      draft.baseUrl = p.defaultBaseUrl;
      draft.model = p.defaultModel;
      draft.models = [];
      draft.supportsTools = null;
    }
    manualModel = false;
    modelPickerOpen = false;
    modelQuery = '';
    keyInput = '';
    showKey = false;
    keyMessage = null;
    confirmDeleteKey = false;
    testState = null;
    modelMessage = null;
  }

  function chooseModel(id: string): void {
    draft.model = id;
    modelPickerOpen = false;
    modelQuery = '';
    manualModel = false;
  }

  function toggleModelPicker(): void {
    modelPickerOpen = !modelPickerOpen;
    if (modelPickerOpen) modelQuery = '';
  }

  function onWindowClick(e: MouseEvent): void {
    if (!modelPickerOpen) return;
    const el = e.target as HTMLElement | null;
    if (!el || !el.closest('.model-picker')) modelPickerOpen = false;
  }

  function onWindowKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && modelPickerOpen) modelPickerOpen = false;
  }

  $effect(() => {
    if (modelPickerOpen && modelSearchInput) {
      modelSearchInput.focus();
    }
  });

  function discardChanges(): void {
    draft = cloneSettings(assistant.settings);
    baseline = JSON.stringify(cloneSettings(assistant.settings));
    keyInput = '';
    showKey = false;
    keyMessage = null;
    confirmDeleteKey = false;
    testState = null;
    modelMessage = null;
    manualModel = false;
    modelPickerOpen = false;
    modelQuery = '';
  }

  async function saveSettings(): Promise<void> {
    if (saving || !dirty) return;
    if (!draft.providerId.trim()) {
      app.toast('error', 'اختر مزوّد المساعد أولاً.', 4500);
      return;
    }
    saving = true;
    try {
      await api.assistantSaveSettings(snap());
      await reloadFromBackend();
      app.toast('success', 'تم حفظ إعدادات المساعد.');
    } catch (e) {
      app.toast('error', toApiError(e).message, 6000);
    } finally {
      saving = false;
    }
  }

  async function saveKey(): Promise<void> {
    const key = keyInput.trim();
    if (!key || savingKey) return;
    if (!draft.providerId.trim()) {
      keyMessage = { ok: false, text: 'اختر المزوّد أولاً.' };
      return;
    }
    savingKey = true;
    keyMessage = null;
    confirmDeleteKey = false;
    try {
      keyExists = await api.assistantSaveApiKey(draft.providerId, key);
      keyInput = '';
      showKey = false;
      if (assistant.savedProviderId === draft.providerId) {
        assistant.hasApiKey = keyExists;
      }
      keyMessage = {
        ok: true,
        text: `تم حفظ المفتاح في ${app.isAndroid ? 'Android Keystore' : 'Windows Credential Manager'}.`,
      };
      app.toast('success', 'تم حفظ مفتاح API.');
    } catch (e) {
      keyMessage = { ok: false, text: toApiError(e).message };
    } finally {
      savingKey = false;
    }
  }

  async function deleteKey(): Promise<void> {
    if (savingKey) return;
    savingKey = true;
    keyMessage = null;
    try {
      keyExists = await api.assistantDeleteApiKey(draft.providerId);
      if (assistant.savedProviderId === draft.providerId) {
        assistant.hasApiKey = keyExists;
      }
      confirmDeleteKey = false;
      keyMessage = { ok: true, text: 'تم حذف المفتاح من هذا الجهاز.' };
      app.toast('success', 'تم حذف المفتاح.');
    } catch (e) {
      keyMessage = { ok: false, text: toApiError(e).message };
    } finally {
      savingKey = false;
    }
  }

  async function testConnection(): Promise<void> {
    if (testing || savingKey) return;
    testState = null;
    if (!draft.providerId.trim()) {
      testState = { ok: false, message: 'اختر المزوّد أولاً.', modelsCount: 0 };
      return;
    }
    const key = keyInput.trim();
    if (!key && !keyExists) {
      testState = {
        ok: false,
        message: 'أدخل مفتاح API أولاً (أو احفظه) ثم أعد اختبار الاتصال.',
        modelsCount: 0,
      };
      return;
    }
    testing = true;
    try {
      const check = await api.assistantTestConnection(snap(), key || null);
      if (check.ok) {
        // Update only the local draft: testing must not persist the API key,
        // settings or model list. The user saves explicitly.
        if (check.models.length > 0) {
          draft.models = [...check.models];
          if (!draft.model.trim()) draft.model = check.models[0];
        }
        const base = check.message || 'تم الاتصال بالمزوّد بنجاح.';
        const modelsNote =
          check.models.length > 0 ? ` تم العثور على ${check.models.length} موديل.` : '';
        testState = {
          ok: true,
          message: `${base}${modelsNote} احفظ الإعدادات والمفتاح لتثبيت التغييرات.`,
          modelsCount: check.models.length,
        };
        app.toast('success', 'تم الاتصال بالمزوّد بنجاح.');
      } else {
        testState = {
          ok: false,
          message: check.message || 'فشل الاتصال بالمزوّد. تحقق من العنوان والمفتاح.',
          modelsCount: 0,
        };
      }
    } catch (e) {
      testState = { ok: false, message: toApiError(e).message, modelsCount: 0 };
    } finally {
      testing = false;
    }
  }

  async function fetchModels(): Promise<void> {
    if (listing || testing) return;
    modelMessage = null;
    if (!draft.providerId.trim()) {
      modelMessage = { ok: false, text: 'اختر المزوّد أولاً.' };
      return;
    }
    const key = keyInput.trim();
    if (!key && !keyExists) {
      modelMessage = {
        ok: false,
        text: 'أدخل مفتاح API أولاً (أو احفظه) ثم اجلب قائمة الموديلات.',
      };
      return;
    }
    listing = true;
    try {
      const models = await api.assistantListModels(snap(), key || null);
      // Update the draft in place; fetching models must not save settings or
      // discard unsaved edits.
      draft.models = [...models];
      if (models.length > 0 && !draft.model.trim()) draft.model = models[0];
      modelMessage = {
        ok: true,
        text:
          models.length > 0
            ? `تم جلب ${models.length} موديل من المزوّد. اختر واحداً من حقل الموديل ثم احفظ الإعدادات.`
            : 'لم يُرجع المزوّد أي موديلات؛ اكتب اسم الموديل يدوياً.',
      };
    } catch (e) {
      modelMessage = { ok: false, text: toApiError(e).message };
    } finally {
      listing = false;
    }
  }

  function retryTools(): void {
    draft.supportsTools = null;
  }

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
      await app.setAbsenceThreshold(parsedThreshold);
      thresholdNote = { ok: true, text: 'تم حفظ حد الحرمان وإعادة تقييم المقررات.' };
      app.toast('success', 'تم حفظ حد الحرمان.');
    } catch (e) {
      thresholdNote = { ok: false, text: toApiError(e).message };
    } finally {
      thresholdSaving = false;
    }
  }

  // ---------------------------------------------------------------- reminders

  let reminders = $state<RemindersSettings>({
    enabled: false,
    lectures: true,
    exams: true,
    announcements: true,
    changes: true,
    autostart: false,
  });
  let remindersLoaded = $state(false);
  let remindersSaving = $state(false);
  let remindersError = $state<string | null>(null);
  let reminderTesting = $state(false);

  async function loadReminders(): Promise<void> {
    try {
      reminders = await api.remindersSettingsGet();
      remindersLoaded = true;
      remindersError = null;
    } catch (e) {
      remindersError = toApiError(e).message;
    }
  }

  async function updateReminders(patch: Partial<RemindersSettings>): Promise<void> {
    if (!remindersLoaded || remindersSaving) return;
    const next: RemindersSettings = { ...reminders, ...patch };
    if (!next.enabled) next.autostart = false;
    remindersSaving = true;
    remindersError = null;
    try {
      reminders = await api.remindersSettingsSet(next);
      if (patch.enabled === true && app.isAndroid) {
        try {
          const perm = await api.androidRequestReminderPermissions();
          if (!perm.notifications) {
            app.toast(
              'info',
              'الإشعارات غير مسموحة حالياً. يمكنك السماح بها من إعدادات النظام لتصلك التذكيرات.',
              6500,
            );
          }
        } catch {
          /* permission prompts are best-effort */
        }
      }
    } catch (e) {
      remindersError = toApiError(e).message;
      app.toast('error', toApiError(e).message, 6000);
    } finally {
      remindersSaving = false;
    }
  }

  async function testReminder(): Promise<void> {
    if (reminderTesting) return;
    reminderTesting = true;
    try {
      await api.reminderTest();
      app.toast(
        'success',
        app.isAndroid
          ? 'أُرسل إشعار تجريبي — تحقق من شريط الإشعارات.'
          : 'أُرسل إشعار تجريبي — تحقق من إشعارات Windows.',
      );
    } catch (e) {
      app.toast('error', toApiError(e).message, 6000);
    } finally {
      reminderTesting = false;
    }
  }

  // ------------------------------------------------------------- PIN lock

  let pinCurrent = $state('');
  let pinNew = $state('');
  let pinConfirm = $state('');
  let pinNote = $state<Note | null>(null);
  let pinBusy = $state(false);
  let confirmRemovePin = $state(false);
  let pinRemoveInput = $state('');

  const PIN_RE = /^\d{4,8}$/;

  function clearPinFields(): void {
    pinCurrent = '';
    pinNew = '';
    pinConfirm = '';
    pinRemoveInput = '';
  }

  async function submitPin(): Promise<void> {
    if (pinBusy) return;
    pinNote = null;
    if (!PIN_RE.test(pinNew)) {
      pinNote = { ok: false, text: 'رمز PIN يجب أن يتكوّن من 4 إلى 8 أرقام.' };
      return;
    }
    if (pinNew !== pinConfirm) {
      pinNote = { ok: false, text: 'الرمزان الجديدان غير متطابقين.' };
      return;
    }
    if (app.hasPin && !pinCurrent) {
      pinNote = { ok: false, text: 'أدخل الرمز الحالي أولاً.' };
      return;
    }
    const hadPin = app.hasPin;
    pinBusy = true;
    try {
      await app.setPin(pinNew, hadPin ? pinCurrent : null);
      clearPinFields();
      pinNote = {
        ok: true,
        text: hadPin ? 'تم تحديث رمز PIN.' : 'تم تعيين رمز PIN. سيُطلب عند تشغيل التطبيق.',
      };
      app.toast('success', hadPin ? 'تم تحديث رمز PIN.' : 'تم تفعيل قفل التطبيق برمز PIN.');
    } catch (e) {
      pinNote = { ok: false, text: toApiError(e).message };
    } finally {
      pinBusy = false;
    }
  }

  async function removePin(): Promise<void> {
    if (pinBusy) return;
    pinNote = null;
    if (!pinRemoveInput) {
      pinNote = { ok: false, text: 'أدخل الرمز الحالي لتأكيد الإزالة.' };
      return;
    }
    pinBusy = true;
    try {
      await app.clearPin(pinRemoveInput);
      clearPinFields();
      confirmRemovePin = false;
      pinNote = { ok: true, text: 'تمت إزالة قفل PIN من هذا الجهاز.' };
      app.toast('success', 'تمت إزالة قفل PIN.');
    } catch (e) {
      pinNote = { ok: false, text: toApiError(e).message };
    } finally {
      pinBusy = false;
    }
  }

  async function lockNow(): Promise<void> {
    pinNote = null;
    await app.lockNow();
  }

  // ---------------------------------------------------------------- feedback

  let feedbackBusy = $state(false);

  async function openFeedback(): Promise<void> {
    if (feedbackBusy) return;
    feedbackBusy = true;
    try {
      await api.openFeedback();
    } catch (e) {
      app.toast('error', toApiError(e).message, 6000);
    } finally {
      feedbackBusy = false;
    }
  }
</script>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKeydown} />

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

  <!-- ================================================================ reminders -->
  <section class={{ card: true, 'settings-section': true, active: activeSection === 'reminders' }}>
    <div class="card-head">
      <div class="card-title"><Icon name="bell" size={18} /> التنبيهات والتذكيرات</div>
      {#if reminders.enabled}
        <span class="chip chip-success"><Icon name="check" size={12} /> مفعّلة</span>
      {:else}
        <span class="chip">متوقفة</span>
      {/if}
    </div>
    <p class="lead muted">
      {#if app.isAndroid}
        تنبيهات التطبيق اختيارية ومتوقفة افتراضياً. عند تفعيلها يُحدّث التطبيق بياناتك في الخلفية
        دورياً (كل ساعتين تقريباً) ويجدول تذكيرات محلية على الجهاز، ولا تُرسل أي بيانات إضافية إلى أي
        جهة. نصوص الإشعارات عامة وآمنة على شاشة القفل.
      {:else}
        تنبيهات سطح المكتب عبر Windows اختيارية ومتوقفة افتراضياً. عند تفعيلها يعمل التطبيق في
        شريط النظام ويحدّث البيانات في الخلفية كل ساعة، ولا تُرسل أي بيانات إضافية إلى أي جهة.
      {/if}
    </p>

    {#if remindersError && !remindersLoaded}
      <div class="result-box is-error" role="alert">
        <Icon name="alert" size={17} />
        <div class="result-text">
          <div>تعذّر تحميل إعدادات التذكيرات: {remindersError}</div>
          <button type="button" class="btn btn-outline btn-sm retry-btn" onclick={() => void loadReminders()}>
            إعادة المحاولة
          </button>
        </div>
      </div>
    {:else if !remindersLoaded}
      <div class="load-row"><span class="spinner"></span> جارٍ تحميل إعدادات التذكيرات…</div>
    {:else}
      <div class="switch-list">
        <label class="switch switch-row">
          <input
            type="checkbox"
            checked={reminders.enabled}
            disabled={remindersSaving}
            onchange={(e) => void updateReminders({ enabled: (e.target as HTMLInputElement).checked })}
          />
          <span class="switch-track"><span class="switch-thumb"></span></span>
          <span class="switch-text">
            <span class="switch-title">تفعيل التذكيرات والعمل في الخلفية</span>
            <span class="switch-desc">
              {#if app.isAndroid}
                يجدول تذكيرات المحاضرات والامتحانات محلياً ويحدّث الإعلانات وبياناتك في الخلفية
                دورياً. عند إيقافه تُلغى التذكيرات المجدولة ويتوقف التحديث في الخلفية.
              {:else}
                يُبقي التطبيق في شريط النظام عند إغلاق النافذة، ويجلب الإعلانات ويحدّث بياناتك
                دورياً ليرسل التذكيرات. عند إيقافه يعود الإغلاق إلى إنهاء التطبيق.
              {/if}
            </span>
          </span>
        </label>

        <label class="switch switch-row">
          <input
            type="checkbox"
            checked={reminders.lectures}
            disabled={!reminders.enabled || remindersSaving}
            onchange={(e) => void updateReminders({ lectures: (e.target as HTMLInputElement).checked })}
          />
          <span class="switch-track"><span class="switch-thumb"></span></span>
          <span class="switch-text">
            <span class="switch-title">تذكير بالمحاضرة القادمة</span>
            <span class="switch-desc">إشعار قبل بدء المحاضرة بعشر دقائق حسب جدول اليوم.</span>
          </span>
        </label>

        <label class="switch switch-row">
          <input
            type="checkbox"
            checked={reminders.exams}
            disabled={!reminders.enabled || remindersSaving}
            onchange={(e) => void updateReminders({ exams: (e.target as HTMLInputElement).checked })}
          />
          <span class="switch-track"><span class="switch-thumb"></span></span>
          <span class="switch-text">
            <span class="switch-title">تذكير بالامتحانات</span>
            <span class="switch-desc">
              تذكير مساء اليوم السابق للامتحان (من الساعة 6 مساءً) وصباح يوم الامتحان (من الساعة 7
              صباحاً).
            </span>
          </span>
        </label>

        <label class="switch switch-row">
          <input
            type="checkbox"
            checked={reminders.announcements}
            disabled={!reminders.enabled || remindersSaving}
            onchange={(e) =>
              void updateReminders({ announcements: (e.target as HTMLInputElement).checked })}
          />
          <span class="switch-track"><span class="switch-thumb"></span></span>
          <span class="switch-text">
            <span class="switch-title">إشعار عند نشر إعلان جديد للكلية</span>
            <span class="switch-desc">يُشعَر عند ظهور إعلان جديد على الموقع الرسمي للكلية.</span>
          </span>
        </label>

        <label class="switch switch-row">
          <input
            type="checkbox"
            checked={reminders.changes}
            disabled={!reminders.enabled || remindersSaving}
            onchange={(e) => void updateReminders({ changes: (e.target as HTMLInputElement).checked })}
          />
          <span class="switch-track"><span class="switch-thumb"></span></span>
          <span class="switch-text">
            <span class="switch-title">إشعار عند تغيّر الدرجات أو الجدول</span>
            <span class="switch-desc">
              إشعار عام عند تغيّر درجاتك أو جدول المحاضرات أو الامتحانات بعد تحديث الخلفية.
            </span>
          </span>
        </label>

        {#if !app.isAndroid}
          <label class="switch switch-row">
            <input
              type="checkbox"
              checked={reminders.autostart}
              disabled={!reminders.enabled || remindersSaving}
              onchange={(e) => void updateReminders({ autostart: (e.target as HTMLInputElement).checked })}
            />
            <span class="switch-track"><span class="switch-thumb"></span></span>
            <span class="switch-text">
              <span class="switch-title">تشغيل التطبيق تلقائياً مع Windows</span>
              <span class="switch-desc">
                يبدأ التطبيق مع تسجيل الدخول إلى Windows ليعمل في الخلفية. يُلغى تلقائياً عند إيقاف
                التذكيرات.
              </span>
            </span>
          </label>
        {/if}
      </div>

      {#if remindersError}
        <div class="inline-note is-error" role="alert">
          <Icon name="alert" size={14} />
          <span>{remindersError}</span>
        </div>
      {/if}

      <div class="test-row reminders-actions">
        <button
          type="button"
          class="btn btn-soft"
          onclick={testReminder}
          disabled={reminderTesting || remindersSaving}
        >
          {#if reminderTesting}
            <span class="spinner spinner-sm"></span>
            جارٍ الإرسال…
          {:else}
            <Icon name="bell" size={16} /> إرسال إشعار تجريبي
          {/if}
        </button>
        <span class="hint">
          {#if app.isAndroid}
            يتطلب السماح بالإشعارات من إعدادات النظام. تُطلب الأذونات مرة واحدة عند تفعيل التذكيرات.
          {:else}
            يتطلب السماح بالإشعارات من إعدادات Windows. عند وجود قفل PIN لن تُرسل التذكيرات أثناء القفل.
          {/if}
        </span>
      </div>
    {/if}
  </section>

  <!-- ================================================================ PIN lock -->
  <section class={{ card: true, 'settings-section': true, active: activeSection === 'pin' }}>
    <div class="card-head">
      <div class="card-title"><Icon name="lock" size={18} /> قفل التطبيق برمز PIN</div>
      {#if app.hasPin}
        <span class="chip chip-success"><Icon name="shield" size={12} /> القفل مفعّل</span>
      {:else}
        <span class="chip">غير مفعّل</span>
      {/if}
    </div>
    <p class="lead muted">
      حماية اختيارية إضافية على هذا الجهاز. يُخزَّن الرمز كبصمة <span class="ltr">Argon2id</span> مع
      مِلح عشوائي في {app.isAndroid ? 'Android Keystore' : 'Windows Credential Manager'}، ولا تُخزَّن
      بياناتك كنص داخلية بسببه. عند التفعيل يُطلب الرمز عند كل تشغيل وعند القفل اليدوي{app.isAndroid
        ? ' وعند العودة من الخلفية'
        : ''}.
    </p>

    {#if app.hasPin}
      <div class="fields">
        <div class="pin-grid">
          <div class="field">
            <label class="label" for="pin-current">الرمز الحالي</label>
            <input
              id="pin-current"
              class="input input-ltr"
              type="password"
              inputmode="numeric"
              maxlength="8"
              autocomplete="off"
              placeholder="••••"
              bind:value={pinCurrent}
              disabled={pinBusy}
            />
          </div>
          <div class="field">
            <label class="label" for="pin-new">الرمز الجديد (4–8 أرقام)</label>
            <input
              id="pin-new"
              class="input input-ltr"
              type="password"
              inputmode="numeric"
              maxlength="8"
              autocomplete="off"
              placeholder="••••"
              bind:value={pinNew}
              disabled={pinBusy}
            />
          </div>
          <div class="field">
            <label class="label" for="pin-confirm">تأكيد الرمز الجديد</label>
            <input
              id="pin-confirm"
              class="input input-ltr"
              type="password"
              inputmode="numeric"
              maxlength="8"
              autocomplete="off"
              placeholder="••••"
              bind:value={pinConfirm}
              disabled={pinBusy}
            />
          </div>
        </div>
        <div class="pin-actions">
          <button type="button" class="btn btn-primary" onclick={submitPin} disabled={pinBusy}>
            {#if pinBusy}
              <span class="spinner spinner-sm"></span>
              جارٍ الحفظ…
            {:else}
              <Icon name="check" size={16} /> تحديث رمز PIN
            {/if}
          </button>
          <button type="button" class="btn btn-outline" onclick={lockNow} disabled={pinBusy}>
            <Icon name="lock" size={15} /> قفل التطبيق الآن
          </button>
          <button
            type="button"
            class="btn btn-danger btn-sm"
            onclick={() => {
              confirmRemovePin = true;
              pinRemoveInput = '';
              pinNote = null;
            }}
            disabled={pinBusy}
          >
            <Icon name="trash" size={15} /> إزالة القفل
          </button>
        </div>
      </div>

      {#if confirmRemovePin}
        <div class="confirm-box is-danger">
          <Icon name="alert" size={17} />
          <div class="confirm-text">
            <strong>إزالة قفل PIN من هذا الجهاز؟</strong>
            <span>
              سيُحذف الرمز المشفّر من {app.isAndroid ? 'Android Keystore' : 'Windows Credential Manager'}
              ويُفتح التطبيق دون رمز عند التشغيل القادم. أدخل الرمز الحالي للتأكيد.
            </span>
            <input
              class="input input-ltr pin-remove-input"
              type="password"
              inputmode="numeric"
              maxlength="8"
              autocomplete="off"
              placeholder="الرمز الحالي"
              bind:value={pinRemoveInput}
              disabled={pinBusy}
              aria-label="الرمز الحالي لتأكيد الإزالة"
            />
          </div>
          <div class="confirm-actions">
            <button type="button" class="btn btn-danger-solid btn-sm" onclick={removePin} disabled={pinBusy}>
              {#if pinBusy}<span class="spinner spinner-sm"></span>{/if}
              تأكيد الإزالة
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => {
                confirmRemovePin = false;
                pinRemoveInput = '';
              }}
              disabled={pinBusy}
            >
              إلغاء
            </button>
          </div>
        </div>
      {/if}
    {:else}
      <div class="fields">
        <div class="pin-grid">
          <div class="field">
            <label class="label" for="pin-new">رمز PIN جديد (4–8 أرقام)</label>
            <input
              id="pin-new"
              class="input input-ltr"
              type="password"
              inputmode="numeric"
              maxlength="8"
              autocomplete="off"
              placeholder="••••"
              bind:value={pinNew}
              disabled={pinBusy}
            />
          </div>
          <div class="field">
            <label class="label" for="pin-confirm">تأكيد الرمز</label>
            <input
              id="pin-confirm"
              class="input input-ltr"
              type="password"
              inputmode="numeric"
              maxlength="8"
              autocomplete="off"
              placeholder="••••"
              bind:value={pinConfirm}
              disabled={pinBusy}
            />
          </div>
        </div>
        <div class="pin-actions">
          <button type="button" class="btn btn-primary" onclick={submitPin} disabled={pinBusy}>
            {#if pinBusy}
              <span class="spinner spinner-sm"></span>
              جارٍ التفعيل…
            {:else}
              <Icon name="lock" size={16} /> تفعيل القفل
            {/if}
          </button>
        </div>
      </div>
    {/if}

    {#if pinNote}
      <div class={{ 'inline-note': true, 'is-ok': pinNote.ok, 'is-error': !pinNote.ok }}>
        <Icon name={pinNote.ok ? 'check' : 'alert'} size={14} />
        <span>{pinNote.text}</span>
      </div>
    {/if}
    <p class="hint pin-hint">
      تنبيه: لا توجد طريقة لاستعادة الرمز عند نسيانه؛ يمكن إزالته بحذف بيانات التطبيق أو إعادة
      تثبيته. احرص على تذكّر الرمز.
    </p>
  </section>

  <!-- =============================================================== assistant -->
  <section class={{ card: true, 'settings-section': true, active: activeSection === 'assistant' }}>
    <div class="card-head">
      <div class="card-title"><Icon name="sparkles" size={18} /> المساعد الذكي</div>
      {#if loaded}
        {#if ready}
          <span class="chip chip-success"><Icon name="check" size={12} /> جاهز للاستخدام</span>
        {:else}
          <span class="chip chip-warn"><Icon name="alert" size={12} /> يحتاج إكمال الإعداد</span>
        {/if}
      {/if}
    </div>

    {#if loadError}
      <div class="result-box is-error" role="alert">
        <Icon name="alert" size={17} />
        <div class="result-text">
          <div>تعذّر تحميل إعدادات المساعد: {loadError}</div>
          <button
            type="button"
            class="btn btn-outline btn-sm retry-btn"
            onclick={() => {
              loadError = null;
              void (async () => {
                try {
                  await assistant.refreshState();
                  syncFromSaved();
                  loaded = true;
                } catch (e) {
                  loadError = toApiError(e).message;
                }
              })();
            }}
          >
            إعادة المحاولة
          </button>
        </div>
      </div>
    {:else if !loaded}
      <div class="load-row"><span class="spinner"></span> جارٍ تحميل إعدادات المساعد…</div>
    {:else}
      <p class="lead muted">
        يعمل المساعد بمفتاحك الخاص عبر مزوّد متوافق مع OpenAI. يقرأ بياناتك من التطبيق ويجيبك عنها
        بالعربية، ولا تُرسل أي بيانات إلا إلى عنوان الخدمة الذي تحدّده هنا.
      </p>

      <div class="sub-head"><Icon name="globe" size={15} /> المزوّد</div>
      <div class="fields">
        <div class="field">
          <label class="label" for="ai-provider">المزوّد</label>
          <div class="provider-row">
            <div class="select-wrap">
              <select
                id="ai-provider"
                class="select provider-select"
                value={draft.providerId}
                onchange={(e) => selectProvider((e.target as HTMLSelectElement).value)}
              >
                <option value="">— اختر المزوّد —</option>
                {#each assistant.presets as p (p.id)}
                  <option value={p.id}>{p.labelAr}</option>
                {/each}
              </select>
              <span class="select-chevron" aria-hidden="true">
                <Icon name="chevron-down" size={16} />
              </span>
            </div>
            {#if currentPreset && !isCustomProvider}
              <span class="provider-url ltr" title="عنوان الخدمة">{currentPreset.defaultBaseUrl}</span>
            {/if}
          </div>
          {#if currentPreset}
            <p class="hint provider-desc">{currentPreset.descriptionAr}</p>
          {:else}
            <p class="hint provider-desc">
              اختر المزوّد الذي تريد استخدامه؛ لا يُحدَّد أي مزوّد أو موديل تلقائياً.
            </p>
          {/if}
        </div>

        {#if isCustomProvider}
          <div class="field">
            <label class="label" for="ai-base-url">عنوان الخدمة (Base URL)</label>
            <input
              id="ai-base-url"
              class="input input-ltr"
              type="url"
              placeholder="https://example.com/v1"
              bind:value={draft.baseUrl}
              autocomplete="off"
              spellcheck="false"
            />
            <p class="hint">
              عنوان متوافق مع OpenAI، مثل <span class="ltr">https://api.example.com/v1</span> — يجب
              أن يبدأ بـ <span class="ltr">https://</span> (يُسمح بـ <span class="ltr">http://</span> للمضيف
              المحلي فقط).
            </p>
          </div>
        {/if}

        <div class="field">
          <div class="label-row">
            <label class="label" for="ai-model">الموديل</label>
            <div class="model-head-actions">
              {#if draft.models.length > 0}
                <button
                  type="button"
                  class="link-btn"
                  onclick={() => {
                    manualModel = !manualModel;
                    modelPickerOpen = false;
                  }}
                >
                  {manualModel ? 'اختيار من القائمة' : 'إدخال يدوي'}
                </button>
              {/if}
              <button
                type="button"
                class="btn btn-outline btn-sm"
                onclick={fetchModels}
                disabled={!hasProvider || listing || testing || savingKey}
              >
                {#if listing}
                  <span class="spinner spinner-sm"></span>
                  جارٍ الجلب…
                {:else}
                  <Icon name="refresh" size={14} /> جلب الموديلات
                {/if}
              </button>
            </div>
          </div>

          {#if showManualModel}
            <input
              id="ai-model"
              class="input input-ltr"
              type="text"
              placeholder={hasProvider ? 'معرّف الموديل من المزوّد' : 'اختر المزوّد أولاً'}
              bind:value={draft.model}
              autocomplete="off"
              spellcheck="false"
              disabled={!hasProvider}
            />
            <p class="hint">
              {#if draft.models.length === 0}
                اضغط «جلب الموديلات» لعرض أسماء الموديلات المتاحة واختيار واحد منها، أو اكتب المعرّف يدوياً.
              {:else}
                اكتب معرّف الموديل كما يظهر في لوحة المزوّد.
              {/if}
            </p>
          {:else}
            <div class="model-picker">
              <button
                type="button"
                class={{ 'model-trigger': true, open: modelPickerOpen }}
                onclick={toggleModelPicker}
                aria-haspopup="listbox"
                aria-expanded={modelPickerOpen}
                disabled={!hasProvider}
              >
                {#if draft.model}
                  <span class="model-trigger-text">
                    <span class="model-trigger-name">{modelLabel}</span>
                    <span class="model-trigger-id ltr">{draft.model}</span>
                  </span>
                {:else}
                  <span class="model-trigger-placeholder">اختر الموديل من القائمة…</span>
                {/if}
                <span
                  class={{ 'model-trigger-chevron': true, open: modelPickerOpen }}
                  aria-hidden="true"
                >
                  <Icon name="chevron-down" size={16} />
                </span>
              </button>

              {#if modelPickerOpen}
                <div class="model-panel" role="listbox" aria-label="قائمة الموديلات">
                  <div class="model-search">
                    <span class="search-ic"><Icon name="search" size={15} /></span>
                    <input
                      class="input input-sm with-search"
                      type="text"
                      placeholder="ابحث بالاسم أو المعرّف…"
                      bind:value={modelQuery}
                      bind:this={modelSearchInput}
                      aria-label="بحث في الموديلات"
                    />
                  </div>
                  <div class="model-list">
                    {#each filteredModels as id (id)}
                      {let active = $derived(id === draft.model)}
                      <button
                        type="button"
                        class={{ 'model-opt': true, active }}
                        role="option"
                        aria-selected={active}
                        onclick={() => chooseModel(id)}
                      >
                        <span class="model-opt-main">
                          <span class="model-opt-name">{modelDisplayName(id)}</span>
                          <span class="model-opt-id ltr">{id}</span>
                        </span>
                        {#if active}
                          <span class="model-opt-check"><Icon name="check" size={15} /></span>
                        {/if}
                      </button>
                    {:else}
                      <div class="model-empty tiny muted">لا يوجد موديل يطابق بحثك.</div>
                    {/each}
                  </div>
                  <div class="model-panel-foot tiny faint">
                    {filteredModels.length} من {draft.models.length} موديل متاح
                  </div>
                </div>
              {/if}
            </div>
          {/if}

          {#if modelMessage}
            <div class={{ 'inline-note': true, 'is-ok': modelMessage.ok, 'is-error': !modelMessage.ok }}>
              <Icon name={modelMessage.ok ? 'check' : 'alert'} size={14} />
              <span>{modelMessage.text}</span>
            </div>
          {:else if !showManualModel && draft.models.length > 0 && !draft.model}
            <p class="hint">اختر موديلاً من القائمة — تظهر الأسماء المعروضة ليسهل عليك الاختيار.</p>
          {/if}
        </div>

        <div class="field">
          <div class="label-row">
            <label class="label" for="ai-key">مفتاح API</label>
            {#if keyExists}
              <span class="chip chip-success"><Icon name="check" size={12} /> محفوظ على هذا الجهاز</span>
            {:else}
              <span class="chip chip-warn">غير محفوظ</span>
            {/if}
          </div>
          <div class="key-row">
            <div class="key-input-wrap">
              <input
                id="ai-key"
                class="input input-ltr with-action"
                type={showKey ? 'text' : 'password'}
                placeholder={keyPlaceholder}
                bind:value={keyInput}
                autocomplete="off"
                spellcheck="false"
                disabled={!hasProvider || savingKey}
              />
              <button
                type="button"
                class="key-eye"
                onclick={() => (showKey = !showKey)}
                title={showKey ? 'إخفاء المفتاح' : 'إظهار المفتاح'}
                aria-label={showKey ? 'إخفاء المفتاح' : 'إظهار المفتاح'}
              >
                <Icon name={showKey ? 'eye-off' : 'eye'} size={16} />
              </button>
            </div>
            <button
              type="button"
              class="btn btn-outline"
              onclick={saveKey}
              disabled={!hasProvider || !keyInput.trim() || savingKey || testing}
            >
              {#if savingKey}
                <span class="spinner spinner-sm"></span>
              {:else}
                <Icon name="lock" size={15} />
              {/if}
              حفظ المفتاح
            </button>
            {#if keyExists}
              {#if confirmDeleteKey}
                <button
                  type="button"
                  class="btn btn-danger"
                  onclick={deleteKey}
                  disabled={savingKey}
                >
                  تأكيد الحذف
                </button>
                <button
                  type="button"
                  class="btn btn-ghost"
                  onclick={() => (confirmDeleteKey = false)}
                  disabled={savingKey}
                >
                  إلغاء
                </button>
              {:else}
                <button
                  type="button"
                  class="btn btn-ghost"
                  onclick={() => (confirmDeleteKey = true)}
                  disabled={savingKey || testing}
                >
                  <Icon name="trash" size={15} /> حذف المفتاح
                </button>
              {/if}
            {/if}
          </div>
          {#if keyMessage}
            <div class={{ 'inline-note': true, 'is-ok': keyMessage.ok, 'is-error': !keyMessage.ok }}>
              <Icon name={keyMessage.ok ? 'check' : 'alert'} size={14} />
              <span>{keyMessage.text}</span>
            </div>
          {/if}
          <p class="hint">
            يُحفظ المفتاح مشفّراً في {app.isAndroid ? 'Android Keystore' : 'Windows Credential Manager'}
            ولا يظهر مرة أخرى بعد الحفظ، ولا يُحفظ تلقائياً عند اختبار الاتصال أو جلب الموديلات — اضغط
            «حفظ المفتاح» لتثبيته. لا يُرسل المفتاح إلا إلى عنوان الخدمة أعلاه.
          </p>
        </div>
      </div>

      <div class="test-row">
        <button
          type="button"
          class="btn btn-soft"
          onclick={testConnection}
          disabled={!hasProvider || testing || savingKey || listing}
        >
          {#if testing}
            <span class="spinner spinner-sm"></span>
            جارٍ الاختبار…
          {:else}
            <Icon name="zap" size={16} /> اختبار الاتصال
          {/if}
        </button>
        <span class="hint">يتحقق من العنوان والمفتاح والموديل، ويحفظ الإعدادات عند النجاح.</span>
      </div>

      {#if testState}
        <div class={{ 'result-box': true, 'is-ok': testState.ok, 'is-error': !testState.ok }} role="status">
          <Icon name={testState.ok ? 'check' : 'alert'} size={17} />
          <div class="result-text">
            <div>{testState.message}</div>
            {#if testState.ok && testState.modelsCount === 0}
              <div class="tiny result-sub">
                لم يُرجع المزوّد قائمة موديلات؛ إن كان اسم الموديل الذي كتبته صحيحاً فالاتصال جاهز.
              </div>
            {/if}
          </div>
        </div>
      {/if}

      <div class="adv-block">
        <div class="sub-head"><Icon name="tool" size={15} /> خيارات متقدمة</div>

        <div class="field">
          <span class="label">طريقة استخدام الأدوات</span>
          <div class="mode-grid" role="radiogroup" aria-label="طريقة استخدام الأدوات">
            {#each toolModes as m (m.value)}
              {let active = $derived(draft.toolMode === m.value)}
              <button
                type="button"
                class={{ mode: true, active }}
                role="radio"
                aria-checked={active}
                onclick={() => (draft.toolMode = m.value)}
              >
                <span class="mode-head">
                  <span class={{ 'mode-radio': true, on: active }} aria-hidden="true"></span>
                  <span class="mode-label">{m.label}</span>
                  {#if m.value === 'auto'}
                    <span class="chip chip-accent mode-chip">موصى به</span>
                  {/if}
                </span>
                <span class="mode-desc">{m.desc}</span>
              </button>
            {/each}
          </div>
          {#if draft.supportsTools === false}
            <div class="warn-box">
              <Icon name="alert" size={16} />
              <span>
                سجّل التطبيق أن هذا المزوّد رفض استدعاء الأدوات في محاولة سابقة، لذا يعمل المساعد
                الآن بوضع السياق المختصر.
              </span>
              <button type="button" class="btn btn-outline btn-sm" onclick={retryTools}>
                إعادة المحاولة بالأدوات
              </button>
            </div>
          {/if}
        </div>

        <div class="switch-list">
          <label class="switch switch-row">
            <input type="checkbox" bind:checked={draft.redactPersonal} />
            <span class="switch-track"><span class="switch-thumb"></span></span>
            <span class="switch-text">
              <span class="switch-title">إخفاء حقول الهوية المنظّمة</span>
              <span class="switch-desc">
                يحذف الاسم ورقم القيد والتسلسل والهاتف والبريد وتاريخ الميلاد من حقول المنظومة
                المنظّمة قبل إرسالها إلى المزوّد. لا يفحص النصوص الحرة مثل رسائل التواصل أو رسائلك،
                ولا يُطبَّق على التعليمات الإضافية. يُنصح بإبقائه مفعّلاً.
              </span>
            </span>
          </label>

          <label class="switch switch-row">
            <input type="checkbox" bind:checked={draft.includeContact} />
            <span class="switch-track"><span class="switch-thumb"></span></span>
            <span class="switch-text">
              <span class="switch-title">السماح للمساعد بقراءة رسائل التواصل</span>
              <span class="switch-desc">
                افتراضياً لا يطّلع المساعد على رسائل التواصل. عند التفعيل تُرسل الرسائل بنصها
                الكامل وقد تحتوي اسمك أو رقمك أو بيانات شخصية أخرى؛ لا يشملها إخفاء حقول الهوية.
              </span>
            </span>
          </label>
        </div>

        <div class="field">
          <div class="label-row">
            <label class="label" for="ai-instructions">تعليمات إضافية للمساعد (اختياري)</label>
            <span class="tiny faint num ltr">{customCount} / 2000</span>
          </div>
          <textarea
            id="ai-instructions"
            class="textarea"
            rows="3"
            maxlength="2000"
            placeholder="مثال: أجب باختصار، وركّز على الجدول والامتحانات، واذكر التواريخ دائماً."
            bind:value={draft.customInstructions}
          ></textarea>
          <p class="hint">تُضاف هذه التعليمات إلى تعليمات المساعد الأساسية في كل محادثة.</p>
        </div>
      </div>

      <div class="save-bar">
        <div class="save-state">
          {#if dirty}
            <span class="chip chip-warn"><Icon name="alert" size={12} /> لديك تغييرات غير محفوظة</span>
          {:else}
            <span class="chip chip-success"><Icon name="check" size={12} /> الإعدادات محفوظة</span>
          {/if}
        </div>
        <div class="save-actions">
          <button
            type="button"
            class="btn btn-ghost"
            onclick={discardChanges}
            disabled={!dirty || saving || testing || listing}
          >
            إلغاء التغييرات
          </button>
          <button
            type="button"
            class="btn btn-primary"
            onclick={saveSettings}
            disabled={!dirty || !hasProvider || saving || testing || listing}
          >
            {#if saving}
              <span class="spinner spinner-sm"></span>
              جارٍ الحفظ…
            {:else}
              <Icon name="check" size={16} /> حفظ الإعدادات
            {/if}
          </button>
        </div>
      </div>
    {/if}
  </section>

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

  /* ------------------------------------------------------------- assistant */
  .lead {
    font-size: 13.5px;
    line-height: 1.9;
    margin-top: -4px;
  }
  .provider-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .select-wrap {
    position: relative;
    flex: 1 1 240px;
    min-width: 0;
  }
  .provider-select {
    appearance: none;
    height: 42px;
    padding-inline-end: 38px;
    cursor: pointer;
    font-weight: 600;
  }
  .select-chevron {
    position: absolute;
    inset-inline-end: 12px;
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    color: var(--text-faint);
    pointer-events: none;
  }
  .provider-url {
    flex: 0 1 auto;
    max-width: 100%;
    padding: 5px 10px;
    border-radius: 9px;
    background: var(--bg-soft);
    color: var(--text-muted);
    font-size: 12px;
    line-height: 1.6;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .provider-desc {
    margin-top: 2px;
  }

  .model-head-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .link-btn {
    border: none;
    background: transparent;
    padding: 2px 4px;
    border-radius: 6px;
    color: var(--accent);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .link-btn:hover {
    background: var(--accent-soft);
  }

  .model-picker {
    position: relative;
  }
  .model-trigger {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    min-height: 46px;
    padding: 7px 12px;
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    background: var(--bg-elevated);
    color: var(--text);
    text-align: start;
    cursor: pointer;
    transition:
      border-color 0.15s ease,
      box-shadow 0.15s ease;
  }
  .model-trigger:hover {
    border-color: var(--text-faint);
  }
  .model-trigger.open,
  .model-trigger:focus-visible {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .model-trigger-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.45;
  }
  .model-trigger-name {
    font-size: 14px;
    font-weight: 700;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .model-trigger-id {
    font-size: 11px;
    color: var(--text-faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .model-trigger-placeholder {
    font-size: 14px;
    color: var(--text-faint);
  }
  .model-trigger-chevron {
    flex: none;
    display: inline-flex;
    color: var(--text-faint);
    transition: transform 0.15s ease;
  }
  .model-trigger-chevron.open {
    transform: rotate(180deg);
  }
  .model-panel {
    position: absolute;
    z-index: 40;
    top: calc(100% + 6px);
    inset-inline: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 13px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
  }
  .model-search {
    position: relative;
    padding: 8px;
    border-bottom: 1px solid var(--border);
  }
  .search-ic {
    position: absolute;
    inset-inline-start: 18px;
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    color: var(--text-faint);
    pointer-events: none;
  }
  .with-search {
    padding-inline-start: 32px;
  }
  .model-list {
    max-height: 248px;
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .model-opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    padding: 7px 9px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--text);
    text-align: start;
    cursor: pointer;
    transition: background-color 0.12s ease;
  }
  .model-opt:hover {
    background: var(--bg-soft);
  }
  .model-opt.active {
    background: var(--accent-soft);
  }
  .model-opt-main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.45;
  }
  .model-opt-name {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .model-opt-id {
    font-size: 11px;
    color: var(--text-faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .model-opt-check {
    flex: none;
    display: inline-flex;
    color: var(--accent);
  }
  .model-empty {
    padding: 16px 8px;
    text-align: center;
  }
  .model-panel-foot {
    padding: 6px 12px;
    border-top: 1px solid var(--border);
    background: var(--bg-soft);
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-top: 12px;
  }
  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .key-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .key-input-wrap {
    position: relative;
    flex: 1 1 260px;
    min-width: 0;
    direction: ltr;
  }
  .with-action {
    padding-inline-end: 42px;
  }
  .key-row .btn {
    flex: none;
    height: 42px;
  }
  .key-eye {
    position: absolute;
    inset-inline-end: 6px;
    top: 50%;
    transform: translateY(-50%);
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
  }
  .key-eye:hover {
    background: var(--bg-soft);
    color: var(--text);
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

  .test-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 16px;
  }
  .result-box {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-top: 12px;
    padding: 11px 13px;
    border-radius: 12px;
    font-size: 13px;
    line-height: 1.75;
  }
  .result-box > :global(.icon) {
    flex: none;
    margin-top: 3px;
  }
  .result-box.is-ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .result-box.is-error {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .result-text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .result-sub {
    margin-top: 2px;
    opacity: 0.85;
  }
  .retry-btn {
    margin-top: 8px;
  }
  .load-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 22px 4px;
    color: var(--text-muted);
    font-size: 13.5px;
  }

  .adv-block {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-top: 20px;
    padding-top: 18px;
    border-top: 1px solid var(--border);
  }
  .adv-block .sub-head {
    margin-top: 0;
  }
  .mode-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 10px;
    margin-top: 2px;
  }
  .mode {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 11px 13px;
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
  .mode:hover {
    border-color: var(--border-strong);
  }
  .mode.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .mode-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 7px;
  }
  .mode-radio {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid var(--border-strong);
    display: grid;
    place-items: center;
    background: var(--bg-elevated);
  }
  .mode-radio.on {
    border-color: var(--accent);
  }
  .mode-radio.on::after {
    content: '';
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
  }
  .mode-label {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
  }
  .mode-chip {
    padding: 0 8px;
    font-size: 10.5px;
    line-height: 1.7;
  }
  .mode-desc {
    font-size: 12px;
    line-height: 1.65;
    color: var(--text-muted);
  }
  .warn-box {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 9px;
    margin-top: 4px;
    padding: 10px 12px;
    border-radius: 11px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 12.5px;
    line-height: 1.7;
  }
  .warn-box > :global(.icon) {
    flex: none;
  }
  .warn-box > span {
    flex: 1;
    min-width: 200px;
  }

  .switch-list {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .switch-row {
    align-items: flex-start;
  }
  .switch-row :global(.switch-track) {
    margin-top: 2px;
  }

  .save-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 20px;
    padding-top: 16px;
    border-top: 1px solid var(--border);
  }
  .save-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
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
  .reminders-actions {
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }
  .test-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }
  .pin-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 12px;
  }
  .pin-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .pin-remove-input {
    margin-top: 8px;
    max-width: 200px;
    height: 38px;
  }
  .pin-hint {
    margin-top: 12px;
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
