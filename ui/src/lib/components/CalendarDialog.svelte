<script lang="ts">
  import { app } from '../stores/app.svelte';
  import Icon from './Icon.svelte';

  function close(): void {
    app.calendarResult = null;
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && app.calendarResult) {
      e.preventDefault();
      close();
    }
  }

  const res = $derived(app.calendarResult);
  const kindLabel = $derived.by(() => {
    const kind = res?.kind;
    if (kind === 'exams') return 'جدول الامتحانات';
    if (kind === 'timetable') return 'جدول المحاضرات';
    return 'التقويم';
  });
</script>

<svelte:window onkeydown={onKeydown} />

{#if res}
  <div class="cal-overlay" role="presentation">
    <button type="button" class="cal-backdrop" onclick={close} aria-label="إغلاق النافذة" tabindex="-1"></button>
    <div class="cal-dialog" role="dialog" aria-modal="true" aria-labelledby="cal-dialog-title">
      <div class="cal-icon"><Icon name="calendar" size={26} /></div>
      <h2 id="cal-dialog-title" class="cal-title">تم إنشاء ملف التقويم</h2>
      <p class="cal-sub">
        ملف <span class="ltr">.ics</span> لـ {kindLabel} يتضمّن {res.events} {res.events === 1 ? 'موعد' : 'مواعيد'}،
        يمكنك استيراده في {app.isAndroid ? 'تطبيق التقويم على هاتفك' : 'تقويم Windows أو Google Calendar'}.
      </p>
      <div class="cal-file">
        <span class="cal-file-ic"><Icon name="calendar" size={17} /></span>
        <div class="cal-file-text">
          <div class="cal-file-name">{res.fileName}</div>
          <div class="cal-file-path ltr">{app.isAndroid ? res.fileName : res.path}</div>
        </div>
      </div>
      <div class="cal-actions">
        <button type="button" class="btn btn-primary" onclick={() => app.openCalendarResult()}>
          <Icon name="download" size={16} /> {app.isAndroid ? 'فتح الملف' : 'فتح المجلد'}
        </button>
        {#if app.isAndroid}
          <button type="button" class="btn btn-outline" onclick={() => app.shareCalendarResult()}>
            <Icon name="share" size={16} /> مشاركة
          </button>
        {/if}
        <button type="button" class="btn btn-outline" onclick={close}>إغلاق</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .cal-overlay {
    position: fixed;
    inset: 0;
    z-index: 330;
    display: grid;
    place-items: center;
    padding: 20px;
    animation: cal-fade 0.18s ease;
  }
  .cal-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: none;
    background: rgba(15, 17, 21, 0.48);
    backdrop-filter: blur(3px);
    cursor: default;
  }
  .cal-dialog {
    position: relative;
    z-index: 1;
    width: min(460px, 100%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 26px 24px 22px;
    border-radius: 20px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    text-align: center;
    animation: cal-in 0.22s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .cal-icon {
    width: 56px;
    height: 56px;
    border-radius: 18px;
    display: grid;
    place-items: center;
    background: var(--success-soft);
    color: var(--success);
  }
  .cal-title {
    font-size: 18px;
    font-weight: 800;
    color: var(--text);
  }
  .cal-sub {
    font-size: 13px;
    line-height: 1.85;
    color: var(--text-muted);
    max-width: 360px;
  }
  .cal-file {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--bg-soft);
    border: 1px solid var(--border);
    text-align: start;
  }
  .cal-file-ic {
    flex: none;
    display: inline-flex;
    color: var(--accent);
  }
  .cal-file-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .cal-file-name {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .cal-file-path {
    font-size: 10.5px;
    color: var(--text-faint);
    direction: ltr;
    text-align: start;
    overflow-wrap: anywhere;
  }
  .cal-actions {
    width: 100%;
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .cal-actions :global(.btn) {
    flex: 1;
    height: 40px;
  }
  @keyframes cal-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
  @keyframes cal-in {
    from {
      opacity: 0;
      transform: translateY(12px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .cal-overlay,
    .cal-dialog {
      animation: none;
    }
  }
</style>
