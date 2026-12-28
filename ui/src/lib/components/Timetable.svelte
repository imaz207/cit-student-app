<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { fmtText, normalizeAr, splitSlot, weekdayAr } from '../format';
  import type { TimetableCell } from '../types';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  const data = $derived(app.cached?.timetable ?? null);

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب جدول المحاضرات من المنظومة…'
      : app.sectionMessage(
          'timetable',
          'لم يُجلب جدول المحاضرات بعد. اضغط تحديث لجلب البيانات من المنظومة.',
        ),
  );

  const todayName = weekdayAr(new Date());

  const focusDay = $derived.by(() => {
    const f = app.timetableFocus;
    return f && f.day ? normalizeAr(f.day) : '';
  });

  const isToday = (day: string): boolean => normalizeAr(day) === normalizeAr(todayName);
  const isFocus = (day: string): boolean => focusDay.length > 0 && normalizeAr(day) === focusDay;

  function cellColor(course: string): string {
    const palette = [
      '#e2580b',
      '#0ea5e9',
      '#8b5cf6',
      '#10b981',
      '#d97706',
      '#ec4899',
      '#14b8a6',
      '#6366f1',
    ];
    let h = 0;
    for (let i = 0; i < course.length; i++) {
      h = (h * 31 + course.charCodeAt(i)) >>> 0;
    }
    return palette[h % palette.length];
  }

  function gridRow(cell: TimetableCell): string {
    const total = data?.slots.length ?? 0;
    if (total === 0) return '2 / span 1';
    const start = Math.max(0, Math.min(cell.startSlot, total - 1));
    const span = Math.max(1, Math.min(cell.span || 1, total - start));
    return `${start + 2} / span ${span}`;
  }
</script>

<div class="page">
  {#if !data}
    <div class="card">
      <EmptyState
        icon="calendar"
        tone={app.syncRunning ? 'accent' : 'warn'}
        title={app.syncRunning ? 'جارٍ جلب الجدول…' : 'لا يتوفر جدول المحاضرات'}
        message={emptyMessage}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else if data.slots.length === 0 || data.days.length === 0}
    <div class="card">
      <EmptyState
        icon="calendar"
        title="الجدول فارغ"
        message="لم تُنشر المحاضرات لهذا الفصل الدراسي بعد. ستظهر هنا تلقائياً بعد تحديث البيانات."
      />
    </div>
  {:else}
    <div class="tt-meta">
      {#if data.term}
        <span class="chip chip-accent"><Icon name="calendar" size={13} /> {data.term}</span>
      {/if}
      {#if data.studentName}
        <span class="chip"><Icon name="user" size={13} /> {data.studentName}</span>
      {/if}
      {#if data.studentId}
        <span class="chip">رقم القيد: {data.studentId}</span>
      {/if}
    </div>

    <div class="tt-card card">
      <div class="tt-scroll">
        <div
          class="tt-grid"
          style="grid-template-columns: 92px repeat({data.days.length}, minmax(148px, 1fr)); grid-template-rows: 42px repeat({data.slots.length}, minmax(74px, auto));"
        >
          <div class="tt-corner" style="grid-column: 1; grid-row: 1;">الوقت</div>

          {#each data.days as d, di (d.day + di)}
            <div
              class={{ 'tt-day': true, 'is-today': isToday(d.day), 'is-focus': isFocus(d.day) }}
              style="grid-column: {di + 2}; grid-row: 1;"
            >
              <span>{fmtText(d.day)}</span>
              {#if isToday(d.day)}
                <span class="tt-today-tag">اليوم</span>
              {/if}
            </div>
          {/each}

          {#each data.slots as slot, si (si)}
            {let parts = $derived(splitSlot(slot))}
            <div class="tt-slot" style="grid-column: 1; grid-row: {si + 2};">
              <span class="tt-slot-start">{parts[0]}</span>
              {#if parts[1]}
                <span class="tt-slot-end">{parts[1]}</span>
              {/if}
            </div>
          {/each}

          {#each data.days as d, di (d.day + di)}
            {#each d.cells as cell, ci (cell.startSlot + '-' + ci)}
              {#if cell.entries.length > 0}
                <div
                  class={{ 'tt-cell': true, 'is-today': isToday(d.day), 'is-focus': isFocus(d.day) }}
                  style="grid-column: {di + 2}; grid-row: {gridRow(cell)};"
                >
                  {#each cell.entries as entry, ei (ei)}
                    <div class="tt-entry" style="--course: {cellColor(entry.course)};">
                      <div class="tt-entry-course">{fmtText(entry.course)}</div>
                      {#if entry.kind || entry.groupRoom}
                        <div class="tt-entry-tags">
                          {#if entry.kind}
                            <span class="tt-tag kind">{entry.kind}</span>
                          {/if}
                          {#if entry.groupRoom}
                            <span class="tt-tag">{entry.groupRoom}</span>
                          {/if}
                        </div>
                      {/if}
                      {#if entry.details.length > 0}
                        <div class="tt-entry-details">
                          {#each entry.details as line, li (li)}
                            <span>{line}</span>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            {/each}
          {/each}
        </div>
      </div>
      <div class="tt-legend tiny faint">
        <span><span class="legend-dot"></span> المحاضرات ملونة حسب المقرر</span>
        <span>مرّر أفقياً إذا لم يظهر الجدول كاملاً</span>
      </div>
    </div>
  {/if}
</div>

<style>
  .tt-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .tt-card {
    padding: 14px;
  }
  .tt-scroll {
    overflow-x: auto;
    padding-bottom: 4px;
  }
  .tt-grid {
    display: grid;
    gap: 6px;
    min-width: 720px;
  }
  .tt-corner {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-soft);
    border-radius: 10px;
    font-size: 12px;
    font-weight: 700;
    color: var(--text-muted);
  }
  .tt-day {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background: var(--bg-soft);
    border-radius: 10px;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
  }
  .tt-day.is-today {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .tt-day.is-focus {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .tt-today-tag {
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--btn-accent);
    color: #fff;
    font-size: 10px;
    font-weight: 700;
    line-height: 1.6;
  }
  .tt-slot {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1px;
    padding: 4px 2px;
    background: var(--bg-soft);
    border-radius: 10px;
    line-height: 1.45;
  }
  .tt-slot-start {
    direction: ltr;
    font-size: 12px;
    font-weight: 700;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .tt-slot-end {
    direction: ltr;
    font-size: 10.5px;
    color: var(--text-faint);
    font-variant-numeric: tabular-nums;
  }
  .tt-cell {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    padding: 5px;
    background: var(--bg-soft);
    border-radius: 10px;
  }
  .tt-cell.is-today {
    background: color-mix(in srgb, var(--accent-soft) 70%, var(--bg-soft));
  }
  .tt-cell.is-focus {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .tt-entry {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 4px;
    padding: 7px 9px;
    background: var(--bg-elevated);
    border-inline-start: 3px solid var(--course, var(--accent));
    border-radius: 9px;
    box-shadow: var(--shadow-sm);
    min-width: 0;
  }
  .tt-entry-course {
    font-size: 12.5px;
    font-weight: 700;
    line-height: 1.5;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .tt-entry-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .tt-tag {
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--bg-soft);
    color: var(--text-muted);
    font-size: 10.5px;
    font-weight: 600;
    line-height: 1.65;
  }
  .tt-tag.kind {
    background: color-mix(in srgb, var(--course, var(--accent)) 15%, transparent);
    color: var(--course, var(--accent));
  }
  .tt-entry-details {
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 11px;
    line-height: 1.55;
    color: var(--text-muted);
  }
  .tt-legend {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 10px 4px 0;
  }
  .tt-legend span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .legend-dot {
    width: 9px;
    height: 9px;
    border-radius: 3px;
    background: linear-gradient(135deg, #fb923c, #8b5cf6);
    display: inline-block;
  }
</style>
