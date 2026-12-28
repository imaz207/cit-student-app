<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { fmtNum, fmtText } from '../format';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  const data = $derived(app.cached?.contact ?? null);
  const messages = $derived(data?.messages ?? []);

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب الرسائل من المنظومة…'
      : app.sectionMessage(
          'contact',
          'لم تُجلب رسائل التواصل بعد. اضغط تحديث لجلب البيانات من المنظومة.',
        ),
  );
</script>

<div class="page">
  {#if !data}
    <div class="card">
      <EmptyState
        icon="message"
        tone={app.syncRunning ? 'accent' : 'warn'}
        title={app.syncRunning ? 'جارٍ جلب الرسائل…' : 'لا تتوفر بيانات التواصل'}
        message={emptyMessage}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else}
    <div class="contact-meta">
      <span class="chip chip-accent">
        <Icon name="message" size={13} />
        {data.messageCount != null ? fmtNum(data.messageCount) : messages.length} رسائل
      </span>
      {#if data.studentName}
        <span class="chip"><Icon name="user" size={13} /> {data.studentName}</span>
      {/if}
      {#if data.studentId}
        <span class="chip">رقم القيد: {data.studentId}</span>
      {/if}
      {#if data.department}
        <span class="chip"><Icon name="cap" size={13} /> {data.department}</span>
      {/if}
    </div>

    {#if messages.length === 0}
      <div class="card">
        <EmptyState
          icon="message"
          title="لا توجد رسائل"
          message="لم يصلك أي رد أو تواصل من الكلية حتى الآن. ستظهر هنا أي رسائل جديدة بعد تحديث البيانات."
        />
      </div>
    {:else}
      <div class="msg-list">
        {#each messages as m, i (i)}
          <article class="card msg-card">
            <div class="msg-head">
              <span class="msg-from"><Icon name="message" size={15} /> {fmtText(m.from, 'رسالة')}</span>
              {#if m.author}
                <span class="chip">{m.author}</span>
              {/if}
              {#each m.meta as meta, mi (mi)}
                <span class="chip">{meta}</span>
              {/each}
            </div>
            <div class="msg-body">{fmtText(m.body, '—')}</div>
          </article>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .contact-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .msg-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .msg-card {
    padding: 18px 20px;
  }
  .msg-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 10px;
  }
  .msg-from {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 14.5px;
    font-weight: 700;
    color: var(--text);
    margin-inline-end: 4px;
  }
  .msg-from :global(.icon) {
    color: var(--accent);
  }
  .msg-body {
    font-size: 14px;
    line-height: 1.95;
    color: var(--text);
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
