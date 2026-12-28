<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { clampPercent, fmtNum, fmtText, normalizeAr } from '../format';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  const data = $derived(app.cached?.plan ?? null);
  const items = $derived(data?.items ?? []);
  let query = $state('');

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب الخطة الدراسية من المنظومة…'
      : app.sectionMessage(
          'plan',
          'لم تُجلب الخطة الدراسية بعد. اضغط تحديث لجلب البيانات من المنظومة.',
        ),
  );

  const filtered = $derived.by(() => {
    const q = normalizeAr(query);
    if (!q) return items;
    return items.filter(
      (it) =>
        normalizeAr(it.name).includes(q) ||
        normalizeAr(it.code).includes(q) ||
        it.code.toLowerCase().includes(q),
    );
  });

  function stateTone(state: string | null): 'success' | 'danger' | 'warn' | 'neutral' {
    const s = (state ?? '').trim();
    if (!s) return 'neutral';
    if (/(مكتمل|مجتاز|ناجح|تم\b)/.test(s)) return 'success';
    if (/(غير|راسب|متعثر|متبقي|متبق)/.test(s)) return 'danger';
    if (/(قيد|جار|حال|مسجل)/.test(s)) return 'warn';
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
        {#if items.length > 10}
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
      {:else if filtered.length === 0}
        <EmptyState compact icon="search" title="لا توجد نتائج" message="لا يوجد مقرر في الخطة يطابق بحثك." />
      {:else}
        <div class="table-wrap">
          <table class="table">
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
                {let tone = $derived(stateTone(it.state))}
                <tr>
                  <td class="cell-num muted">{it.index}</td>
                  <td class="cell-num ltr">{fmtText(it.code)}</td>
                  <td>
                    <div class="strong">{fmtText(it.name)}</div>
                    {#if it.links.length > 0}
                      <div class="plan-links">
                        {#each it.links as l, li (li)}
                          <span class="plan-link" title={l.href}>{l.text}</span>
                        {/each}
                      </div>
                    {/if}
                  </td>
                  <td>{fmtText(it.completion)}</td>
                  <td>{fmtText(it.availability)}</td>
                  <td>
                    {#if it.state}
                      <span
                        class={{ chip: true, 'chip-success': tone === 'success', 'chip-danger': tone === 'danger', 'chip-warn': tone === 'warn' }}
                      >
                        {it.state}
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
