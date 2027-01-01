<script lang="ts">
  import { onMount } from 'svelte';
  import { api, toApiError } from '../api';
  import { app } from '../stores/app.svelte';
  import type { RemindersSettings } from '../types';
  import Icon from './Icon.svelte';

  let { active = false }: { active?: boolean } = $props();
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
      const saved = await api.remindersSettingsSet(next);
      if (app.locked) return;
      reminders = saved;
      if (patch.enabled === true && app.isAndroid) {
        try {
          const perm = await api.androidRequestReminderPermissions();
          if (!perm.notifications && !app.locked) {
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
      if (app.locked) return;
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
      if (app.locked) return;
      app.toast(
        'success',
        app.isAndroid
          ? 'أُرسل إشعار تجريبي — تحقق من شريط الإشعارات.'
          : 'أُرسل إشعار تجريبي — تحقق من إشعارات Windows.',
      );
    } catch (e) {
      if (!app.locked) app.toast('error', toApiError(e).message, 6000);
    } finally {
      reminderTesting = false;
    }
  }
  onMount(() => {
    void loadReminders();
  });
</script>
  <section class={{ card: true, 'settings-section': true, active }}>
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

<style>
  .lead {
    font-size: 13.5px;
    line-height: 1.9;
    margin-top: -4px;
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
  .result-box.is-error {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .result-text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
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
  @media (max-width: 899px) {
    .settings-section {
      display: none;
    }
    .settings-section.active {
      display: block;
    }
  }
</style>
