<script lang="ts">
  import { onMount } from 'svelte';
  import { toApiError } from '../api';
  import { app } from '../stores/app.svelte';
  import { assistant } from '../stores/assistant.svelte';
  import { modelDisplayName } from '../format';
  import { AiSettingsDraft, toolModes } from '../stores/aiSettingsDraft.svelte';
  import Icon from './Icon.svelte';

  let { active = false }: { active?: boolean } = $props();

  const ai = new AiSettingsDraft();

  onMount(() => {
    void ai.ensureLoaded();
  });

  // Check whether a key is stored whenever the selected provider changes.
  $effect(() => {
    ai.checkStoredKey();
  });

  $effect(() => {
    if (ai.modelPickerOpen && ai.modelSearchInput) {
      ai.modelSearchInput.focus();
    }
  });

  $effect(() => {
    if (ai.activeModelIndex >= ai.filteredModels.length) {
      ai.activeModelIndex = Math.max(0, ai.filteredModels.length - 1);
    }
  });
</script>

<svelte:window onclick={ai.onWindowClick} onkeydown={ai.onWindowKeydown} />
  <section class={{ card: true, 'settings-section': true, active }}>
    <div class="card-head">
      <div class="card-title"><Icon name="sparkles" size={18} /> المساعد الذكي</div>
      {#if ai.loaded}
        {#if ai.ready}
          <span class="chip chip-success"><Icon name="check" size={12} /> جاهز للاستخدام</span>
        {:else}
          <span class="chip chip-warn"><Icon name="alert" size={12} /> يحتاج إكمال الإعداد</span>
        {/if}
      {/if}
    </div>

    {#if ai.loadError}
      <div class="result-box is-error" role="alert">
        <Icon name="alert" size={17} />
        <div class="result-text">
          <div>تعذّر تحميل إعدادات المساعد: {ai.loadError}</div>
          <button
            type="button"
            class="btn btn-outline btn-sm retry-btn"
            onclick={() => {
              ai.loadError = null;
              void (async () => {
                try {
                  await assistant.refreshState();
                  ai.syncFromSaved();
                  ai.loaded = true;
                } catch (e) {
                  ai.loadError = toApiError(e).message;
                }
              })();
            }}
          >
            إعادة المحاولة
          </button>
        </div>
      </div>
    {:else if !ai.loaded}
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
                value={ai.draft.providerId}
                onchange={(e) => ai.selectProvider((e.target as HTMLSelectElement).value)}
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
            {#if ai.currentPreset && !ai.isCustomProvider}
              <span class="provider-url ltr" title="عنوان الخدمة">{ai.currentPreset.defaultBaseUrl}</span>
            {/if}
          </div>
          {#if ai.currentPreset}
            <p class="hint provider-desc">{ai.currentPreset.descriptionAr}</p>
          {:else}
            <p class="hint provider-desc">
              اختر المزوّد الذي تريد استخدامه؛ لا يُحدَّد أي مزوّد أو موديل تلقائياً.
            </p>
          {/if}
        </div>

        {#if ai.isCustomProvider}
          <div class="field">
            <label class="label" for="ai-base-url">عنوان الخدمة (Base URL)</label>
            <input
              id="ai-base-url"
              class="input input-ltr"
              type="url"
              placeholder="https://example.com/v1"
              bind:value={ai.draft.baseUrl}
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
              {#if ai.draft.models.length > 0}
                <button
                  type="button"
                  class="link-btn"
                  onclick={() => {
                    ai.manualModel = !ai.manualModel;
                    ai.modelPickerOpen = false;
                  }}
                >
                  {ai.manualModel ? 'اختيار من القائمة' : 'إدخال يدوي'}
                </button>
              {/if}
              <button
                type="button"
                class="btn btn-outline btn-sm"
                onclick={ai.fetchModels}
                disabled={!ai.hasProvider || ai.listing || ai.testing || ai.savingKey}
              >
                {#if ai.listing}
                  <span class="spinner spinner-sm"></span>
                  جارٍ الجلب…
                {:else}
                  <Icon name="refresh" size={14} /> جلب الموديلات
                {/if}
              </button>
            </div>
          </div>

          {#if ai.showManualModel}
            <input
              id="ai-model"
              class="input input-ltr"
              type="text"
              placeholder={ai.hasProvider ? 'معرّف الموديل من المزوّد' : 'اختر المزوّد أولاً'}
              bind:value={ai.draft.model}
              autocomplete="off"
              spellcheck="false"
              disabled={!ai.hasProvider}
            />
            <p class="hint">
              {#if ai.draft.models.length === 0}
                اضغط «جلب الموديلات» لعرض أسماء الموديلات المتاحة واختيار واحد منها، أو اكتب المعرّف يدوياً.
              {:else}
                اكتب معرّف الموديل كما يظهر في لوحة المزوّد.
              {/if}
            </p>
          {:else}
            <div class="model-picker">
              <button
                type="button"
                class={{ 'model-trigger': true, open: ai.modelPickerOpen }}
                onclick={ai.toggleModelPicker}
                aria-haspopup="listbox"
                aria-expanded={ai.modelPickerOpen}
                aria-controls="model-listbox"
                bind:this={ai.modelTrigger}
                disabled={!ai.hasProvider}
              >
                {#if ai.draft.model}
                  <span class="model-trigger-text">
                    <span class="model-trigger-name">{ai.modelLabel}</span>
                    <span class="model-trigger-id ltr">{ai.draft.model}</span>
                  </span>
                {:else}
                  <span class="model-trigger-placeholder">اختر الموديل من القائمة…</span>
                {/if}
                <span
                  class={{ 'model-trigger-chevron': true, open: ai.modelPickerOpen }}
                  aria-hidden="true"
                >
                  <Icon name="chevron-down" size={16} />
                </span>
              </button>

              {#if ai.modelPickerOpen}
                <div class="model-panel" id="model-listbox" role="listbox" aria-label="قائمة الموديلات">
                  <div class="model-search">
                    <span class="search-ic"><Icon name="search" size={15} /></span>
                    <input
                      class="input input-sm with-search"
                      type="text"
                      placeholder="ابحث بالاسم أو المعرّف…"
                      bind:value={ai.modelQuery}
                      bind:this={ai.modelSearchInput}
                      aria-label="بحث في الموديلات"
                      role="combobox"
                      aria-expanded="true"
                      aria-autocomplete="list"
                      aria-controls="model-listbox"
                      aria-activedescendant={ai.activeModelId}
                      oninput={() => (ai.activeModelIndex = 0)}
                      onkeydown={ai.onModelSearchKeydown}
                    />
                  </div>
                  <div class="model-list">
                    {#each ai.filteredModels as id, i (id)}
                      {let selected = $derived(id === ai.draft.model)}
                      {let active = $derived(i === ai.activeModelIndex)}
                      <button
                        type="button"
                        id={`model-opt-${i}`}
                        class={{ 'model-opt': true, active: selected || active }}
                        role="option"
                        aria-selected={selected}
                        tabindex="-1"
                        onmouseenter={() => (ai.activeModelIndex = i)}
                        onclick={() => ai.chooseModel(id)}
                      >
                        <span class="model-opt-main">
                          <span class="model-opt-name">{modelDisplayName(id)}</span>
                          <span class="model-opt-id ltr">{id}</span>
                        </span>
                        {#if selected}
                          <span class="model-opt-check"><Icon name="check" size={15} /></span>
                        {/if}
                      </button>
                    {:else}
                      <div class="model-empty tiny muted">لا يوجد موديل يطابق بحثك.</div>
                    {/each}
                  </div>
                  <div class="model-panel-foot tiny faint">
                    {ai.filteredModels.length} من {ai.draft.models.length} موديل متاح
                  </div>
                </div>
              {/if}
            </div>
          {/if}

          {#if ai.modelMessage}
            <div class={{ 'inline-note': true, 'is-ok': ai.modelMessage.ok, 'is-error': !ai.modelMessage.ok }}>
              <Icon name={ai.modelMessage.ok ? 'check' : 'alert'} size={14} />
              <span>{ai.modelMessage.text}</span>
            </div>
          {:else if !ai.showManualModel && ai.draft.models.length > 0 && !ai.draft.model}
            <p class="hint">اختر موديلاً من القائمة — تظهر الأسماء المعروضة ليسهل عليك الاختيار.</p>
          {/if}
        </div>

        <div class="field">
          <div class="label-row">
            <label class="label" for="ai-key">مفتاح API</label>
            {#if ai.keyExists}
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
                type={ai.showKey ? 'text' : 'password'}
                placeholder={ai.keyPlaceholder}
                bind:value={ai.keyInput}
                autocomplete="off"
                spellcheck="false"
                disabled={!ai.hasProvider || ai.savingKey}
              />
              <button
                type="button"
                class="key-eye"
                onclick={() => (ai.showKey = !ai.showKey)}
                title={ai.showKey ? 'إخفاء المفتاح' : 'إظهار المفتاح'}
                aria-label={ai.showKey ? 'إخفاء المفتاح' : 'إظهار المفتاح'}
              >
                <Icon name={ai.showKey ? 'eye-off' : 'eye'} size={16} />
              </button>
            </div>
            <button
              type="button"
              class="btn btn-outline"
              onclick={ai.saveKey}
              disabled={!ai.hasProvider || !ai.keyInput.trim() || ai.savingKey || ai.testing}
            >
              {#if ai.savingKey}
                <span class="spinner spinner-sm"></span>
              {:else}
                <Icon name="lock" size={15} />
              {/if}
              حفظ المفتاح
            </button>
            {#if ai.keyExists}
              {#if ai.confirmDeleteKey}
                <button
                  type="button"
                  class="btn btn-danger"
                  onclick={ai.deleteKey}
                  disabled={ai.savingKey}
                >
                  تأكيد الحذف
                </button>
                <button
                  type="button"
                  class="btn btn-ghost"
                  onclick={() => (ai.confirmDeleteKey = false)}
                  disabled={ai.savingKey}
                >
                  إلغاء
                </button>
              {:else}
                <button
                  type="button"
                  class="btn btn-ghost"
                  onclick={() => (ai.confirmDeleteKey = true)}
                  disabled={ai.savingKey || ai.testing}
                >
                  <Icon name="trash" size={15} /> حذف المفتاح
                </button>
              {/if}
            {/if}
          </div>
          {#if ai.keyMessage}
            <div class={{ 'inline-note': true, 'is-ok': ai.keyMessage.ok, 'is-error': !ai.keyMessage.ok }}>
              <Icon name={ai.keyMessage.ok ? 'check' : 'alert'} size={14} />
              <span>{ai.keyMessage.text}</span>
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
          onclick={ai.testConnection}
          disabled={!ai.hasProvider || ai.testing || ai.savingKey || ai.listing}
        >
          {#if ai.testing}
            <span class="spinner spinner-sm"></span>
            جارٍ الاختبار…
          {:else}
            <Icon name="zap" size={16} /> اختبار الاتصال
          {/if}
        </button>
        <span class="hint">يتحقق من العنوان والمفتاح والموديل، ويحفظ الإعدادات عند النجاح.</span>
      </div>

      {#if ai.testState}
        <div class={{ 'result-box': true, 'is-ok': ai.testState.ok, 'is-error': !ai.testState.ok }} role="status">
          <Icon name={ai.testState.ok ? 'check' : 'alert'} size={17} />
          <div class="result-text">
            <div>{ai.testState.message}</div>
            {#if ai.testState.ok && ai.testState.modelsCount === 0}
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
              {let active = $derived(ai.draft.toolMode === m.value)}
              <button
                type="button"
                class={{ mode: true, active }}
                role="radio"
                aria-checked={active}
                onclick={() => (ai.draft.toolMode = m.value)}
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
          {#if ai.draft.supportsTools === false}
            <div class="warn-box">
              <Icon name="alert" size={16} />
              <span>
                سجّل التطبيق أن هذا المزوّد رفض استدعاء الأدوات في محاولة سابقة، لذا يعمل المساعد
                الآن بوضع السياق المختصر.
              </span>
              <button type="button" class="btn btn-outline btn-sm" onclick={ai.retryTools}>
                إعادة المحاولة بالأدوات
              </button>
            </div>
          {/if}
        </div>

        <div class="switch-list">
          <label class="switch switch-row">
            <input type="checkbox" bind:checked={ai.draft.redactPersonal} />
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
            <input type="checkbox" bind:checked={ai.draft.includeContact} />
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
            <span class="tiny faint num ltr">{ai.customCount} / 2000</span>
          </div>
          <textarea
            id="ai-instructions"
            class="textarea"
            rows="3"
            maxlength="2000"
            placeholder="مثال: أجب باختصار، وركّز على الجدول والامتحانات، واذكر التواريخ دائماً."
            bind:value={ai.draft.customInstructions}
          ></textarea>
          <p class="hint">تُضاف هذه التعليمات إلى تعليمات المساعد الأساسية في كل محادثة.</p>
        </div>
      </div>

      <div class="save-bar">
        <div class="save-state">
          {#if ai.dirty}
            <span class="chip chip-warn"><Icon name="alert" size={12} /> لديك تغييرات غير محفوظة</span>
          {:else}
            <span class="chip chip-success"><Icon name="check" size={12} /> الإعدادات محفوظة</span>
          {/if}
        </div>
        <div class="save-actions">
          <button
            type="button"
            class="btn btn-ghost"
            onclick={ai.discardChanges}
            disabled={!ai.dirty || ai.saving || ai.testing || ai.listing}
          >
            إلغاء التغييرات
          </button>
          <button
            type="button"
            class="btn btn-primary"
            onclick={ai.saveSettings}
            disabled={!ai.dirty || !ai.hasProvider || ai.saving || ai.testing || ai.listing}
          >
            {#if ai.saving}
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

<style>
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
  @media (max-width: 899px) {
    .settings-section {
      display: none;
    }
    .settings-section.active {
      display: block;
    }
  }
</style>
