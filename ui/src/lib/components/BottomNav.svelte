<script lang="ts">
  import { app, type Screen } from '../stores/app.svelte';
  import type { SectionKey } from '../types';
  import Icon from './Icon.svelte';

  const tabs: { screen: Screen; label: string; icon: string; section?: SectionKey }[] = [
    { screen: 'dashboard', label: 'الرئيسية', icon: 'home', section: 'dashboard' },
    { screen: 'timetable', label: 'الجدول', icon: 'calendar', section: 'timetable' },
    { screen: 'exams', label: 'الامتحانات', icon: 'exam', section: 'exams' },
  ];

  const moreScreens: Screen[] = [
    'courses',
    'transcript',
    'plan',
    'contact',
    'result',
    'announcements',
    'chat',
    'settings',
  ];

  const moreActive = $derived(moreScreens.includes(app.screen));

  function dotClass(section: SectionKey | undefined): string {
    if (!section) return '';
    const st = app.sectionStatus(section);
    if (st.kind === 'running') return 'dot-run';
    if (st.kind === 'failed') return 'dot-danger';
    if (st.kind === 'blocked') return 'dot-warn';
    if (st.kind === 'unavailable') return 'dot-muted';
    return '';
  }
</script>

<nav class="bottom-nav" aria-label="التنقل الرئيسي">
  {#each tabs as tab (tab.screen)}
    {let dot = $derived(dotClass(tab.section))}
    <button
      type="button"
      class={{ 'bn-item': true, active: app.screen === tab.screen }}
      aria-current={app.screen === tab.screen ? 'page' : undefined}
      onclick={() => app.go(tab.screen)}
    >
      <span class="bn-icon">
        <Icon name={tab.icon} size={22} />
        {#if dot}
          <span class="bn-dot {dot}"></span>
        {/if}
      </span>
      <span class="bn-label">{tab.label}</span>
    </button>
  {/each}
  <button
    type="button"
    class={{ 'bn-item': true, active: moreActive || app.mobileMoreOpen }}
    aria-expanded={app.mobileMoreOpen}
    onclick={() => (app.mobileMoreOpen = !app.mobileMoreOpen)}
  >
    <span class="bn-icon"><Icon name="grid" size={22} /></span>
    <span class="bn-label">المزيد</span>
  </button>
</nav>

<style>
  .bottom-nav {
    position: fixed;
    inset-inline: 0;
    bottom: 0;
    z-index: 130;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    height: calc(62px + env(safe-area-inset-bottom, 0px));
    padding: 4px 8px env(safe-area-inset-bottom, 0px);
    background: color-mix(in srgb, var(--bg-elevated) 94%, transparent);
    border-top: 1px solid var(--border);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    box-shadow: 0 -10px 28px -18px rgba(31, 26, 18, 0.28);
  }
  .bn-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    padding: 0;
    border-radius: 12px;
    transition: color 0.15s ease, background-color 0.15s ease;
    -webkit-tap-highlight-color: transparent;
  }
  .bn-item:active {
    background: var(--bg-soft);
  }
  .bn-item.active {
    color: var(--accent);
  }
  .bn-icon {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 24px;
  }
  .bn-label {
    font-size: 11px;
    font-weight: 700;
    line-height: 1.3;
  }
  .bn-item.active .bn-label {
    font-weight: 800;
  }
  .bn-item.active .bn-icon::before {
    content: '';
    position: absolute;
    inset: -6px -14px;
    border-radius: 999px;
    background: var(--accent-soft);
    z-index: -1;
  }
  .bn-dot {
    position: absolute;
    top: -2px;
    inset-inline-end: -5px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    box-shadow: 0 0 0 2px var(--bg-elevated);
  }
  .dot-run {
    background: #fb923c;
    animation: blink 1s ease-in-out infinite;
  }
  .dot-danger {
    background: #f87171;
  }
  .dot-warn {
    background: #fbbf24;
  }
  .dot-muted {
    background: #6b7280;
  }
</style>
