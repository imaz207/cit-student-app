<script lang="ts">
  import { onMount } from 'svelte';
  import { api, toApiError } from '../api';
  import { app } from '../stores/app.svelte';
  import { assistant } from '../stores/assistant.svelte';
  import {
    SECTION_LABELS,
    STATUS_LABELS,
    fmtText,
    formatDateTime,
    initials,
  } from '../format';
  import {
    SECTION_KEYS,
    type AiSettings,
    type ProviderPreset,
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

  let keyCheckProvider = '';

  const dirty = $derived(JSON.stringify(draft) !== baseline);
  const currentPreset = $derived<ProviderPreset | null>(
    assistant.presets.find((p) => p.id === draft.providerId) ?? null,
  );
  const keyPlaceholder = $derived(currentPreset?.keyPlaceholder || 'مفتاح API');
  const basePlaceholder = $derived(currentPreset?.defaultBaseUrl || 'https://example.com/v1');
  const ready = $derived(
    keyExists && draft.baseUrl.trim().length > 0 && draft.model.trim().length > 0,
  );
  const customCount = $derived(draft.customInstructions.length);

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
  });

  // Check whether a key is stored whenever the selected provider changes.
  $effect(() => {
    const pid = draft.providerId.trim() || 'token-harbor';
    if (!loaded || pid === keyCheckProvider) return;
    keyCheckProvider = pid;
    void (async () => {
      try {
        const has = await api.assistantHasApiKey(pid);
        if ((draft.providerId.trim() || 'token-harbor') === pid) keyExists = has;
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
  }

  // ------------------------------------------------------------ assistant UI

  function selectPreset(p: ProviderPreset): void {
    if (draft.providerId === p.id) return;
    draft.providerId = p.id;
    draft.baseUrl = p.defaultBaseUrl;
    draft.model = p.defaultModel;
    draft.models = [];
    draft.supportsTools = null;
    keyInput = '';
    showKey = false;
    keyMessage = null;
    confirmDeleteKey = false;
    testState = null;
    modelMessage = null;
  }

  function discardChanges(): void {
    draft = cloneSettings(assistant.settings);
    baseline = JSON.stringify(cloneSettings(assistant.settings));
    keyInput = '';
    showKey = false;
    keyMessage = null;
    confirmDeleteKey = false;
    testState = null;
    modelMessage = null;
  }

  async function saveSettings(): Promise<void> {
    if (saving || !dirty) return;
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
      keyMessage = { ok: true, text: 'تم حفظ المفتاح في Windows Credential Manager.' };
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
        let keyNote = '';
        if (key) {
          try {
            keyExists = await api.assistantSaveApiKey(draft.providerId, key);
            keyInput = '';
            showKey = false;
            keyNote = ' وحُفظ المفتاح.';
          } catch (e) {
            keyNote = ` لكن تعذّر حفظ المفتاح: ${toApiError(e).message}`;
          }
        }
        await reloadFromBackend();
        const base = check.message || 'تم الاتصال بالمزوّد بنجاح.';
        const modelsNote =
          check.models.length > 0 ? ` تم العثور على ${check.models.length} موديل.` : '';
        testState = {
          ok: true,
          message: `${base}${keyNote}${modelsNote}`,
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
      await reloadFromBackend();
      modelMessage = {
        ok: true,
        text:
          models.length > 0
            ? `تم جلب ${models.length} موديل من المزوّد. اختر واحداً من حقل الموديل.`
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
</script>

<div class="page settings-page">
  <!-- ================================================================ account -->
  <section class="card">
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
      {#if app.cached?.photoDataUrl}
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
  <section class="card">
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
  </section>

  <!-- =============================================================== assistant -->
  <section class="card">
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
      <div class="preset-grid" role="radiogroup" aria-label="مزوّد الخدمة">
        {#each assistant.presets as p (p.id)}
          {let active = $derived(draft.providerId === p.id)}
          <button
            type="button"
            class={{ preset: true, active }}
            role="radio"
            aria-checked={active}
            onclick={() => selectPreset(p)}
          >
            <span class="preset-radio" aria-hidden="true">{#if active}<span></span>{/if}</span>
            <span class="preset-body">
              <span class="preset-name">{p.labelAr}</span>
              <span class="preset-desc">{p.descriptionAr}</span>
            </span>
          </button>
        {/each}
      </div>
      {#if currentPreset?.needsBaseUrl}
        <p class="hint preset-hint">
          <Icon name="info" size={14} />
          هذا المزوّد يتطلب إدخال عنوان الخدمة (Base URL) يدوياً من لوحة المزوّد.
        </p>
      {/if}

      <div class="fields">
        <div class="field">
          <label class="label" for="ai-base-url">عنوان الخدمة (Base URL)</label>
          <input
            id="ai-base-url"
            class="input input-ltr"
            type="url"
            placeholder={basePlaceholder}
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

        <div class="field">
          <label class="label" for="ai-model">الموديل</label>
          <div class="row-input">
            <input
              id="ai-model"
              class="input input-ltr"
              type="text"
              list="ai-model-list"
              placeholder="اسم الموديل"
              bind:value={draft.model}
              autocomplete="off"
              spellcheck="false"
            />
            <button
              type="button"
              class="btn btn-outline"
              onclick={fetchModels}
              disabled={listing || testing || savingKey}
            >
              {#if listing}
                <span class="spinner spinner-sm"></span>
                جارٍ الجلب…
              {:else}
                <Icon name="refresh" size={15} /> جلب الموديلات
              {/if}
            </button>
          </div>
          <datalist id="ai-model-list">
            {#each draft.models as m (m)}
              <option value={m}></option>
            {/each}
          </datalist>
          {#if modelMessage}
            <div class={{ 'inline-note': true, 'is-ok': modelMessage.ok, 'is-error': !modelMessage.ok }}>
              <Icon name={modelMessage.ok ? 'check' : 'alert'} size={14} />
              <span>{modelMessage.text}</span>
            </div>
          {:else if draft.models.length > 0}
            <p class="hint">
              {draft.models.length} موديل متاح من المزوّد — اكتب للبحث أو اختر من القائمة.
            </p>
          {:else}
            <p class="hint">اكتب اسم الموديل يدوياً، أو اضغط «جلب الموديلات» لاختياره من قائمة المزوّد.</p>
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
                disabled={savingKey}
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
              disabled={!keyInput.trim() || savingKey || testing}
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
            يُحفظ المفتاح مشفّراً في Windows Credential Manager ولا يظهر مرة أخرى بعد الحفظ. يُحفظ
            المفتاح تلقائياً عند نجاح اختبار الاتصال، ولا يُرسل إلا إلى عنوان الخدمة أعلاه.
          </p>
        </div>
      </div>

      <div class="test-row">
        <button
          type="button"
          class="btn btn-soft"
          onclick={testConnection}
          disabled={testing || savingKey || listing}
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
              <span class="switch-title">إخفاء البيانات الشخصية قبل الإرسال</span>
              <span class="switch-desc">
                يُستبدل الاسم ورقم القيد والهاتف والبريد وتاريخ الميلاد برموز قبل إرسال أي شيء إلى
                المزوّد. يُنصح بإبقائه مفعّلاً.
              </span>
            </span>
          </label>

          <label class="switch switch-row">
            <input type="checkbox" bind:checked={draft.includeContact} />
            <span class="switch-track"><span class="switch-thumb"></span></span>
            <span class="switch-text">
              <span class="switch-title">السماح للمساعد بقراءة رسائل التواصل</span>
              <span class="switch-desc">
                افتراضياً لا يطّلع المساعد على رسائل التواصل. فعّل هذا الخيار إن أردته أن يجيب عن
                أسئلة تتعلق بها.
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
            disabled={!dirty || saving || testing || listing}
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
  <section class="card privacy-card">
    <div class="card-title"><Icon name="shield" size={18} /> الخصوصية والأمان</div>
    <ul class="privacy-list">
      <li>
        <Icon name="lock" size={15} />
        <span>كلمة مرور المنظومة ومفتاح API يُحفظان مشفّرين في Windows Credential Manager على هذا الجهاز فقط.</span>
      </li>
      <li>
        <Icon name="shield" size={15} />
        <span>يتصل التطبيق بمنظومة الكلية عبر HTTPS وبالنطاق الرسمي فقط، ولا يكتب أي أداة تعدّل بياناتك في المنظومة.</span>
      </li>
      <li>
        <Icon name="sparkles" size={15} />
        <span>لا تُرسل بياناتك إلى المساعد الذكي إلا عند إرسال سؤال، وإلى عنوان الخدمة الذي أدخلته أنت.</span>
      </li>
    </ul>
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

  /* ------------------------------------------------------------- assistant */
  .lead {
    font-size: 13.5px;
    line-height: 1.9;
    margin-top: -4px;
  }
  .preset-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 10px;
    margin-top: 10px;
  }
  .preset {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 13px;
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
  .preset:hover {
    border-color: var(--border-strong);
  }
  .preset.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .preset-radio {
    flex: none;
    width: 18px;
    height: 18px;
    margin-top: 2px;
    border-radius: 50%;
    border: 2px solid var(--border-strong);
    display: grid;
    place-items: center;
    background: var(--bg-elevated);
  }
  .preset.active .preset-radio {
    border-color: var(--accent);
  }
  .preset-radio span {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
  }
  .preset-body {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    line-height: 1.55;
  }
  .preset-name {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
  }
  .preset-desc {
    font-size: 12px;
    color: var(--text-muted);
  }
  .preset-hint {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin-top: 8px;
  }
  .preset-hint :global(.icon) {
    flex: none;
    margin-top: 2px;
    color: var(--accent);
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-top: 16px;
  }
  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .row-input {
    display: flex;
    align-items: stretch;
    gap: 8px;
  }
  .row-input .input {
    flex: 1;
    min-width: 0;
  }
  .row-input .btn {
    flex: none;
    height: 42px;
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

  @media (max-width: 760px) {
    .profile-sync {
      text-align: start;
      width: 100%;
    }
    .row-input {
      flex-direction: column;
    }
    .row-input .btn {
      width: 100%;
    }
  }
</style>
