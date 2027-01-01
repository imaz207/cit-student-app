<script lang="ts">
  import { tick } from 'svelte';
  import { app, SCREEN_TITLES, type Screen } from '../stores/app.svelte';
  import { buildSearchResults, kindLabel, type SearchContext, type SearchResult } from '../search';
  import { modalAttachment } from '../a11y/overlay';
  import Icon from './Icon.svelte';

  let query = $state('');
  let active = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);
  let listEl = $state<HTMLDivElement | null>(null);

  const ctx = $derived<SearchContext>({
    screens: (Object.keys(SCREEN_TITLES) as Screen[]).map((screen) => ({
      screen,
      title: SCREEN_TITLES[screen],
    })),
    courses: (app.cached?.courses?.courses ?? []).map((c) => ({
      key: c.key,
      code: c.code,
      name: c.name,
    })),
    announcements: app.announcements.map((a) => ({
      id: a.id,
      title: a.title,
      category: a.category,
      excerpt: a.excerpt,
    })),
    hasPin: app.hasPin,
  });

  const results = $derived(buildSearchResults(query, ctx));

  $effect(() => {
    // Reset highlight whenever the query changes.
    void query;
    active = 0;
  });

  $effect(() => {
    if (app.quickSearchOpen) {
      query = '';
      active = 0;
      void tick().then(() => inputEl?.focus());
    }
  });

  $effect(() => {
    if (!app.quickSearchOpen) return;
    const idx = active;
    const list = listEl;
    if (!list) return;
    const el = list.querySelector<HTMLElement>(`[data-idx="${idx}"]`);
    el?.scrollIntoView({ block: 'nearest' });
  });

  function close(): void {
    app.closeQuickSearch();
  }

  function run(r: SearchResult): void {
    const action = r.action;
    switch (action.type) {
      case 'screen':
        close();
        app.go(action.screen);
        break;
      case 'course':
        close();
        app.courseFocus = { key: action.key, tab: null, nonce: Date.now() };
        app.go('courses');
        break;
      case 'announcement':
        close();
        app.focusAnnouncement(action.id);
        break;
      case 'action':
        switch (action.action) {
          case 'sync':
            close();
            void app.syncNow({ manual: true });
            break;
          case 'theme':
            app.toggleTheme();
            break;
          case 'settings':
            close();
            app.go('settings');
            break;
          case 'lock':
            close();
            void app.lockNow();
            break;
        }
        break;
    }
  }

  function onInputKeydown(e: KeyboardEvent): void {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (results.length > 0) active = (active + 1) % results.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (results.length > 0) active = (active - 1 + results.length) % results.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const r = results[active];
      if (r) run(r);
    }
  }
</script>

{#if app.quickSearchOpen}
  <div class="qs-overlay" role="presentation" {@attach modalAttachment({ onClose: close })}>
    <button type="button" class="qs-backdrop" onclick={close} aria-label="إغلاق البحث السريع" tabindex="-1"></button>
    <div class="qs-panel" role="dialog" aria-modal="true" aria-label="البحث السريع">
      <div class="qs-input-row">
        <span class="qs-search-ic"><Icon name="search" size={18} /></span>
        <input
          bind:this={inputEl}
          class="qs-input"
          type="text"
          placeholder="ابحث عن شاشة، مقرر، إعلان، أو إجراء…"
          bind:value={query}
          onkeydown={onInputKeydown}
          autocomplete="off"
          spellcheck="false"
          aria-label="البحث السريع"
          role="combobox"
          aria-expanded="true"
          aria-autocomplete="list"
          aria-controls="qs-listbox"
          aria-activedescendant={results.length > 0 ? `qs-opt-${active}` : undefined}
          data-autofocus
        />
        <kbd class="qs-kbd">Esc</kbd>
      </div>

      {#if results.length === 0}
        <div class="qs-empty">
          <Icon name="search" size={22} />
          <p>لا توجد نتائج مطابقة لـ «{query.trim()}»</p>
          <span class="tiny faint">جرّب اسم مقرر، رمزه، أو عنوان إعلان.</span>
        </div>
      {:else}
        <div class="qs-list" bind:this={listEl} id="qs-listbox" role="listbox" aria-label="نتائج البحث">
          {#each results as r, i (r.id)}
            <button
              type="button"
              id={`qs-opt-${i}`}
              class={{ 'qs-item': true, active: i === active }}
              role="option"
              aria-selected={i === active}
              tabindex="-1"
              data-idx={i}
              onmouseenter={() => (active = i)}
              onclick={() => run(r)}
            >
              <span class="qs-item-ic"><Icon name={r.icon} size={17} /></span>
              <span class="qs-item-text">
                <span class="qs-item-title">{r.title}</span>
                <span class="qs-item-sub">{r.subtitle}</span>
              </span>
              <span class="qs-kind">{kindLabel(r.kind)}</span>
            </button>
          {/each}
        </div>
      {/if}

      <div class="qs-foot">
        <span><kbd>↑</kbd><kbd>↓</kbd> التنقل</span>
        <span><kbd>Enter</kbd> فتح</span>
        <span><kbd>Esc</kbd> إغلاق</span>
        <span class="qs-foot-note">البحث محلي بالكامل — دون اتصال</span>
      </div>
    </div>
  </div>
{/if}

<style>
  .qs-overlay {
    position: fixed;
    inset: 0;
    z-index: 340;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 11vh 20px 20px;
    animation: qs-fade 0.15s ease;
  }
  .qs-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: none;
    background: rgba(15, 17, 21, 0.46);
    backdrop-filter: blur(3px);
    cursor: default;
  }
  .qs-panel {
    position: relative;
    z-index: 1;
    width: min(620px, 100%);
    max-height: min(72vh, 560px);
    display: flex;
    flex-direction: column;
    border-radius: 18px;
    overflow: hidden;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    animation: qs-in 0.2s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .qs-input-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 16px;
    border-bottom: 1px solid var(--border);
    flex: none;
  }
  .qs-input-row:focus-within {
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .qs-search-ic {
    display: inline-flex;
    color: var(--text-faint);
    flex: none;
  }
  .qs-input {
    flex: 1;
    min-width: 0;
    height: 54px;
    border: none;
    outline: none;
    background: transparent;
    color: var(--text);
    font-family: inherit;
    font-size: 15px;
    font-weight: 500;
  }
  .qs-input::placeholder {
    color: var(--text-faint);
  }
  .qs-kbd {
    flex: none;
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text-muted);
    font-size: 10.5px;
    font-family: inherit;
    direction: ltr;
  }
  .qs-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .qs-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px 10px;
    border: none;
    border-radius: 11px;
    background: transparent;
    color: var(--text);
    text-align: start;
    transition: background-color 0.1s ease;
  }
  .qs-item.active {
    background: var(--accent-soft);
  }
  .qs-item-ic {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--bg-soft);
    color: var(--text-muted);
  }
  .qs-item.active .qs-item-ic {
    background: var(--bg-elevated);
    color: var(--accent);
  }
  .qs-item-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    line-height: 1.5;
  }
  .qs-item-title {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .qs-item-sub {
    font-size: 11.5px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .qs-kind {
    flex: none;
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--bg-soft);
    color: var(--text-faint);
    font-size: 10.5px;
    font-weight: 600;
  }
  .qs-item.active .qs-kind {
    background: var(--accent-soft-2);
    color: var(--accent);
  }
  .qs-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 34px 20px;
    color: var(--text-muted);
    text-align: center;
  }
  .qs-empty p {
    font-size: 13.5px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .qs-foot {
    flex: none;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    padding: 9px 14px;
    border-top: 1px solid var(--border);
    background: var(--bg-soft);
    font-size: 11px;
    color: var(--text-muted);
  }
  .qs-foot kbd {
    display: inline-block;
    padding: 1px 5px;
    margin-inline-end: 3px;
    border-radius: 5px;
    border: 1px solid var(--border);
    background: var(--bg-elevated);
    font-family: inherit;
    font-size: 10px;
    color: var(--text-muted);
    direction: ltr;
  }
  .qs-foot-note {
    margin-inline-start: auto;
    color: var(--text-faint);
  }
  @keyframes qs-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
  @keyframes qs-in {
    from {
      opacity: 0;
      transform: translateY(-10px) scale(0.98);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .qs-overlay,
    .qs-panel {
      animation: none;
    }
  }
  @media (max-width: 899px) {
    .qs-overlay {
      align-items: flex-end;
      padding: 0;
    }
    .qs-panel {
      width: 100%;
      max-width: none;
      max-height: 86vh;
      border-radius: 22px 22px 0 0;
      border-bottom: none;
      animation: qs-sheet-in 0.24s cubic-bezier(0.2, 0.85, 0.25, 1);
    }
    .qs-input-row {
      padding: 4px 16px 0;
      gap: 12px;
    }
    .qs-input {
      height: 58px;
      font-size: 16px;
    }
    .qs-kbd {
      display: none;
    }
    .qs-item {
      padding: 11px 10px;
      gap: 12px;
    }
    .qs-item-title {
      font-size: 15px;
    }
    .qs-item-sub {
      font-size: 12.5px;
    }
    .qs-list {
      padding: 8px 8px calc(10px + env(safe-area-inset-bottom, 0px));
    }
    .qs-foot {
      display: none;
    }
    .qs-empty p {
      font-size: 15px;
    }
  }
  @keyframes qs-sheet-in {
    from {
      transform: translateY(100%);
    }
    to {
      transform: none;
    }
  }
</style>
