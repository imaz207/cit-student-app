<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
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

  // Per-course expected grade (0–100). `undefined` means "not set yet" so the
  // course is excluded until the user moves its slider or types a value.
  let choices = $state<Record<string, number>>({});
  let sim = $state<GpaSimulation | null>(null);
  let simBusy = $state(false);
  let simError = $state<string | null>(null);
  let seq = 0;
  let simTimer: ReturnType<typeof setTimeout> | null = null;

  const hasSelections = $derived(
    courses.some((c) => choices[c.key] !== undefined && Number.isFinite(choices[c.key])),
  );

  onDestroy(() => {
    if (simTimer) clearTimeout(simTimer);
  });

  async function simulate(): Promise<void> {
    const selections: GpaSelection[] = [];
    for (const c of courses) {
      const value = choices[c.key];
      if (value === undefined || !Number.isFinite(value)) continue;
      selections.push({ key: c.key, gradeValue: Math.min(100, Math.max(0, value)) });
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

  function scheduleSimulate(): void {
    if (simTimer) clearTimeout(simTimer);
    simTimer = setTimeout(() => {
      simTimer = null;
      void simulate();
    }, 180);
  }

  function setChoice(key: string, value: number): void {
    const clamped = Math.min(100, Math.max(0, Math.round(value * 2) / 2));
    choices = { ...choices, [key]: clamped };
    scheduleSimulate();
  }

  function onSliderInput(key: string, raw: string): void {
    const value = Number(raw);
    if (Number.isFinite(value)) setChoice(key, value);
  }

  function onNumberInput(key: string, raw: string): void {
    const trimmed = raw.trim();
    if (trimmed === '') {
      const next = { ...choices };
      delete next[key];
      choices = next;
      scheduleSimulate();
      return;
    }
    const value = Number(trimmed);
    if (!Number.isFinite(value) || value < 0 || value > 100) return;
    setChoice(key, value);
  }

  function clearChoice(key: string): void {
    const next = { ...choices };
    delete next[key];
    choices = next;
    scheduleSimulate();
  }

  function resetSim(): void {
    if (simTimer) {
      clearTimeout(simTimer);
      simTimer = null;
    }
    choices = {};
    seq += 1;
    sim = null;
    simBusy = false;
    simError = null;
  }

  const baseline = $derived(overview?.cumulativeGpa ?? null);
  const cumulativeAvailable = $derived(overview?.cumulativeAvailable ?? false);
  const cumulativeNote = $derived(overview?.cumulativeNote ?? null);
  const cumulativeDelta = $derived.by(() => {
    if (!sim || !sim.cumulativeAvailable || sim.cumulativeGpa == null || baseline == null) return null;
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
          حرّك شريط التقدير المتوقع (من 0 إلى 100) لأي مقرر من مقررات الفصل الحالي لمعرفة أثره على
          معدلك الفصلي والتراكمي.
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
    {#if overview && !cumulativeAvailable}
      <div class="sim-error" role="status">
        <Icon name="alert" size={15} />
        {cumulativeNote ?? 'تعذّر حساب المعدل التراكمي المتوقع لعدم توفر بيانات كافية في كشف الدرجات.'}
      </div>
    {/if}
    <div class="sim-grid">
      {#each courses as c (c.key)}
        {let val = $derived(choices[c.key])}
        <div class="sim-course">
          <div class="sim-course-top">
            <span class="sim-course-info">
              <span class="sim-course-name">{c.name}</span>
              <span class="sim-course-meta">
                <span class="sim-course-code ltr">{c.code}</span>
                <span class="sim-course-units">{fmtNum(c.units)} وحدات</span>
              </span>
            </span>
            <span class="sim-value-wrap">
              <input
                class="sim-value-input num"
                type="number"
                min="0"
                max="100"
                step="1"
                inputmode="decimal"
                placeholder="—"
                value={val === undefined ? '' : val}
                oninput={(e) => onNumberInput(c.key, (e.target as HTMLInputElement).value)}
                aria-label="التقدير المتوقع لمقرر {c.name} من 0 إلى 100"
              />
              <span class="sim-value-unit">%</span>
            </span>
          </div>
          <div class="sim-slider-row">
            <span class="sim-bound ltr">0</span>
            <input
              class="sim-slider"
              type="range"
              min="0"
              max="100"
              step="0.5"
              value={val === undefined ? 0 : val}
              oninput={(e) => onSliderInput(c.key, (e.target as HTMLInputElement).value)}
              aria-label="شريط التقدير المتوقع لمقرر {c.name}"
            />
            <span class="sim-bound ltr">100</span>
          </div>
          <div class="sim-course-foot tiny muted">
            {#if val === undefined}
              <span>غير محدد — حرّك الشريط أو اكتب التقدير لإدخاله في الحساب.</span>
            {:else}
              <span>التقدير المتوقع: <b class="num">{fmtNum(val)}%</b></span>
              <button
                type="button"
                class="sim-clear"
                onclick={() => clearChoice(c.key)}
                aria-label="إزالة تقدير مقرر {c.name}"
              >
                إزالة
              </button>
            {/if}
          </div>
        </div>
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
          {#if !sim.cumulativeAvailable}
            <span class="sim-metric-val num">—</span>
            <span class="sim-metric-sub tiny muted">
              {sim.cumulativeNote ?? 'غير متاح لعدم توفر بيانات كافية في كشف الدرجات.'}
            </span>
          {:else}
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
          {/if}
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
    min-width: 0;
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
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 10px;
  }
  .sim-course {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    border-radius: 14px;
    background: var(--bg-soft);
    border: 1px solid var(--border);
    min-width: 0;
  }
  .sim-course-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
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
    font-size: 14px;
    font-weight: 700;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .sim-course-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .sim-course-code {
    padding: 0 5px;
    border-radius: 5px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    font-weight: 600;
  }
  .sim-value-wrap {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    direction: ltr;
    padding: 4px 8px;
    border-radius: 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }
  .sim-value-input {
    width: 52px;
    border: none;
    background: transparent;
    color: var(--text);
    font-family: inherit;
    font-size: 15px;
    font-weight: 800;
    text-align: center;
    padding: 0;
    outline: none;
    -moz-appearance: textfield;
    appearance: textfield;
  }
  .sim-value-input::-webkit-outer-spin-button,
  .sim-value-input::-webkit-inner-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }
  .sim-value-wrap:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-ring);
  }
  .sim-value-unit {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-faint);
  }
  .sim-slider-row {
    display: flex;
    align-items: center;
    gap: 8px;
    direction: ltr;
  }
  .sim-bound {
    flex: none;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-faint);
    width: 24px;
    text-align: center;
  }
  .sim-slider {
    flex: 1;
    min-width: 0;
    height: 28px;
    margin: 0;
    direction: ltr;
    accent-color: var(--accent);
    cursor: pointer;
    touch-action: pan-y;
  }
  .sim-slider::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 999px;
    background: var(--border-strong);
  }
  .sim-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 22px;
    height: 22px;
    margin-top: -8px;
    border-radius: 50%;
    background: var(--accent);
    border: 3px solid var(--bg-elevated);
    box-shadow: 0 1px 5px rgba(0, 0, 0, 0.25);
  }
  .sim-slider::-moz-range-track {
    height: 6px;
    border-radius: 999px;
    background: var(--border-strong);
  }
  .sim-slider::-moz-range-thumb {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--accent);
    border: 3px solid var(--bg-elevated);
    box-shadow: 0 1px 5px rgba(0, 0, 0, 0.25);
  }
  .sim-slider:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
    border-radius: 999px;
  }
  .sim-course-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 20px;
    line-height: 1.5;
  }
  .sim-course-foot b {
    color: var(--text);
  }
  .sim-clear {
    flex: none;
    border: none;
    background: transparent;
    color: var(--accent);
    font-family: inherit;
    font-size: 11.5px;
    font-weight: 700;
    padding: 2px 4px;
    border-radius: 6px;
  }
  .sim-clear:hover {
    background: var(--accent-soft);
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
