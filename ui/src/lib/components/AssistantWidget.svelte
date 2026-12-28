<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { assistant } from '../stores/assistant.svelte';
  import Assistant from './Assistant.svelte';
  import Icon from './Icon.svelte';
</script>

{#if app.hasAccount && app.screen !== 'chat'}
  <div class="assistant-dock">
    {#if app.chatOpen}
      <div class="assistant-pop" role="dialog" aria-label="المساعد الذكي">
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
    width: min(392px, calc(100vw - 40px));
    height: min(588px, calc(100vh - 108px));
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 20px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    animation: pop-in 0.18s ease;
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
      transform 0.15s ease,
      box-shadow 0.15s ease,
      width 0.15s ease,
      height 0.15s ease;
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
  @media (prefers-reduced-motion: reduce) {
    .assistant-pop {
      animation: none;
    }
  }
</style>
