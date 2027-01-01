<script lang="ts">
  import { onMount } from 'svelte';
  import type { Conversation } from '../types';
  import { formatRelativeShort } from '../format';
  import Icon from './Icon.svelte';

  let {
    convs,
    currentId,
    streaming,
    confirmId,
    onNew,
    onOpen,
    onConfirm,
    onCancel,
    onDelete,
  }: {
    convs: Conversation[];
    currentId: string | null;
    streaming: boolean;
    confirmId: string | null;
    onNew: () => void;
    onOpen: (id: string) => void;
    onConfirm: (id: string) => void;
    onCancel: () => void;
    onDelete: (conversation: Conversation) => void;
  } = $props();

  let root = $state<HTMLDivElement | null>(null);

  onMount(() => {
    queueMicrotask(() => {
      root?.querySelector<HTMLElement>('button:not(:disabled)')?.focus();
    });
  });
</script>

<div class="history-pop" id="assistant-history-pop" role="dialog" aria-label="المحادثات" bind:this={root}>
  <div class="history-head">
    <span class="history-title"><Icon name="history" size={15} /> المحادثات</span>
    <button type="button" class="btn btn-soft btn-sm" onclick={onNew} disabled={streaming}>
      <Icon name="plus" size={14} /> جديدة
    </button>
  </div>
  <div class="history-list">
    {#if convs.length === 0}
      <div class="conv-empty small">
        لا توجد محادثات بعد.<br />ابدأ بسؤال المساعد عن بياناتك.
      </div>
    {/if}
    {#each convs as c (c.id)}
      {let active = $derived(currentId === c.id)}
      <div class={{ 'conv-item': true, active }}>
        <button
          type="button"
          class="conv-main"
          onclick={() => onOpen(c.id)}
          title={c.title}
          disabled={streaming && !active}
        >
          <span class="conv-title">{c.title || 'محادثة'}</span>
          <span class="conv-time">{formatRelativeShort(c.updatedAt)}</span>
        </button>
        {#if confirmId === c.id}
          <div class="conv-confirm">
            <button type="button" class="btn btn-danger btn-sm" onclick={() => onDelete(c)}>
              حذف
            </button>
            <button
              type="button"
              class="icon-btn"
              onclick={onCancel}
              title="إلغاء"
              aria-label="إلغاء الحذف"
            >
              <Icon name="x" size={14} />
            </button>
          </div>
        {:else}
          <div class="conv-actions">
            <button
              type="button"
              class="icon-btn danger"
              onclick={() => onConfirm(c.id)}
              title="حذف المحادثة"
              aria-label="حذف المحادثة"
              disabled={streaming && active}
            >
              <Icon name="trash" size={14} />
            </button>
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .history-pop {
    position: absolute;
    z-index: 30;
    top: 54px;
    inset-inline-start: 8px;
    inset-inline-end: 8px;
    max-height: min(340px, 66%);
    display: flex;
    flex-direction: column;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 14px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    animation: fade-in 0.15s ease;
  }
  .history-head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 10px 12px 8px;
    border-bottom: 1px solid var(--border);
  }
  .history-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
  }
  .history-title :global(.icon) {
    color: var(--accent);
  }
  .history-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 8px 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .conv-empty {
    padding: 22px 8px;
    text-align: center;
    color: var(--text-faint);
    line-height: 1.9;
  }
  .conv-item {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 5px;
    border-radius: 10px;
    border: 1px solid transparent;
  }
  .conv-item:hover {
    background: var(--bg-hover);
  }
  .conv-item.active {
    background: var(--bg-elevated);
    border-color: var(--border);
    box-shadow: var(--shadow-sm);
  }
  .conv-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 3px 6px;
    border: none;
    background: transparent;
    text-align: start;
    color: inherit;
  }
  .conv-main:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .conv-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .conv-time {
    font-size: 10.5px;
    color: var(--text-faint);
  }
  .conv-actions {
    flex: none;
    display: flex;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.12s ease;
  }
  .conv-item:hover .conv-actions,
  .conv-item.active .conv-actions,
  .conv-item:focus-within .conv-actions {
    opacity: 1;
  }
  .conv-confirm {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .icon-btn {
    flex: none;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--text-faint);
    transition:
      background-color 0.12s ease,
      color 0.12s ease;
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--bg-soft-2);
    color: var(--text);
  }
  .icon-btn.danger:hover:not(:disabled) {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
