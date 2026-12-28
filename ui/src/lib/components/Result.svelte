<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { fmtText, splitLines } from '../format';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  const data = $derived(app.cached?.result ?? null);
  const status = $derived(app.sectionStatus('result'));
  const hasContent = $derived(
    !!data && (data.title.trim().length > 0 || data.excerpt.trim().length > 0),
  );
  const lines = $derived(splitLines(data?.excerpt ?? ''));

  const isBlocked = $derived(status.kind === 'blocked');
  const isBusy = $derived(app.syncRunning && !hasContent);

  const title = $derived.by(() => {
    if (isBusy) return 'جارٍ جلب النتيجة…';
    if (isBlocked) return 'النتيجة محجوبة مؤقتاً';
    if (status.kind === 'unavailable') return 'النتيجة غير متاحة حالياً';
    if (status.kind === 'failed') return 'تعذّر جلب النتيجة';
    return 'لم تُعلن النتيجة بعد';
  });

  const message = $derived.by(() => {
    if (isBusy) return 'جارٍ جلب صفحة النتيجة من المنظومة…';
    if (status.message) return status.message;
    if (isBlocked) {
      return 'لا تسمح المنظومة بعرض النتيجة حالياً. قد يتطلب ذلك استكمال متطلبات مثل استبيان تقييم المقرر، ثم إعادة التحديث.';
    }
    return 'لم تُنشر النتيجة بعد. ستظهر هنا تلقائياً فور إعلانها وتحديث البيانات.';
  });
</script>

<div class="page">
  {#if hasContent && data}
    <section class="res-card">
      <div class="res-icon"><Icon name="shield" size={24} /></div>
      <div class="res-main">
        <h2 class="res-title">{fmtText(data.title, 'النتيجة')}</h2>
        {#if lines.length > 0}
          <div class="res-lines">
            {#each lines as line, i (i)}
              <p>{line}</p>
            {/each}
          </div>
        {/if}
      </div>
    </section>
    <div class="row">
      <button
        type="button"
        class="btn btn-outline btn-sm"
        onclick={() => app.syncNow({ manual: true })}
        disabled={app.syncRunning}
      >
        <Icon name="refresh" size={15} /> تحديث البيانات
      </button>
    </div>
  {:else}
    <div class="card">
      <EmptyState
        icon="shield"
        tone={isBusy ? 'accent' : isBlocked || status.kind === 'failed' ? 'warn' : 'neutral'}
        title={title}
        message={message}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {/if}
</div>

<style>
  .res-card {
    display: flex;
    align-items: flex-start;
    gap: 16px;
    padding: 24px 26px;
    border-radius: 20px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
  }
  .res-icon {
    flex: none;
    width: 52px;
    height: 52px;
    border-radius: 15px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .res-main {
    min-width: 0;
  }
  .res-title {
    font-size: 20px;
    font-weight: 800;
    line-height: 1.45;
  }
  .res-lines {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;
    color: var(--text-muted);
    font-size: 14px;
    line-height: 1.9;
  }
</style>
