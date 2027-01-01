<script lang="ts">
  import { untrack } from 'svelte';
  import { app } from '../stores/app.svelte';
  import {
    ABSENCE_LEVEL_LABELS,
    ATTENDANCE_LABELS,
    clampPercent,
    fmtNum,
    fmtText,
    normalizeAr,
    textOrNum,
  } from '../format';
  import type {
    AbsenceLevel,
    AbsenceStat,
    AttendanceStat,
    Course,
    CourseAbsence,
    CourseworkTotal,
  } from '../types';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  type Tab = 'lectures' | 'attendance' | 'grades';
  type Tone = 'danger' | 'warn' | 'ok' | 'none';

  const tabOrder: Tab[] = ['lectures', 'attendance', 'grades'];

  function onTabKeydown(e: KeyboardEvent, current: Tab): void {
    const index = tabOrder.indexOf(current);
    let next: Tab | null = null;
    if (e.key === 'ArrowLeft') next = tabOrder[(index + 1) % tabOrder.length];
    else if (e.key === 'ArrowRight') next = tabOrder[(index - 1 + tabOrder.length) % tabOrder.length];
    else if (e.key === 'Home') next = tabOrder[0];
    else if (e.key === 'End') next = tabOrder[tabOrder.length - 1];
    if (!next) return;
    e.preventDefault();
    tab = next;
    queueMicrotask(() => document.getElementById(`course-tab-${next}`)?.focus());
  }

  const data = $derived(app.cached?.courses ?? null);
  const courses = $derived(data?.courses ?? []);
  const report = $derived(app.absence);
  const threshold = $derived(report?.threshold ?? app.study.absenceThreshold);
  const absenceByKey = $derived.by(() => {
    const map = new Map<string, CourseAbsence>();
    for (const c of report?.courses ?? []) map.set(c.key, c);
    return map;
  });

  let selectedKey = $state<string | null>(null);
  let tab = $state<Tab>('lectures');
  let query = $state('');
  let lastNonce = 0;

  const selected = $derived<Course | null>(
    courses.find((c) => c.key === selectedKey) ?? courses[0] ?? null,
  );
  const selectedAbsence = $derived<CourseAbsence | null>(
    selected ? (absenceByKey.get(selected.key) ?? null) : null,
  );

  const filtered = $derived.by(() => {
    const q = normalizeAr(query);
    if (!q) return courses;
    return courses.filter(
      (c) =>
        normalizeAr(c.name).includes(q) ||
        c.code.toLowerCase().includes(q) ||
        normalizeAr(c.code).includes(q),
    );
  });

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب المقررات من المنظومة…'
      : app.sectionMessage(
          'courses',
          'لم تُجلب بيانات المقررات بعد. اضغط تحديث لجلبها من المنظومة.',
        ),
  );

  // Apply focus requests from the AI `navigate` tool (course key / tab).
  $effect(() => {
    const focus = app.courseFocus;
    if (!focus || focus.nonce === lastNonce) return;
    lastNonce = focus.nonce;
    const list = untrack(() => courses);
    if (focus.key) {
      const needle = normalizeAr(focus.key);
      const match =
        list.find((c) => c.key === focus.key) ??
        list.find((c) => c.code === focus.key) ??
        list.find((c) => {
          const name = normalizeAr(c.name);
          const code = normalizeAr(c.code);
          return name.length > 0 && needle.length > 0 && (name.includes(needle) || needle.includes(name) || (code.length > 0 && needle.includes(code)));
        });
      if (match) selectedKey = match.key;
    }
    if (focus.tab === 'lectures') tab = 'lectures';
    else if (focus.tab === 'grades') tab = 'grades';
  });

  /** Mirrors the backend rule: strictly greater than the threshold is deprivation. */
  function toneOf(percent: number | null | undefined): Tone {
    if (percent === null || percent === undefined || Number.isNaN(percent)) return 'none';
    const limit = threshold;
    if (percent > limit + 1e-9) return 'danger';
    if (percent >= limit * 0.8 - 1e-9) return 'warn';
    return 'ok';
  }

  function toneOfLevel(level: AbsenceLevel | null | undefined): Tone {
    if (level === 'deprived') return 'danger';
    if (level === 'near') return 'warn';
    if (level === 'safe') return 'ok';
    return 'none';
  }

  function statFor(
    ca: CourseAbsence | null | undefined,
    stat: AttendanceStat,
    index: number,
  ): AbsenceStat | null {
    if (!ca) return null;
    return ca.stats.find((s) => s.label === stat.label) ?? ca.stats[index] ?? null;
  }

  function attTone(
    stat: AttendanceStat,
    ca: CourseAbsence | null | undefined,
    index: number,
  ): Tone {
    const info = statFor(ca, stat, index);
    return info ? toneOfLevel(info.level) : toneOf(stat.percent);
  }

  function toneColor(tone: Tone): string {
    if (tone === 'danger') return 'var(--danger)';
    if (tone === 'warn') return 'var(--warn)';
    if (tone === 'ok') return 'var(--success)';
    return 'var(--text)';
  }

  function shortAttLabel(label: string): string {
    if (label.includes('نظري')) return 'نظري';
    if (label.includes('عملي')) return 'عملي';
    return label || 'حضور';
  }

  function courseworkPercent(total: CourseworkTotal | null): number | null {
    if (!total || total.maxScore == null || total.earnedScore == null || total.maxScore <= 0) {
      return null;
    }
    return clampPercent((total.earnedScore / total.maxScore) * 100);
  }

</script>

<div class="page">
  {#if !data}
    <div class="card">
      <EmptyState
        icon="book"
        tone={app.syncRunning ? 'accent' : 'warn'}
        title={app.syncRunning ? 'جارٍ جلب المقررات…' : 'لا تتوفر بيانات المقررات'}
        message={emptyMessage}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else if courses.length === 0}
    <div class="card">
      <EmptyState
        icon="book"
        title="لا توجد مقررات مسجلة"
        message="لم تُسجل مقررات في هذا الفصل الدراسي، أو لم تُنشر بعد. حدّث البيانات من المنظومة للمحاولة مجدداً."
        actionLabel="تحديث الآن"
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else}
    <div class="courses-meta">
      {#if data.term}
        <span class="chip chip-accent"><Icon name="calendar" size={13} /> {data.term}</span>
      {/if}
      {#each data.summary as m, i (m.label + i)}
        <span class="chip">{m.label}: <strong class="num">{fmtText(m.value)}</strong></span>
      {/each}
      <span class="chip chip-warn" title="الحرمان يُحسب لكل مقرر على حدة، ولكل من النظري والعملي، عندما تتجاوز النسبة الحد">
        <Icon name="percent" size={13} /> حد الحرمان: <strong class="num">{fmtNum(threshold)}%</strong>
      </span>
      {#if report && report.deprivedCount > 0}
        <button
          type="button"
          class="chip chip-danger chip-btn"
          onclick={() => {
            const first = report.courses.find((c) => c.level === 'deprived');
            if (first) selectedKey = first.key;
            tab = 'attendance';
          }}
        >
          <Icon name="alert" size={13} /> {report.deprivedCount} مقرر متجاوز الحد
        </button>
      {/if}
    </div>

    <div class="courses-layout">
      <aside class="card list-card">
        <div class="list-search">
          <span class="search-ic"><Icon name="search" size={16} /></span>
          <input
            class="input input-sm with-search"
            type="search"
            placeholder="ابحث بالاسم أو الرمز…"
            bind:value={query}
            aria-label="بحث في المقررات"
          />
        </div>

        <div class="list-count tiny faint">
          {filtered.length === courses.length
            ? `${courses.length} مقررات`
            : `${filtered.length} من ${courses.length} مقررات`}
        </div>

        <div class="course-list">
          {#each filtered as c (c.key)}
            {let isActive = $derived(selected?.key === c.key)}
            <button
              type="button"
              class={{ 'course-item': true, active: isActive }}
              aria-pressed={isActive}
              onclick={() => (selectedKey = c.key)}
            >
              <span class="ci-name">{fmtText(c.name)}</span>
              <span class="ci-meta">
                <span class="ci-code">{c.code}</span>
                {#if c.unitsText}
                  <span class="ci-units">{c.unitsText}</span>
                {/if}
              </span>
              {#if c.attendanceStats.length > 0}
                {let ca = $derived(absenceByKey.get(c.key) ?? null)}
                <span class="ci-att">
                  {#each c.attendanceStats as st, si (si)}
                    {let tone = $derived(attTone(st, ca, si))}
                    <span
                      class={{ 'att-mini': true, 'is-danger': tone === 'danger', 'is-warn': tone === 'warn' }}
                    >
                      <span>{shortAttLabel(st.label)}</span>
                      <span class="att-mini-val">{fmtText(st.percentText)}</span>
                    </span>
                  {/each}
                </span>
              {/if}
            </button>
          {:else}
            <div class="no-results small muted">لا توجد مقررات تطابق بحثك.</div>
          {/each}
        </div>
      </aside>

      <section class="detail">
        {#if !selected}
          <div class="card">
            <EmptyState compact icon="book" title="اختر مقرراً" message="اختر مقرراً من القائمة لعرض تفاصيله." />
          </div>
        {:else}
          <div class="card detail-head">
            <div class="dh-codes">
              <span class="chip chip-accent ltr">{selected.code}</span>
              {#if selected.unitsText}
                <span class="chip"><Icon name="book" size={13} /> {selected.unitsText}</span>
              {/if}
            </div>
            <h2 class="dh-name">{fmtText(selected.name)}</h2>
            {#if selected.theoryGroup || selected.practicalGroup}
              <div class="dh-groups">
                {#if selected.theoryGroup}
                  <span class="dh-group">
                    <Icon name="user" size={14} /> المجموعة النظرية: <strong>{selected.theoryGroup}</strong>
                  </span>
                {/if}
                {#if selected.practicalGroup}
                  <span class="dh-group">
                    <Icon name="tool" size={14} /> المجموعة العملية: <strong>{selected.practicalGroup}</strong>
                  </span>
                {/if}
              </div>
            {/if}
          </div>

          <div class="tabs" role="tablist" aria-label="تفاصيل المقرر">
            <button
              type="button"
              id="course-tab-lectures"
              class={{ tab: true, active: tab === 'lectures' }}
              role="tab"
              aria-selected={tab === 'lectures'}
              aria-controls="course-tabpanel"
              tabindex={tab === 'lectures' ? 0 : -1}
              onclick={() => (tab = 'lectures')}
              onkeydown={(e) => onTabKeydown(e, 'lectures')}
            >
              <Icon name="clock" size={16} /> المحاضرات
              <span class="tab-count">{selected.lectures.length}</span>
            </button>
            <button
              type="button"
              id="course-tab-attendance"
              class={{ tab: true, active: tab === 'attendance' }}
              role="tab"
              aria-selected={tab === 'attendance'}
              aria-controls="course-tabpanel"
              tabindex={tab === 'attendance' ? 0 : -1}
              onclick={() => (tab = 'attendance')}
              onkeydown={(e) => onTabKeydown(e, 'attendance')}
            >
              <Icon name="percent" size={16} /> الحضور والغياب
              <span class="tab-count">{selected.attendanceStats.length}</span>
            </button>
            <button
              type="button"
              id="course-tab-grades"
              class={{ tab: true, active: tab === 'grades' }}
              role="tab"
              aria-selected={tab === 'grades'}
              aria-controls="course-tabpanel"
              tabindex={tab === 'grades' ? 0 : -1}
              onclick={() => (tab = 'grades')}
              onkeydown={(e) => onTabKeydown(e, 'grades')}
            >
              <Icon name="chart" size={16} /> أعمال الفصل
              <span class="tab-count">{selected.coursework.length}</span>
            </button>
          </div>

          <div
            class="tab-panel"
            id="course-tabpanel"
            role="tabpanel"
            aria-labelledby={`course-tab-${tab}`}
          >
          {#if tab === 'lectures'}
            {#if selected.lectures.length === 0}
              <div class="card">
                <EmptyState compact icon="clock" title="لا توجد محاضرات مسجلة" message="لم تُسجل محاضرات لهذا المقرر حتى الآن." />
              </div>
            {:else}
              <div class="table-wrap table-cards-wrap">
                <table class="table table-cards">
                  <thead>
                    <tr>
                      <th>#</th>
                      <th>المحاضرة</th>
                      <th>التاريخ</th>
                      <th>النوع</th>
                      <th>الساعات</th>
                      <th>الحالة</th>
                      <th>ملاحظات</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each selected.lectures as lec (lec.index)}
                      <tr>
                        <td class="cell-num muted" data-label="#">{lec.index}</td>
                        <td class="strong" data-label="المحاضرة">{fmtText(lec.title)}</td>
                        <td class="cell-num" data-label="التاريخ">{fmtText(lec.date)}</td>
                        <td data-label="النوع">
                          {#if lec.kind}
                            <span class="chip">{lec.kind}</span>
                          {:else}
                            <span class="faint">—</span>
                          {/if}
                        </td>
                        <td class="cell-num" data-label="الساعات">{fmtText(lec.hoursText || fmtNum(lec.hours))}</td>
                        <td data-label="الحالة">
                          <span
                            class={{ chip: true, 'chip-success': lec.attendance === 'present', 'chip-danger': lec.attendance === 'absent' }}
                          >
                            {ATTENDANCE_LABELS[lec.attendance] ?? lec.attendance}
                          </span>
                        </td>
                        <td class="muted small" data-label="ملاحظات">{fmtText(lec.notes)}</td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {/if}
          {:else if tab === 'attendance'}
            {#if selected.attendanceStats.length === 0}
              <div class="card">
                <EmptyState compact icon="percent" title="لا توجد إحصاءات حضور" message="لم تُرصد بيانات الحضور والغياب لهذا المقرر بعد." />
              </div>
            {:else}
              <div class="att-rule small muted">
                <Icon name="info" size={15} />
                <span>
                  الحرمان عندما تتجاوز نسبة الغياب <strong>{fmtNum(threshold)}%</strong> لكل مقرر على
                  حدة؛ التساوي مع الحد ليس حرماناً. النظري والعملي يُقيَّمان كلٌّ على حدة.
                </span>
              </div>
              <div class="att-grid">
                {#each selected.attendanceStats as st, i (i)}
                  {let info = $derived(statFor(selectedAbsence, st, i))}
                  {let tone = $derived(info ? toneOfLevel(info.level) : toneOf(st.percent))}
                  <div class="card card-soft att-card">
                    <div class="att-head">
                      <div class="att-title-row">
                        <div class="att-title">{fmtText(st.label)}</div>
                        {#if info && info.level !== 'unknown'}
                          <span
                            class={{ 'att-level': true, 'is-danger': info.level === 'deprived', 'is-warn': info.level === 'near', 'is-ok': info.level === 'safe' }}
                          >
                            {ABSENCE_LEVEL_LABELS[info.level] ?? info.level}
                          </span>
                        {/if}
                      </div>
                      <span class="att-val num" style="color: {toneColor(tone)}">
                        {fmtText(st.percentText)}
                      </span>
                    </div>
                    <div class="progress">
                      <div
                        class={{ 'progress-bar': true, 'is-danger': tone === 'danger', 'is-warn': tone === 'warn', 'is-success': tone === 'ok' }}
                        style="width: {clampPercent(st.percent)}%"
                      ></div>
                    </div>
                    <div class="att-nums">
                      {#if st.registeredHours != null}
                        <span><b class="num">{st.registeredHours}</b> ساعة مسجلة</span>
                      {/if}
                      {#if st.present != null}
                        <span class="ok"><b class="num">{st.present}</b> حضور</span>
                      {/if}
                      {#if st.absent != null}
                        <span class="bad"><b class="num">{st.absent}</b> غياب</span>
                      {/if}
                      {#if st.unrecorded != null}
                        <span><b class="num">{st.unrecorded}</b> غير مرصودة</span>
                      {/if}
                      {#if info?.allowedHours != null}
                        <span title="الساعات المسموح غيابها عند الحد الحالي">
                          المسموح: <b class="num">{fmtNum(info.allowedHours, 1)}</b> ساعة
                        </span>
                      {/if}
                      {#if info?.remainingHours != null}
                        <span
                          class={info.remainingHours > 0 ? 'ok' : 'bad'}
                          title="الساعات الكاملة المتبقية قبل الوصول إلى حد الحرمان"
                        >
                          المتبقي قبل الحد: <b class="num">{fmtNum(info.remainingHours)}</b> ساعة
                        </span>
                      {/if}
                    </div>
                    {#if st.details.length > 0}
                      <div class="att-details">
                        {#each st.details as d, di (di)}
                          <span>{d}</span>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
          {:else}
            {#if selected.coursework.length === 0 && !selected.courseworkTotal}
              <div class="card">
                <EmptyState compact icon="chart" title="لا توجد أعمال فصل مرصودة" message="لم تُرصد درجات أعمال الفصل لهذا المقرر بعد." />
              </div>
            {:else}
              {let total = $derived(selected.courseworkTotal)}
              {let pct = $derived(courseworkPercent(total))}
              {#if total && pct !== null}
                <div class="card card-soft cw-summary">
                  <div class="cw-summary-text">
                    <div class="cw-summary-title">مجموع أعمال الفصل</div>
                    <div class="cw-summary-sub muted small">
                      المحصلة {textOrNum(total.earnedText, total.earnedScore)} من {textOrNum(total.maxText, total.maxScore)}
                    </div>
                  </div>
                  <div class="cw-summary-bar">
                    <div class="progress">
                      <div class="progress-bar" style="width: {pct}%"></div>
                    </div>
                  </div>
                  <div class="cw-summary-val num">{fmtNum(pct, 1)}%</div>
                </div>
              {/if}

              <div class="table-wrap table-cards-wrap">
                <table class="table table-cards">
                  <thead>
                    <tr>
                      <th>#</th>
                      <th>البند</th>
                      <th>النوع</th>
                      <th>الدرجة العظمى</th>
                      <th>الدرجة المحصلة</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each selected.coursework as item (item.index)}
                      <tr>
                        <td class="cell-num muted" data-label="#">{item.index}</td>
                        <td class="strong" data-label="البند">{fmtText(item.title)}</td>
                        <td data-label="النوع">
                          {#if item.kind}
                            <span class="chip">{item.kind}</span>
                          {:else}
                            <span class="faint">—</span>
                          {/if}
                        </td>
                        <td class="cell-num" data-label="الدرجة العظمى">{textOrNum(item.maxText, item.maxScore)}</td>
                        <td class="cell-num strong" data-label="الدرجة المحصلة">{textOrNum(item.earnedText, item.earnedScore)}</td>
                      </tr>
                    {/each}
                  </tbody>
                  {#if total}
                    <tfoot>
                      <tr>
                        <td colspan="3" class="card-total-label">المجموع</td>
                        <td class="cell-num" data-label="الدرجة العظمى">{textOrNum(total.maxText, total.maxScore)}</td>
                        <td class="cell-num" data-label="الدرجة المحصلة">{textOrNum(total.earnedText, total.earnedScore)}</td>
                      </tr>
                    </tfoot>
                  {/if}
                </table>
              </div>
            {/if}
          {/if}
          </div>
        {/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .courses-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .courses-layout {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .list-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    position: sticky;
    top: 0;
    max-height: calc(100vh - 140px);
  }
  .list-search {
    position: relative;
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
  .list-count {
    padding: 0 4px;
  }
  .course-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    min-height: 0;
    padding-inline-end: 2px;
  }
  .course-item {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    padding: 10px 12px;
    border: 1px solid transparent;
    border-radius: 12px;
    background: var(--bg-soft);
    text-align: start;
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease;
  }
  .course-item:hover {
    border-color: var(--border-strong);
  }
  .course-item.active {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
  }
  .ci-name {
    font-size: 13.5px;
    font-weight: 700;
    line-height: 1.55;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .ci-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .ci-code {
    direction: ltr;
    padding: 1px 7px;
    border-radius: 6px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
  }
  .ci-units {
    font-size: 11.5px;
    color: var(--text-muted);
    font-weight: 500;
  }
  .ci-att {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .att-mini {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--bg-elevated);
    color: var(--text-muted);
    font-size: 10.5px;
    font-weight: 600;
    line-height: 1.7;
  }
  .att-mini-val {
    font-variant-numeric: tabular-nums;
    direction: ltr;
  }
  .att-mini.is-warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .att-mini.is-danger {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .no-results {
    padding: 18px 8px;
    text-align: center;
  }

  .detail {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .tab-panel {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .detail-head {
    padding: 20px 22px;
  }
  .dh-codes {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .dh-name {
    margin-top: 8px;
    font-size: 21px;
    font-weight: 800;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }
  .dh-groups {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    margin-top: 10px;
  }
  .dh-group {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .dh-group :global(.icon) {
    color: var(--accent);
  }
  .dh-group strong {
    color: var(--text);
    font-weight: 700;
  }

  .tabs {
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 12px;
    background: var(--bg-soft);
    width: fit-content;
    max-width: 100%;
    overflow-x: auto;
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 36px;
    padding: 0 14px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--text-muted);
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    transition:
      background-color 0.15s ease,
      color 0.15s ease;
  }
  .tab:hover {
    color: var(--text);
  }
  .tab.active {
    background: var(--bg-elevated);
    color: var(--accent);
    box-shadow: var(--shadow-sm);
  }
  .tab-count {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--bg-soft-2);
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 700;
    text-align: center;
    font-variant-numeric: tabular-nums;
    line-height: 1.7;
  }
  .tab.active .tab-count {
    background: var(--accent-soft-2);
    color: var(--accent);
  }

  .att-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 14px;
  }
  .att-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px;
  }
  .chip-btn {
    cursor: pointer;
    font-family: inherit;
  }
  .chip-btn:hover {
    filter: brightness(0.97);
  }
  .att-rule {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    line-height: 1.75;
    padding: 0 2px 2px;
  }
  .att-rule :global(.icon) {
    flex: none;
    margin-top: 3px;
    color: var(--accent);
  }
  .att-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }
  .att-title-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .att-title {
    font-size: 14.5px;
    font-weight: 700;
  }
  .att-level {
    align-self: flex-start;
    padding: 0 8px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 700;
    line-height: 1.8;
  }
  .att-level.is-danger {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .att-level.is-warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .att-level.is-ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .att-val {
    font-size: 24px;
    font-weight: 800;
    line-height: 1.1;
  }
  .att-nums {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .att-nums span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    font-size: 11.5px;
    color: var(--text-muted);
    line-height: 1.7;
  }
  .att-nums span b {
    color: var(--text);
    font-weight: 700;
  }
  .att-nums span.ok b {
    color: var(--success);
  }
  .att-nums span.bad b {
    color: var(--danger);
  }
  .att-details {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    line-height: 1.7;
    color: var(--text-faint);
  }

  .cw-summary {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 16px 18px;
  }
  .cw-summary-text {
    min-width: 0;
    flex: none;
  }
  .cw-summary-title {
    font-size: 14px;
    font-weight: 700;
  }
  .cw-summary-bar {
    flex: 1;
    min-width: 80px;
  }
  .cw-summary-val {
    flex: none;
    font-size: 20px;
    font-weight: 800;
    color: var(--accent);
  }

  @media (max-width: 980px) {
    .courses-layout {
      grid-template-columns: minmax(0, 1fr);
    }
    .list-card {
      position: static;
      max-height: 320px;
    }
  }
</style>
