<script lang="ts">
  import { app } from '../stores/app.svelte';
  import Icon from './Icon.svelte';

  function iconFor(kind: string): string {
    if (kind === 'success') return 'check';
    if (kind === 'error') return 'alert';
    return 'info';
  }
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as toast (toast.id)}
    <div class="toast toast-{toast.kind}" role="status">
      <Icon name={iconFor(toast.kind)} size={18} />
      <div class="toast-msg">{toast.message}</div>
      <button
        type="button"
        class="toast-close"
        aria-label="إغلاق الإشعار"
        onclick={() => app.dismissToast(toast.id)}
      >
        <Icon name="x" size={15} />
      </button>
    </div>
  {/each}
</div>
