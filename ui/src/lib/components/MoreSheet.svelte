<script lang="ts">
  import { app, SCREEN_TITLES, type Screen } from '../stores/app.svelte';
  import Icon from './Icon.svelte';

  const items: { screen: Screen; icon: string }[] = [
    { screen: 'announcements', icon: 'megaphone' },
    { screen: 'courses', icon: 'book' },
    { screen: 'transcript', icon: 'award' },
    { screen: 'plan', icon: 'map' },
    { screen: 'contact', icon: 'message' },
    { screen: 'result', icon: 'shield' },
    { screen: 'chat', icon: 'sparkles' },
    { screen: 'settings', icon: 'settings' },
  ];

  function close(): void {
    app.mobileMoreOpen = false;
  }

  function go(screen: Screen): void {
    close();
    app.go(screen);
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && app.mobileMoreOpen) {
      e.preventDefault();
      close();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if app.mobileMoreOpen && app.isMobile}
  <div class="more-overlay" role="presentation">
    <button type="button" class="more-backdrop" onclick={close} aria-label="إغلاق القائمة" tabindex="-1"></button>
    <div class="more-sheet" role="dialog" aria-modal="true" aria-label="المزيد">
      <span class="more-handle" aria-hidden="true"></span>
      <div class="more-head">
        <div class="more-head-text">
          <div class="more-title">المزيد</div>
          <div class="more-sub">{app.studentName || SCREEN_TITLES[app.screen]}</div>
        </div>
        <button type="button" class="btn btn-ghost btn-icon" onclick={close} aria-label="إغلاق">
          <Icon name="x" size={19} />
        </button>
      </div>

      <div class="more-grid">
        {#each items as it (it.screen)}
          <button
            type="button"
            class={{ 'more-item': true, active: app.screen === it.screen }}
            onclick={() => go(it.screen)}
          >
            <span class="more-ic"><Icon name={it.icon} size={21} /></span>
            <span class="more-label">{SCREEN_TITLES[it.screen]}</span>
          </button>
        {/each}
      </div>

      <div class="more-foot">
        <button type="button" class="more-pill" onclick={() => app.toggleTheme()}>
          <Icon name={app.theme === 'dark' ? 'sun' : 'moon'} size={17} />
          {app.theme === 'dark' ? 'المظهر الفاتح' : 'المظهر الداكن'}
        </button>
        {#if app.hasPin}
          <button
            type="button"
            class="more-pill"
            onclick={() => {
              close();
              void app.lockNow();
            }}
          >
            <Icon name="lock" size={17} />
            قفل التطبيق
          </button>
        {/if}
        {#if app.updateAvailable}
          <button
            type="button"
            class="more-pill is-accent"
            onclick={() => {
              close();
              void app.openUpdate();
            }}
          >
            <Icon name="download" size={17} />
            إصدار جديد {app.updateInfo?.latestVersion}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .more-overlay {
    position: fixed;
    inset: 0;
    z-index: 190;
    display: flex;
    align-items: flex-end;
    justify-content: center;
  }
  .more-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: none;
    background: rgba(15, 17, 21, 0.5);
    backdrop-filter: blur(2px);
    animation: more-fade 0.18s ease;
  }
  .more-sheet {
    position: relative;
    z-index: 1;
    width: min(640px, 100%);
    max-height: 86vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 8px 16px calc(18px + env(safe-area-inset-bottom, 0px));
    border-radius: 24px 24px 0 0;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-bottom: none;
    box-shadow: var(--shadow-lg);
    animation: more-up 0.24s cubic-bezier(0.2, 0.85, 0.25, 1);
  }
  .more-handle {
    width: 42px;
    height: 4px;
    border-radius: 999px;
    background: var(--border-strong);
    margin: 2px auto 0;
  }
  .more-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .more-title {
    font-size: 18px;
    font-weight: 800;
    color: var(--text);
  }
  .more-sub {
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .more-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }
  .more-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 7px;
    padding: 12px 4px 10px;
    border-radius: 16px;
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text);
    font-family: inherit;
    text-align: center;
    transition: border-color 0.15s ease, background-color 0.15s ease;
  }
  .more-item:active {
    background: var(--bg-hover);
  }
  .more-item.active {
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    background: var(--accent-soft);
  }
  .more-ic {
    width: 40px;
    height: 40px;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background: var(--bg-elevated);
    color: var(--accent);
    box-shadow: var(--shadow-sm);
  }
  .more-label {
    font-size: 11.5px;
    font-weight: 700;
    line-height: 1.35;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .more-foot {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 4px;
  }
  .more-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 38px;
    padding: 0 14px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text);
    font-family: inherit;
    font-size: 13px;
    font-weight: 600;
  }
  .more-pill.is-accent {
    border-color: transparent;
    background: var(--accent-soft);
    color: var(--accent);
  }
  @keyframes more-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
  @keyframes more-up {
    from {
      transform: translateY(100%);
    }
    to {
      transform: none;
    }
  }
  @media (max-width: 370px) {
    .more-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
</style>
