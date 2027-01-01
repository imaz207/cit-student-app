<script lang="ts">
  import { onMount } from 'svelte';
  import { toApiError } from '../api';
  import { app } from '../stores/app.svelte';
  import type { Note } from '../stores/aiSettingsDraft.svelte';
  import Icon from './Icon.svelte';

  let { active = false }: { active?: boolean } = $props();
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
      if (app.locked) return;
      clearPinFields();
      pinNote = {
        ok: true,
        text: hadPin ? 'تم تحديث رمز PIN.' : 'تم تعيين رمز PIN. سيُطلب عند تشغيل التطبيق.',
      };
      app.toast('success', hadPin ? 'تم تحديث رمز PIN.' : 'تم تفعيل قفل التطبيق برمز PIN.');
    } catch (e) {
      if (!app.locked) pinNote = { ok: false, text: toApiError(e).message };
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
      if (app.locked) return;
      clearPinFields();
      confirmRemovePin = false;
      pinNote = { ok: true, text: 'تمت إزالة قفل PIN من هذا الجهاز.' };
      app.toast('success', 'تمت إزالة قفل PIN.');
    } catch (e) {
      if (!app.locked) pinNote = { ok: false, text: toApiError(e).message };
    } finally {
      pinBusy = false;
    }
  }

  async function lockNow(): Promise<void> {
    pinNote = null;
    await app.lockNow();
  }
  onMount(() => {
    void app.loadSecurity();
  });
</script>
  <section class={{ card: true, 'settings-section': true, active }}>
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

<style>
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
  @media (max-width: 899px) {
    .settings-section {
      display: none;
    }
    .settings-section.active {
      display: block;
    }
  }
</style>
