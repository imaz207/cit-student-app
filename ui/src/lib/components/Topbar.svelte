<script lang="ts">
  import { app, SCREEN_TITLES, PRINTABLE_SCREENS } from '../stores/app.svelte';
  import { SECTION_LABELS, formatRelativeShort, formatClock } from '../format';
  import Icon from './Icon.svelte';

  const printable = $derived(PRINTABLE_SCREENS.has(app.screen));

  const syncText = $derived.by(() => {
    if (app.syncRunning) {
      const sec = app.runningSection;
      return sec ? `جارٍ تحديث ${SECTION_LABELS[sec] ?? sec}…` : 'جارٍ التحديث…';
    }
    if (app.syncError) return 'تعذّر التحديث — يتم عرض البيانات المحفوظة';
    const ts = app.cached?.lastSyncedAt;
    if (ts) return `آخر تحديث ${formatRelativeShort(ts)} ${formatClock(ts)}`;
    return 'لم تتم المزامنة بعد';
  });

  const showTerm = $derived(
    app.term.length > 0 && app.screen !== 'settings' && app.screen !== 'chat',
  );

  const calendarKind = $derived.by<'timetable' | 'exams' | null>(() => {
    if (app.screen === 'timetable') return 'timetable';
    if (app.screen === 'exams') return 'exams';
    return null;
  });
</script>

<header class="topbar">
  <div class="tb-title">
    <h1>{SCREEN_TITLES[app.screen]}</h1>
    {#if showTerm}
      <span class="chip chip-accent">{app.term}</span>
    {/if}
    {#if calendarKind}
      <button
        type="button"
        class="btn btn-outline btn-sm cal-btn"
        onclick={() => app.exportCalendar(calendarKind)}
        disabled={app.calendarBusy}
        title="تصدير المواعيد كملف تقويم (.ics) لاستيرادها في تطبيق التقويم"
      >
        {#if app.calendarBusy}
          <span class="spinner spinner-sm"></span>
        {:else}
          <Icon name="calendar" size={15} />
        {/if}
        <span class="cal-label">{app.calendarBusy ? 'جارٍ التصدير…' : 'تصدير .ics'}</span>
      </button>
    {/if}
    {#if printable}
      <button
        type="button"
        class="btn btn-outline btn-sm print-btn"
        onclick={() => app.exportPdf()}
        disabled={app.pdfBusy}
        title="حفظ هذه الشاشة كملف PDF مصمم"
      >
        {#if app.pdfBusy}
          <span class="spinner spinner-sm"></span>
        {:else}
          <Icon name="printer" size={15} />
        {/if}
        <span class="print-label">{app.pdfBusy ? 'جارٍ إنشاء PDF…' : 'حفظ PDF'}</span>
      </button>
    {/if}
  </div>

  <div class="tb-actions">
    <button
      type="button"
      class="search-trigger"
      onclick={() => app.openQuickSearch()}
      title="البحث السريع (Ctrl+K)"
      aria-label="البحث السريع"
    >
      <Icon name="search" size={15} />
      <span class="search-trigger-text">بحث سريع…</span>
      <kbd class="search-trigger-kbd">Ctrl K</kbd>
    </button>

    {#if app.updateAvailable}
      <div class="update-pill" role="status">
        <button
          type="button"
          class="update-main"
          onclick={() => app.openUpdate()}
          title="فتح صفحة تنزيل الإصدار الجديد في المتصفح"
        >
          <Icon name="download" size={15} />
          <span class="update-text">إصدار جديد {app.updateInfo?.latestVersion}</span>
        </button>
        <button
          type="button"
          class="update-close"
          onclick={() => app.dismissUpdate()}
          aria-label="إخفاء إشعار التحديث"
          title="إخفاء"
        >
          <Icon name="x" size={13} />
        </button>
      </div>
    {/if}

    <div
      class={{ 'sync-chip': true, 'is-error': !!app.syncError && !app.syncRunning, 'is-busy': app.syncRunning }}
      title={app.syncError ?? syncText}
      role="status"
    >
      {#if app.syncRunning}
        <span class="spinner spinner-sm"></span>
      {:else if app.syncError}
        <Icon name="alert" size={15} />
      {:else}
        <span class="sync-dot"></span>
      {/if}
      <span class="sync-text">{syncText}</span>
    </div>

    <button
      type="button"
      class="btn btn-outline btn-icon"
      onclick={() => app.syncNow({ manual: true })}
      disabled={app.syncRunning}
      title="تحديث البيانات من المنظومة"
      aria-label="تحديث البيانات"
    >
      <span class={{ 'refresh-icon': true, spinning: app.syncRunning }}>
        <Icon name="refresh" size={18} />
      </span>
    </button>

    <button
      type="button"
      class="btn btn-ghost btn-icon theme-btn"
      onclick={() => app.toggleTheme()}
      title={app.theme === 'dark' ? 'المظهر الفاتح' : 'المظهر الداكن'}
      aria-label="تبديل المظهر"
    >
      <Icon name={app.theme === 'dark' ? 'sun' : 'moon'} size={18} />
    </button>
  </div>
</header>

<style>
  .topbar {
    flex: none;
    height: 64px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 0 28px;
    background: var(--bg);
    border-bottom: 1px solid var(--border);
  }
  .tb-title {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .tb-title h1 {
    font-size: 20px;
    font-weight: 800;
    line-height: 1.3;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tb-title .chip {
    flex: none;
  }
  .print-btn,
  .cal-btn {
    flex: none;
    margin-inline-start: 2px;
    height: 32px;
    gap: 6px;
    color: var(--text);
  }
  .print-btn:hover:not(:disabled),
  .cal-btn:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--accent-soft);
  }
  .search-trigger {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    padding: 0 8px 0 11px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--bg-elevated);
    color: var(--text-muted);
    font-family: inherit;
    font-size: 12.5px;
    font-weight: 500;
    transition:
      border-color 0.15s ease,
      color 0.15s ease,
      background-color 0.15s ease;
  }
  .search-trigger:hover {
    border-color: var(--border-strong);
    color: var(--text);
    background: var(--bg-hover);
  }
  .search-trigger-text {
    white-space: nowrap;
  }
  .search-trigger-kbd {
    padding: 1px 6px;
    border-radius: 5px;
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text-faint);
    font-family: inherit;
    font-size: 10px;
    font-weight: 600;
    direction: ltr;
  }
  .tb-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }
  .update-pill {
    display: inline-flex;
    align-items: center;
    height: 34px;
    border-radius: 999px;
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
    color: var(--accent);
    overflow: hidden;
    animation: update-in 0.3s cubic-bezier(0.2, 0.75, 0.2, 1) both;
  }
  .update-main {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 100%;
    padding: 0 4px 0 12px;
    border: none;
    background: transparent;
    color: inherit;
    font-size: 12.5px;
    font-weight: 700;
    white-space: nowrap;
    cursor: pointer;
    transition: background-color 0.15s ease;
  }
  .update-main:hover {
    background: var(--accent-soft-2);
  }
  .update-close {
    display: inline-grid;
    place-items: center;
    width: 26px;
    height: 100%;
    border: none;
    background: transparent;
    color: inherit;
    opacity: 0.7;
    cursor: pointer;
    transition: opacity 0.15s ease, background-color 0.15s ease;
  }
  .update-close:hover {
    opacity: 1;
    background: var(--accent-soft-2);
  }
  @keyframes update-in {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.96);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .sync-chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    padding: 0 13px;
    border-radius: 999px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text-muted);
    font-size: 12.5px;
    font-weight: 600;
    max-width: 320px;
  }
  .sync-text {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sync-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 0 3px var(--success-soft);
    flex: none;
  }
  .sync-chip.is-busy {
    color: var(--accent);
    background: var(--accent-soft);
    border-color: transparent;
  }
  .sync-chip.is-error {
    color: var(--danger);
    background: var(--danger-soft);
    border-color: transparent;
  }
  .refresh-icon {
    display: inline-flex;
  }
  .refresh-icon.spinning {
    animation: spin 0.9s linear infinite;
  }

  @media (max-width: 1040px) {
    .topbar {
      padding: 0 18px;
    }
    .sync-chip {
      max-width: 250px;
    }
  }
  @media (max-width: 1120px) {
    .print-label,
    .cal-label {
      display: none;
    }
    .print-btn,
    .cal-btn {
      width: 32px;
      padding: 0;
    }
    .search-trigger-text,
    .search-trigger-kbd {
      display: none;
    }
    .search-trigger {
      width: 34px;
      padding: 0;
      justify-content: center;
    }
  }
  @media (max-width: 1080px) {
    .update-text {
      display: none;
    }
    .update-main {
      padding: 0 6px 0 10px;
    }
  }
  @media (max-width: 900px) {
    .sync-chip {
      padding: 0 10px;
    }
    .sync-chip .sync-text {
      display: none;
    }
  }
  @media (max-width: 899px) {
    .topbar {
      height: calc(56px + env(safe-area-inset-top, 0px));
      padding: 0 12px;
      padding-top: env(safe-area-inset-top, 0px);
      gap: 8px;
    }
    .tb-title {
      flex: 1;
      gap: 8px;
    }
    .tb-title h1 {
      font-size: 18px;
    }
    .tb-title .chip {
      display: none;
    }
    .tb-actions {
      gap: 4px;
    }
    .sync-chip {
      display: none;
    }
    .theme-btn {
      display: none;
    }
    .search-trigger {
      width: 38px;
      height: 38px;
      padding: 0;
      justify-content: center;
      border-radius: 12px;
    }
    .search-trigger-text,
    .search-trigger-kbd {
      display: none;
    }
    .tb-actions .btn-icon,
    .tb-actions .btn {
      height: 38px;
    }
    .tb-actions .btn-icon {
      width: 38px;
    }
    .print-btn,
    .cal-btn {
      width: 38px;
      height: 36px;
      padding: 0;
    }
    .print-label,
    .cal-label {
      display: none;
    }
    .update-pill {
      height: 36px;
    }
    .update-text {
      display: none;
    }
    .update-main {
      padding: 0 8px;
    }
    .update-close {
      width: 24px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .update-pill {
      animation: none;
    }
  }
</style>
