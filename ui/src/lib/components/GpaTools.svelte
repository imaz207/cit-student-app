<script lang="ts">
  import { onMount } from 'svelte';
  import { api, toApiError } from '../api';
  import { app } from '../stores/app.svelte';
  import { fmtNum } from '../format';
  import type { GpaSelection, GpaSimulation } from '../types';
  import Icon from './Icon.svelte';

  const W = 560;
  const H = 190;
  const PAD = { top: 24, right: 26, bottom: 34, left: 42 };

  onMount(() => {
    if (!app.gpa) void app.loadGpa();
  });

  const overview = $derived(app.gpa);
  const trend = $derived(overview?.trend ?? []);
  const courses = $derived(overview?.currentCourses ?? []);
  const scale = $derived(overview?.gradeScale ?? []);

  function shortTerm(term: string): string {
    const t = (term ?? '').trim();
    return t.length > 15 ? `${t.slice(0, 14)}…` : t;
  }

  const chart = $derived.by(() => {
    const points = trend
      .map((p, index) => ({ term: p.term, gpa: p.gpa, units: p.units, index }))
      .filter((p): p is { term: string; gpa: number; units: number; index: number } => p.gpa != null && Number.isFinite(p.gpa));
    if (points.length === 0) {
      return { points: [], ticks: [] as { y: number; value: number }[] };
    }
    const values = points.map((p) => p.gpa);
    const rawMin = Math.min(...values);
    const rawMax = Math.max(...values);
    let min = rawMin;
    let max = rawMax;
    if (Math.abs(rawMax - rawMin) < 1e-9) {
      min = Math.max(0, rawMin - 0.5);
      max = rawMax + 0.5;
    } else {
      const span = rawMax - rawMin;
      min = rawMin - span * 0.18;
      max = rawMax + span * 0.18;
    }
    const innerW = W - PAD.left - PAD.right;
    const innerH = H - PAD.top - PAD.bottom;
    const xOf = (i: number) =>
      points.length === 1
        ? PAD.left + innerW / 2
        : PAD.left + (i / (points.length - 1)) * innerW;
    const yOf = (v: number) => PAD.top + ((max - v) / (max - min)) * innerH;
    const plotted = points.map((p, i) => ({
      x: xOf(i),
      y: yOf(p.gpa),
      gpa: p.gpa,
      term: p.term,
      label: shortTerm(p.term),
      units: p.units,
    }));
    const ticks = [max, (max + min) / 2, min].map((value) => ({ y: yOf(value), value }));
    return { points: plotted, ticks };
  });

  let choices = $state<Record<string, string>>({});
  let sim = $state<GpaSimulation | null>(null);
  let simBusy = $state(false);
  let simError = $state<string | null>(null);
  let seq = 0;

  const hasSelections = $derived(
    courses.some((c) => {
      const v = choices[c.key];
      return v !== undefined && v !== '';
    }),
  );

  async function simulate(): Promise<void> {
    const selections: GpaSelection[] = [];
    for (const c of courses) {
      const raw = choices[c.key];
      if (raw === undefined || raw === '') continue;
      const value = Number(raw);
      if (Number.isFinite(value)) selections.push({ key: c.key, gradeValue: value });
    }
    if (selections.length === 0) {
      seq += 1;
      sim = null;
      simBusy = false;
      simError = null;
      return;
    }
    const mySeq = ++seq;
    simBusy = true;
    simError = null;
    try {
      const res = await api.gpaSimulate(selections);
      if (mySeq !== seq) return;
      sim = res;
    } catch (e) {
      if (mySeq !== seq) return;
      sim = null;
      simError = toApiError(e).message;
    } finally {
      if (mySeq === seq) simBusy = false;
    }
  }

  function onSelect(key: string, value: string): void {
    choices = { ...choices, [key]: value };
    void simulate();
  }

  function resetSim(): void {
    choices = {};
    seq += 1;
    sim = null;
    simBusy = false;
    simError = null;
  }

  const baseline = $derived(overview?.cumulativeGpa ?? null);
  const cumulativeDelta = $derived.by(() => {
    if (!sim || sim.cumulativeGpa == null || baseline == null) return null;
    return Math.round((sim.cumulativeGpa - baseline) * 100) / 100;
  });
</script>

<section class="card gpa-card">
  <div class="card-head">
    <div class="card-title"><Icon name="chart" size={18} /> تطور المعدل عبر الفصول</div>
    {#if overview?.cumulativeGpa != null}
      <span class="chip chip-accent">
        التراكمي: <strong class="num">{fmtNum(overview.cumulativeGpa, 2)}</strong>
      </span>
    {/if}
  </div>

  {#if chart.points.length === 0}
    <div class="gpa-empty small muted">
      <Icon name="chart" size={16} />
      <span>لا توجد معدلات فصلية محسوبة بعد لعرض المخطط.</span>
    </div>
  {:else}
    <div class="chart-wrap">
      <svg
        class="gpa-chart"
        viewBox="0 0 {W} {H}"
        role="img"
        aria-label="مخطط تطور المعدل التراكمي عبر الفصول الدراسية"
      >
        {#each chart.ticks as tick (tick.y)}
          <line class="grid-line" x1={PAD.left} x2={W - PAD.right} y1={tick.y} y2={tick.y} />
          <text class="y-label" x={PAD.left - 8} y={tick.y + 3.5} text-anchor="end">
            {fmtNum(tick.value, 2)}
          </text>
        {/each}
        {#if chart.points.length > 1}
          <polyline
            class="trend-line"
            points={chart.points.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ')}
          />
        {/if}
        {#each chart.points as p (p.term + p.x)}
          <circle class="trend-dot" cx={p.x} cy={p.y} r="4.5" />
          <text class="pt-label" x={p.x} y={p.y - 10} text-anchor="middle">{fmtNum(p.gpa, 2)}</text>
          <text class="x-label" x={p.x} y={H - 10} text-anchor="middle">{p.label}</text>
        {/each}
      </svg>
    </div>
  {/if}

  <div class="gpa-divider"></div>

  <div class="sim-head">
    <div class="sim-title">
      <span class="sim-icon"><Icon name="zap" size={16} /></span>
      <div>
        <div class="sim-name">حاسبة «ماذا لو؟» للمعدل المتوقع</div>
        <p class="sim-desc tiny muted">
          اختر تقديراً متوقعاً لأي مقرر من مقررات الفصل الحالي لمعرفة أثره على معدلك الفصلي والتراكمي.
        </p>
      </div>
    </div>
    {#if hasSelections}
      <button type="button" class="btn btn-ghost btn-sm" onclick={resetSim}>
        <Icon name="refresh" size={14} /> إعادة ضبط
      </button>
    {/if}
  </div>

  {#if courses.length === 0}
    <div class="gpa-empty small muted">
      <Icon name="info" size={16} />
      <span>لا توجد مقررات مسجلة في الفصل الحالي لحساب التوقع.</span>
    </div>
  {:else}
    <div class="sim-grid">
      {#each courses as c (c.key)}
        <label class="sim-course">
          <span class="sim-course-info">
            <span class="sim-course-name">{c.name}</span>
            <span class="sim-course-meta">
              <span class="sim-course-code ltr">{c.code}</span>
              <span class="sim-course-units">{fmtNum(c.units)} وحدات</span>
            </span>
          </span>
          <span class="sim-select-wrap">
            <select
              class="sim-select"
              value={choices[c.key] ?? ''}
              onchange={(e) => onSelect(c.key, (e.target as HTMLSelectElement).value)}
              aria-label="التقدير المتوقع لمقرر {c.name}"
            >
              <option value="">— التقدير المتوقع —</option>
              {#each scale as g (g.value)}
                <option value={String(g.value)}>{g.label} ({fmtNum(g.value)})</option>
              {/each}
            </select>
            <span class="sim-chevron" aria-hidden="true"><Icon name="chevron-down" size={15} /></span>
          </span>
        </label>
      {/each}
    </div>

    {#if simError}
      <div class="sim-error" role="alert"><Icon name="alert" size={15} /> {simError}</div>
    {/if}

    {#if sim}
      <div class={{ 'sim-result': true, 'is-busy': simBusy }}>
        <div class="sim-metric">
          <span class="sim-metric-label">المعدل الفصلي المتوقع</span>
          <span class="sim-metric-val num">{sim.termGpa != null ? fmtNum(sim.termGpa, 2) : '—'}</span>
          <span class="sim-metric-sub tiny muted">
            {fmtNum(sim.termUnits)} وحدات · {fmtNum(sim.termPoints)} نقطة
          </span>
        </div>
        <div class="sim-metric">
          <span class="sim-metric-label">المعدل التراكمي المتوقع</span>
          <span class="sim-metric-val num">
            {sim.cumulativeGpa != null ? fmtNum(sim.cumulativeGpa, 2) : '—'}
          </span>
          <span class="sim-metric-sub tiny muted">
            {#if baseline != null}
              الحالي: {fmtNum(baseline, 2)}
              {#if cumulativeDelta != null && Math.abs(cumulativeDelta) > 0.004}
                <b class={{ 'delta-up': cumulativeDelta > 0, 'delta-down': cumulativeDelta < 0 }}>
                  ({cumulativeDelta > 0 ? '+' : ''}{fmtNum(cumulativeDelta, 2)})
                </b>
              {/if}
            {:else}
              {fmtNum(sim.projectedUnits)} وحدة تراكمية
            {/if}
          </span>
        </div>
        {#if simBusy}
          <span class="sim-spinner"><span class="spinner spinner-sm"></span></span>
        {/if}
      </div>
      <p class="sim-disclaimer tiny faint">
        <Icon name="info" size={13} /> نتيجة تقديرية للمساعدة على التخطيط فقط، وقد تختلف عن حساب الكلية
        الرسمي.
      </p>
    {/if}
  {/if}
</section>

<style>
  .gpa-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .gpa-empty {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 2px;
    line-height: 1.7;
  }
  .gpa-empty :global(.icon) {
    color: var(--text-faint);
    flex: none;
  }
  .chart-wrap {
    width: 100%;
    overflow-x: auto;
  }
  .gpa-chart {
    width: 100%;
    height: auto;
    min-width: 360px;
    display: block;
    direction: ltr;
  }
  .grid-line {
    stroke: var(--border);
    stroke-width: 1;
    stroke-dasharray: 3 4;
  }
  .trend-line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.6;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .trend-dot {
    fill: var(--bg-elevated);
    stroke: var(--accent);
    stroke-width: 2.6;
  }
  .pt-label {
    fill: var(--text);
    font-size: 11px;
    font-weight: 700;
    font-family: inherit;
  }
  .x-label {
    fill: var(--text-muted);
    font-size: 10.5px;
    font-weight: 600;
    font-family: inherit;
  }
  .y-label {
    fill: var(--text-faint);
    font-size: 10px;
    font-family: inherit;
  }
  .gpa-divider {
    height: 1px;
    background: var(--border);
    margin: 2px 0;
  }
  .sim-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }
  .sim-title {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    min-width: 0;
  }
  .sim-icon {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .sim-name {
    font-size: 14px;
    font-weight: 700;
    line-height: 1.5;
  }
  .sim-desc {
    margin-top: 2px;
    line-height: 1.7;
  }
  .sim-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
    gap: 10px;
  }
  .sim-course {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--bg-soft);
    border: 1px solid var(--border);
    min-width: 0;
  }
  .sim-course-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    line-height: 1.5;
  }
  .sim-course-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sim-course-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .sim-course-code {
    padding: 0 5px;
    border-radius: 5px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    font-weight: 600;
  }
  .sim-select-wrap {
    position: relative;
    flex: none;
    width: 132px;
  }
  .sim-select {
    width: 100%;
    height: 34px;
    padding: 0 26px 0 9px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--bg-elevated);
    color: var(--text);
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    appearance: none;
    cursor: pointer;
  }
  .sim-select:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .sim-chevron {
    position: absolute;
    inset-inline-end: 7px;
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    color: var(--text-faint);
    pointer-events: none;
  }
  .sim-error {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--danger);
    background: var(--danger-soft);
    border-radius: 10px;
    padding: 9px 12px;
  }
  .sim-result {
    position: relative;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 12px;
    padding: 14px 16px;
    border-radius: 14px;
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 28%, transparent);
  }
  .sim-result.is-busy {
    opacity: 0.75;
  }
  .sim-metric {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .sim-metric-label {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-muted);
  }
  .sim-metric-val {
    font-size: 24px;
    font-weight: 800;
    line-height: 1.3;
    color: var(--accent-strong, var(--accent));
  }
  .sim-metric-sub {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
  }
  .sim-metric-sub b {
    font-weight: 700;
  }
  .delta-up {
    color: var(--success);
  }
  .delta-down {
    color: var(--danger);
  }
  .sim-spinner {
    position: absolute;
    top: 10px;
    inset-inline-end: 10px;
    color: var(--accent);
  }
  .sim-disclaimer {
    display: flex;
    align-items: flex-start;
    gap: 5px;
    line-height: 1.7;
  }
  .sim-disclaimer :global(.icon) {
    flex: none;
    margin-top: 3px;
  }
</style>
