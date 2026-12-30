<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../stores/app.svelte';
  import { assistant } from '../stores/assistant.svelte';
  import Assistant from './Assistant.svelte';
  import Icon from './Icon.svelte';

  const SIZE_KEY = 'cit.chatSize';
  const MIN_W = 330;
  const MIN_H = 400;
  const MAX_W = 760;
  const MAX_H = 900;

  type ResizeMode = 'top' | 'right' | 'corner';

  let size = $state<{ w: number; h: number }>({ w: 392, h: 588 });
  let resizing = $state(false);
  let drag: { mode: ResizeMode; x: number; y: number; w: number; h: number } | null = null;

  function clampW(w: number): number {
    const max = Math.max(280, Math.min(MAX_W, window.innerWidth - 40));
    return Math.round(Math.min(max, Math.max(MIN_W, w)));
  }

  function clampH(h: number): number {
    const max = Math.max(320, Math.min(MAX_H, window.innerHeight - 108));
    return Math.round(Math.min(max, Math.max(MIN_H, h)));
  }

  function readSize(): { w: number; h: number } {
    try {
      const raw = localStorage.getItem(SIZE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as { w?: unknown; h?: unknown };
        const w = Number(parsed.w);
        const h = Number(parsed.h);
        if (Number.isFinite(w) && Number.isFinite(h)) return { w: clampW(w), h: clampH(h) };
      }
    } catch {
      /* ignore corrupted storage */
    }
    return { w: clampW(392), h: clampH(588) };
  }

  onMount(() => {
    size = readSize();
    const onWinResize = (): void => {
      size = { w: clampW(size.w), h: clampH(size.h) };
    };
    window.addEventListener('resize', onWinResize);
    return () => {
      window.removeEventListener('resize', onWinResize);
      stopDrag();
    };
  });

  function startResize(mode: ResizeMode, e: PointerEvent): void {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const el = e.currentTarget as HTMLElement;
    try {
      el.setPointerCapture(e.pointerId);
    } catch {
      /* ignore */
    }
    drag = { mode, x: e.clientX, y: e.clientY, w: size.w, h: size.h };
    resizing = true;
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', stopDrag);
    window.addEventListener('pointercancel', stopDrag);
  }

  function onMove(e: PointerEvent): void {
    if (!drag) return;
    let w = drag.w;
    let h = drag.h;
    if (drag.mode === 'right' || drag.mode === 'corner') w = clampW(drag.w + (e.clientX - drag.x));
    if (drag.mode === 'top' || drag.mode === 'corner') h = clampH(drag.h - (e.clientY - drag.y));
    size = { w, h };
  }

  function stopDrag(): void {
    if (!drag) return;
    const mode = drag.mode;
    drag = null;
    resizing = false;
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', stopDrag);
    window.removeEventListener('pointercancel', stopDrag);
    if (mode) {
      try {
        localStorage.setItem(SIZE_KEY, JSON.stringify(size));
      } catch {
        /* ignore */
      }
    }
  }

  // Keep the cursor consistent and avoid text selection while resizing.
  $effect(() => {
    const body = document.body;
    if (!resizing) {
      body.classList.remove('chat-resizing');
      body.style.removeProperty('cursor');
      return;
    }
    body.classList.add('chat-resizing');
    body.style.cursor = drag?.mode === 'top' ? 'ns-resize' : drag?.mode === 'right' ? 'ew-resize' : 'nesw-resize';
    return () => {
      body.classList.remove('chat-resizing');
      body.style.removeProperty('cursor');
    };
  });
</script>

{#if app.hasAccount && app.screen !== 'chat'}
  {#if app.isMobile}
    {#if app.screen !== 'settings'}
    <div class="assistant-dock mobile-fab">
      <button
        type="button"
        class="chat-fab fab-circle"
        onclick={() => app.expandChat()}
        title="المساعد الذكي"
        aria-label="فتح المساعد الذكي"
      >
        <span class="fab-icon"><Icon name="sparkles" size={24} /></span>
        {#if assistant.streaming}
          <span class="fab-dot" title="جارٍ توليد الرد"></span>
        {/if}
      </button>
    </div>
    {/if}
  {:else}
  <div class={{ 'assistant-dock': true, resizing }}>
    {#if app.chatOpen}
      <div
        class="assistant-pop"
        role="dialog"
        aria-label="المساعد الذكي"
        style="width: {size.w}px; height: {size.h}px;"
      >
        <div
          class="resize-grip grip-top"
          onpointerdown={(e) => startResize('top', e)}
          role="separator"
          aria-label="تغيير ارتفاع النافذة"
          aria-orientation="horizontal"
        ></div>
        <div
          class="resize-grip grip-right"
          onpointerdown={(e) => startResize('right', e)}
          role="separator"
          aria-label="تغيير عرض النافذة"
          aria-orientation="vertical"
        ></div>
        <div
          class="resize-grip grip-corner"
          onpointerdown={(e) => startResize('corner', e)}
          title="اسحب لتغيير حجم النافذة"
          aria-hidden="true"
        >
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
            <path d="M9 4 4 9M9 7.5 7.5 9" />
          </svg>
        </div>
        <Assistant compact />
      </div>
    {/if}

    <button
      type="button"
      class={{ 'chat-fab': true, 'is-open': app.chatOpen }}
      onclick={() => app.toggleChat()}
      title={app.chatOpen ? 'إغلاق المساعد' : 'المساعد الذكي'}
      aria-label={app.chatOpen ? 'إغلاق المساعد الذكي' : 'فتح المساعد الذكي'}
      aria-expanded={app.chatOpen}
    >
      <span class="fab-icon">
        <Icon name={app.chatOpen ? 'chevron-down' : 'sparkles'} size={21} />
      </span>
      {#if !app.chatOpen}
        <span class="fab-label">المساعد</span>
      {/if}
      {#if assistant.streaming && !app.chatOpen}
        <span class="fab-dot" title="جارٍ توليد الرد"></span>
      {/if}
    </button>
  </div>
  {/if}
{/if}

<style>
  .assistant-dock {
    position: fixed;
    left: 20px;
    bottom: 18px;
    z-index: 160;
    display: flex;
    flex-direction: column;
    /* In RTL flex-end is the physical left edge: keep the launcher under the panel's left side. */
    align-items: flex-end;
    gap: 12px;
    pointer-events: none;
  }
  .assistant-dock > * {
    pointer-events: auto;
  }
  .assistant-pop {
    position: relative;
    max-width: calc(100vw - 40px);
    max-height: calc(100vh - 108px);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 20px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    animation: pop-in 0.2s cubic-bezier(0.2, 0.8, 0.2, 1);
    transform-origin: bottom left;
  }
  .assistant-pop > :global(.assistant) {
    flex: 1;
    min-height: 0;
  }

  /* --------------------------------------------------------- resize grips */
  .resize-grip {
    position: absolute;
    z-index: 20;
    touch-action: none;
  }
  .grip-top {
    top: 0;
    left: 16px;
    right: 18px;
    height: 7px;
    cursor: ns-resize;
  }
  .grip-right {
    top: 16px;
    bottom: 16px;
    right: 0;
    width: 7px;
    cursor: ew-resize;
  }
  .grip-top:hover,
  .grip-right:hover {
    background: color-mix(in srgb, var(--accent) 24%, transparent);
    border-radius: 5px;
  }
  .grip-corner {
    top: 1px;
    right: 1px;
    width: 17px;
    height: 17px;
    display: grid;
    place-items: center;
    cursor: nesw-resize;
    color: var(--text-faint);
    opacity: 0.55;
    border-end-start-radius: 8px;
    transition:
      opacity 0.15s ease,
      color 0.15s ease,
      background-color 0.15s ease;
  }
  .assistant-pop:hover .grip-corner,
  .grip-corner:hover {
    opacity: 1;
    color: var(--accent);
    background: var(--accent-soft);
  }

  .chat-fab {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 52px;
    min-width: 52px;
    padding: 0 18px;
    border: none;
    border-radius: 999px;
    background: linear-gradient(135deg, #fb923c, #d9520a);
    color: #fff;
    font-size: 14px;
    font-weight: 700;
    line-height: 1;
    box-shadow:
      0 14px 30px -12px rgba(217, 82, 10, 0.7),
      0 2px 8px rgba(0, 0, 0, 0.12);
    transition:
      transform 0.16s ease,
      box-shadow 0.16s ease,
      width 0.16s ease,
      height 0.16s ease;
  }
  .chat-fab:hover {
    transform: translateY(-2px);
    box-shadow:
      0 18px 34px -12px rgba(217, 82, 10, 0.78),
      0 3px 10px rgba(0, 0, 0, 0.14);
  }
  .chat-fab:active {
    transform: translateY(0);
  }
  .chat-fab.is-open {
    width: 46px;
    height: 46px;
    min-width: 46px;
    padding: 0;
  }
  .fab-icon {
    display: inline-flex;
  }
  .fab-label {
    line-height: 1;
  }
  .fab-dot {
    position: absolute;
    top: 8px;
    inset-inline-end: 9px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0 0 3px rgba(255, 255, 255, 0.28);
    animation: blink 1s ease-in-out infinite;
  }
  @keyframes pop-in {
    from {
      opacity: 0;
      transform: translateY(10px) scale(0.98);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .mobile-fab {
    left: 16px;
    bottom: calc(78px + env(safe-area-inset-bottom, 0px));
    z-index: 135;
  }
  .fab-circle {
    width: 56px;
    height: 56px;
    min-width: 56px;
    padding: 0;
  }
  @media (prefers-reduced-motion: reduce) {
    .assistant-pop {
      animation: none;
    }
  }
</style>
