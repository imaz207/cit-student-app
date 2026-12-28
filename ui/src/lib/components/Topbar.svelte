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
</script>

<header class="topbar">
  <div class="tb-title">
    <h1>{SCREEN_TITLES[app.screen]}</h1>
    {#if showTerm}
      <span class="chip chip-accent">{app.term}</span>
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
      class="btn btn-ghost btn-icon"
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
  .print-btn {
    flex: none;
    margin-inline-start: 2px;
    height: 32px;
    gap: 6px;
    color: var(--text);
  }
  .print-btn:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--accent-soft);
  }
  .tb-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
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
  @media (max-width: 1000px) {
    .print-label {
      display: none;
    }
    .print-btn {
      width: 32px;
      padding: 0;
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
</style>
