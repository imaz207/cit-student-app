<script lang="ts">
  import Icon from './Icon.svelte';

  let {
    icon = 'info',
    title,
    message = '',
    tone = 'neutral',
    actionLabel = '',
    onAction,
    compact = false,
  }: {
    icon?: string;
    title: string;
    message?: string;
    tone?: 'neutral' | 'warn' | 'danger' | 'accent';
    actionLabel?: string;
    onAction?: () => void;
    compact?: boolean;
  } = $props();
</script>

<div class={{ empty: true, compact }}>
  <div
    class={{ 'empty-icon': true, 'is-warn': tone === 'warn', 'is-danger': tone === 'danger', 'is-accent': tone === 'accent' }}
  >
    <Icon name={icon} size={compact ? 22 : 30} />
  </div>
  <div class="empty-title">{title}</div>
  {#if message}
    <p class="empty-msg">{message}</p>
  {/if}
  {#if actionLabel && onAction}
    <button type="button" class="btn btn-outline btn-sm empty-action" onclick={onAction}>
      {actionLabel}
    </button>
  {/if}
</div>

<style>
  .empty.compact {
    padding: 22px 16px;
  }
  .empty.compact .empty-icon {
    width: 46px;
    height: 46px;
    border-radius: 14px;
    margin-bottom: 2px;
  }
  .empty.compact .empty-title {
    font-size: 15px;
  }
  .empty-action {
    margin-top: 6px;
  }
</style>
