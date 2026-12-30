<script lang="ts">
  import { app } from '../stores/app.svelte';
  import {
    clampPercent,
    fmtNum,
    fmtText,
    normalizeAr,
    planAvailability,
    planStateKey,
    planStateLabel,
  } from '../format';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  type Filter = 'all' | 'done' | 'open' | 'pending';

  const data = $derived(app.cached?.plan ?? null);
  const items = $derived(data?.items ?? []);
  let query = $state('');
  let filter = $state<Filter>('all');

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب الخطة الدراسية من المنظومة…'
      : app.sectionMessage(
          'plan',
          'لم تُجلب الخطة الدراسية بعد. اضغط تحديث لجلب البيانات من المنظومة.',
        ),
  );

  const counts = $derived.by(() => {
    const c = { all: items.length, done: 0, open: 0, pending: 0, other: 0 };
    for (const it of items) {
      const k = planStateKey(it.state);
      if (k === 'done') c.done++;
      else if (k === 'open') c.open++;
      else if (k === 'pending') c.pending++;
      else c.other++;
    }
    return c;
  });

  const filterTabs = $derived<{ key: Filter; label: string; count: number }[]>([
    { key: 'all', label: 'الكل', count: counts.all },
    { key: 'open', label: 'متاح', count: counts.open },
    { key: 'pending', label: 'غير متاح', count: counts.pending },
    { key: 'done', label: 'منجز', count: counts.done },
  ]);

  const filtered = $derived.by(() => {
    const q = normalizeAr(query);
    return items.filter((it) => {
      const k = planStateKey(it.state);
      if (filter !== 'all' && k !== filter) return false;
      if (!q) return true;
      const avail = planAvailability(it);
      return (
        normalizeAr(it.name).includes(q) ||
        normalizeAr(it.code).includes(q) ||
        it.code.toLowerCase().includes(q) ||
        normalizeAr(avail.text).includes(q)
      );
    });
  });

  function toneOf(state: string | null): 'success' | 'accent' | 'warn' | 'neutral' {
    const k = planStateKey(state);
    if (k === 'done') return 'success';
    if (k === 'open') return 'accent';
    if (k === 'pending') return 'warn';
    return 'neutral';
  }
</script>

<div class="page">
  {#if !data}
    <div class="card">
      <EmptyState
        icon="map"
        tone={app.syncRunning ? 'accent' : 'warn'}
        title={app.syncRunning ? 'جارٍ جلب الخطة الدراسية…' : 'لا تتوفر الخطة الدراسية'}
        message={emptyMessage}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else if data.empty}
    {#if data.identity.length > 0}
      <div class="plan-meta">
        {#each data.identity as p, i (p.label + i)}
          <span class="chip"><span class="muted">{p.label}:</span> <strong>{fmtText(p.value)}</strong></span>
        {/each}
      </div>
    {/if}
    {#if data.stats.length > 0}
      <div class="grid-metrics">
        {#each data.stats as m, i (m.label + i)}
          <div class="card stat-card">
            <div class="stat-icon"><Icon name="map" size={20} /></div>
            <div class="stat-body">
              <div class="stat-value">{fmtText(m.value)}</div>
              <div class="stat-label">{m.label}</div>
            </div>
          </div>
        {/each}
      </div>
    {/if}
    <div class="card">
      <EmptyState
        icon="map"
        title="الخطة الدراسية غير متاحة"
        message={fmtText(
          data.emptyMessage,
          'لم تُنشر الخطة الدراسية لهذا القسم بعد. ستظهر هنا تلقائياً بعد تحديث البيانات.',
        )}
      />
    </div>
  {:else}
    <section class="plan-hero">
      <div class="ph-top">
        <div class="ph-id">
          <div class="ph-kicker"><Icon name="map" size={14} /> الخطة الدراسية</div>
          {#if data.identity.length > 0}
            <div class="ph-chips">
              {#each data.identity as p, i (p.label + i)}
                <span class="ph-chip"><span class="ph-chip-k">{p.label}</span> {fmtText(p.value)}</span>
              {/each}
            </div>
          {:else}
            <h2 class="ph-name">{app.studentName || 'خطة الطالب'}</h2>
          {/if}
        </div>
        <div class="ph-box">
          <div class="ph-box-label">نسبة الإنجاز</div>
          <div class="ph-box-val num">
            {data.completionPercent != null ? `${fmtNum(data.completionPercent, 1)}%` : fmtText(data.completionText, '—')}
          </div>
        </div>
      </div>
      <div class="ph-bar">
        <div class="progress">
          <div
            class="progress-bar"
            style="width: {clampPercent(data.completionPercent)}%"
          ></div>
        </div>
        <div class="ph-foot">
          {#if data.completionText}
            <span>{data.completionText}</span>
          {/if}
          {#if data.remainingText}
            <span>{data.remainingText}</span>
          {/if}
        </div>
      </div>
    </section>

    {#if data.stats.length > 0}
      <div class="grid-metrics">
        {#each data.stats as m, i (m.label + i)}
          <div class="card stat-card">
            <div class="stat-icon"><Icon name="chart" size={20} /></div>
            <div class="stat-body">
              <div class="stat-value">{fmtText(m.value)}</div>
              <div class="stat-label">{m.label}</div>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    <div class="card">
      <div class="card-head">
        <div class="card-title">
          <Icon name="book" size={18} /> مقررات الخطة
          <span class="chip">{items.length}</span>
        </div>
        {#if items.length > 5}
          <div class="plan-search">
            <span class="search-ic"><Icon name="search" size={15} /></span>
            <input
              class="input input-sm with-search"
              type="search"
              placeholder="ابحث في الخطة…"
              bind:value={query}
              aria-label="بحث في مقررات الخطة"
            />
          </div>
        {/if}
      </div>

      {#if items.length === 0}
        <EmptyState compact icon="map" title="لا توجد مقررات في الخطة" message="لم تُدرج أي مقررات ضمن الخطة الدراسية." />
      {:else}
        <div class="plan-tools">
          <div class="plan-filters" role="tablist" aria-label="تصفية مقررات الخطة">
            {#each filterTabs as t (t.key)}
              <button
                type="button"
                class={{ 'filter-btn': true, active: filter === t.key }}
                role="tab"
                aria-selected={filter === t.key}
                onclick={() => (filter = t.key)}
              >
                {t.label}
                <span class="filter-count">{t.count}</span>
              </button>
            {/each}
          </div>
          {#if counts.pending > 0}
            <p class="plan-hint">
              <Icon name="lock" size={14} />
              المقررات «غير المتاحة» تتطلب اجتياز متطلب سابق مبين بجانبها.
            </p>
          {/if}
        </div>

        {#if filtered.length === 0}
          <EmptyState
            compact
            icon="search"
            title="لا توجد نتائج"
            message="لا يوجد مقرر في الخطة يطابق البحث أو التصفية الحالية."
          />
        {:else}
          <div class="table-wrap table-cards-wrap">
            <table class="table table-cards">
              <thead>
                <tr>
                  <th>#</th>
                  <th>الرمز</th>
                  <th>المقرر</th>
                  <th>الإتمام</th>
                  <th>الإتاحة</th>
                  <th>الحالة</th>
                </tr>
              </thead>
              <tbody>
                {#each filtered as it (it.index + '-' + it.code)}
                  {let tone = $derived(toneOf(it.state))}
                  {let avail = $derived(planAvailability(it))}
                  <tr class={{ 'is-locked': !!avail.requires }}>
                    <td class="cell-num muted" data-label="#">{it.index}</td>
                    <td class="cell-num ltr" data-label="الرمز">{fmtText(it.code)}</td>
                    <td data-label="المقرر">
                      <div class="strong">{fmtText(it.name)}</div>
                      {#if it.links.length > 0}
                        <div class="plan-links">
                          {#each it.links as l, li (li)}
                            <span class="plan-link" title={l.href}>{l.text}</span>
                          {/each}
                        </div>
                      {/if}
                    </td>
                    <td data-label="الإتمام">{fmtText(it.completion)}</td>
                    <td data-label="الإتاحة">
                      {#if avail.requires}
                        <span class="req-chip" title="متطلب سابق: {avail.requires}">
                          <Icon name="lock" size={13} />
                          <span>{avail.text}</span>
                        </span>
                      {:else if avail.open}
                        <span class="avail-open"><Icon name="check" size={13} /> {avail.text}</span>
                      {:else}
                        <span class="muted">{avail.text}</span>
                      {/if}
                    </td>
                    <td data-label="الحالة">
                      {#if it.state}
                        <span
                          class={{ chip: true, 'chip-success': tone === 'success', 'chip-accent': tone === 'accent', 'chip-warn': tone === 'warn' }}
                        >
                          {planStateLabel(it.state)}
                        </span>
                      {:else}
                        <span class="faint">—</span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .plan-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .plan-meta .chip strong {
    color: var(--text);
  }

  .plan-hero {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 22px 26px;
    border-radius: 20px;
    color: var(--hero-text);
    background: var(--hero-bg);
    border: 1px solid var(--hero-border);
    box-shadow: var(--hero-shadow);
  }
  .ph-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
  }
  .ph-id {
    min-width: 0;
  }
  .ph-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--hero-accent);
  }
  .ph-name {
    margin-top: 6px;
    font-size: 23px;
    font-weight: 800;
    line-height: 1.45;
    color: var(--hero-text);
  }
  .ph-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .ph-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--hero-chip-bg);
    border: 1px solid var(--hero-chip-border);
    color: var(--hero-chip-text);
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.6;
  }
  .ph-chip-k {
    color: var(--hero-panel-label);
    font-weight: 500;
  }
  .ph-box {
    flex: none;
    min-width: 142px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 12px 18px;
    border-radius: 16px;
    background: var(--hero-panel-bg);
    border: 1px solid var(--hero-panel-border);
  }
  .ph-box-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--hero-panel-label);
  }
  .ph-box-val {
    font-size: 30px;
    font-weight: 800;
    line-height: 1.25;
    color: var(--hero-accent);
  }
  .ph-bar {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .ph-bar .progress {
    background: var(--hero-progress-bg);
    height: 10px;
  }
  .ph-bar .progress-bar {
    background: linear-gradient(90deg, #fb923c, #f97316);
  }
  .ph-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 12.5px;
    color: var(--hero-muted);
  }

  .plan-tools {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 12px;
  }
  .plan-filters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .filter-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg-elevated);
    color: var(--text-muted);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    transition:
      background-color 0.15s ease,
      border-color 0.15s ease,
      color 0.15s ease;
  }
  .filter-btn:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }
  .filter-btn.active {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
    color: var(--accent);
  }
  .filter-count {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--bg-soft);
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 700;
    line-height: 1.7;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .filter-btn.active .filter-count {
    background: var(--accent-soft-2);
    color: var(--accent);
  }
  .plan-hint {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    font-size: 12px;
    line-height: 1.7;
    color: var(--text-muted);
  }
  .plan-hint :global(.icon) {
    flex: none;
    margin-top: 3px;
    color: var(--warn);
  }
  .req-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 9px;
    border-radius: 9px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 12px;
    font-weight: 600;
    line-height: 1.7;
    white-space: normal;
  }
  .req-chip :global(.icon) {
    flex: none;
  }
  .avail-open {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--success);
    font-size: 12.5px;
    font-weight: 600;
  }
  tr.is-locked td {
    background: color-mix(in srgb, var(--bg-soft) 45%, transparent);
  }

  .plan-search {
    position: relative;
    width: 240px;
    max-width: 100%;
  }
  .search-ic {
    position: absolute;
    inset-inline-start: 10px;
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    color: var(--text-faint);
    pointer-events: none;
  }
  .with-search {
    padding-inline-start: 32px;
  }
  .plan-links {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }
  .plan-link {
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 11px;
    font-weight: 600;
    line-height: 1.7;
  }

  @media (max-width: 760px) {
    .ph-top {
      flex-direction: column;
      align-items: flex-start;
    }
  }
</style>
