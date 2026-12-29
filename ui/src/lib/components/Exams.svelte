<script lang="ts">
  import { app } from '../stores/app.svelte';
  import {
    AR_MONTHS,
    countdownAr,
    daysUntilPortalDate,
    fmtText,
    formatDateObj,
    normalizeAr,
    parsePortalDate,
    weekdayAr,
  } from '../format';
  import type { Exam } from '../types';
  import EmptyState from './EmptyState.svelte';
  import Icon from './Icon.svelte';

  type Filter = 'all' | 'upcoming' | 'past';

  const data = $derived(app.cached?.exams ?? null);
  const exams = $derived(data?.exams ?? []);
  let filter = $state<Filter>('all');
  let query = $state('');

  const counts = $derived.by(() => {
    let upcoming = 0;
    let past = 0;
    for (const exam of exams) {
      const days = daysUntilPortalDate(exam.date);
      if (days === null) continue;
      if (days >= 0) upcoming++;
      else past++;
    }
    return { all: exams.length, upcoming, past };
  });

  const filterTabs = $derived<{ key: Filter; label: string; count: number }[]>([
    { key: 'all', label: 'الكل', count: counts.all },
    { key: 'upcoming', label: 'القادمة', count: counts.upcoming },
    { key: 'past', label: 'المنتهية', count: counts.past },
  ]);

  const filteredExams = $derived.by(() => {
    const q = normalizeAr(query);
    return exams.filter((exam) => {
      const days = daysUntilPortalDate(exam.date);
      if (filter === 'upcoming' && !(days !== null && days >= 0)) return false;
      if (filter === 'past' && !(days !== null && days < 0)) return false;
      if (!q) return true;
      return (
        normalizeAr(exam.courseName).includes(q) ||
        normalizeAr(exam.courseCode).includes(q) ||
        exam.courseCode.toLowerCase().includes(q) ||
        normalizeAr(exam.dayLabel).includes(q)
      );
    });
  });

  const emptyMessage = $derived(
    app.syncRunning
      ? 'جارٍ جلب جدول الامتحانات من المنظومة…'
      : app.sectionMessage(
          'exams',
          'لم يُجلب جدول الامتحانات بعد. اضغط تحديث لجلب البيانات من المنظومة.',
        ),
  );

  interface DateParts {
    day: string;
    month: string;
    weekday: string;
    full: string;
  }

  function dateParts(exam: Exam): DateParts | null {
    const d = parsePortalDate(exam.date);
    if (!d) return null;
    return {
      day: String(d.getDate()),
      month: AR_MONTHS[d.getMonth()] ?? '',
      weekday: exam.weekday || weekdayAr(d),
      full: formatDateObj(d),
    };
  }

  const upcoming = $derived.by(() => {
    for (const exam of exams) {
      const days = daysUntilPortalDate(exam.date);
      if (days !== null && days >= 0) {
        return { exam, days };
      }
    }
    return null;
  });

  function daysLabel(exam: Exam): string {
    const days = daysUntilPortalDate(exam.date);
    if (days === null) return '';
    if (days < 0) return 'انتهى';
    return countdownAr(days);
  }

  function countdownClass(exam: Exam): string {
    const days = daysUntilPortalDate(exam.date);
    if (days === null || days < 0) return '';
    if (days <= 2) return 'chip-danger';
    if (days <= 7) return 'chip-warn';
    return 'chip-accent';
  }
</script>

<div class="page">
  {#if !data}
    <div class="card">
      <EmptyState
        icon="exam"
        tone={app.syncRunning ? 'accent' : 'warn'}
        title={app.syncRunning ? 'جارٍ جلب جدول الامتحانات…' : 'لا يتوفر جدول الامتحانات'}
        message={emptyMessage}
        actionLabel={app.syncRunning ? '' : 'تحديث الآن'}
        onAction={() => app.syncNow({ manual: true })}
      />
    </div>
  {:else}
    <div class="ex-meta">
      {#if data.term}
        <span class="chip chip-accent"><Icon name="calendar" size={13} /> {data.term}</span>
      {/if}
      {#if data.studentName}
        <span class="chip"><Icon name="user" size={13} /> {data.studentName}</span>
      {/if}
      {#if data.studentId}
        <span class="chip">رقم القيد: {data.studentId}</span>
      {/if}
      {#if data.scheduledCount != null}
        <span class="chip chip-info"><Icon name="exam" size={13} /> {data.scheduledCount} امتحانات مجدولة</span>
      {/if}
    </div>

    {#if data.warnings.length > 0}
      <div class="card ex-warnings">
        <div class="card-title"><Icon name="alert" size={18} /> ملاحظات من المنظومة</div>
        <ul>
          {#each data.warnings as w, i (i)}
            <li>{w}</li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if data.unpublished || exams.length === 0}
      <div class="card">
        <EmptyState
          icon="exam"
          tone={data.unpublished ? 'warn' : 'neutral'}
          title={data.unpublished ? 'جدول الامتحانات غير منشور بعد' : 'لا توجد امتحانات مجدولة'}
          message={fmtText(
            data.message,
            'لم تنشر الكلية جدول الامتحانات لهذا الفصل حتى الآن. سيظهر هنا تلقائياً فور نشره.',
          )}
        />
      </div>
    {:else}
      {#if upcoming}
        {let parts = $derived(dateParts(upcoming.exam))}
        {let upDays = $derived(daysUntilPortalDate(upcoming.exam.date))}
        <section class="next-card">
          <div class="next-info">
            <div class="next-label"><Icon name="clock" size={15} /> الامتحان القادم</div>
            <h2 class="next-course">{fmtText(upcoming.exam.courseName)}</h2>
            <div class="next-sub">
              {#if upcoming.exam.courseCode}
                <span class="next-code">{upcoming.exam.courseCode}</span>
              {/if}
              <span>{fmtText(upcoming.exam.dayLabel)}</span>
            </div>
          </div>
          <div class="next-side">
            {#if parts}
              <div class="next-date">
                <div class="next-day">{parts.day}</div>
                <div class="next-month">{parts.month}</div>
              </div>
              <div class="next-weekday">{parts.weekday}</div>
            {/if}
            {#if upDays !== null}
              <span class={{ 'next-count': true, 'is-soon': upDays <= 2 }}>{countdownAr(upDays)}</span>
            {/if}
          </div>
        </section>
      {/if}

      <div class="exam-tools">
        <div class="exam-filters" role="tablist" aria-label="تصفية الامتحانات">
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
        {#if exams.length > 3}
          <div class="exam-search">
            <span class="search-ic"><Icon name="search" size={15} /></span>
            <input
              class="input input-sm with-search"
              type="search"
              placeholder="ابحث بالمقرر أو الرمز…"
              bind:value={query}
              aria-label="بحث في الامتحانات"
            />
          </div>
        {/if}
      </div>

      {#if filteredExams.length === 0}
        <div class="card">
          <EmptyState
            compact
            icon="search"
            title="لا توجد نتائج"
            message="لا يوجد امتحان يطابق البحث أو التصفية الحالية."
          />
        </div>
      {:else}
      <div class="exam-list">
        {#each filteredExams as exam, i (i)}
          {let parts = $derived(dateParts(exam))}
          {let days = $derived(daysUntilPortalDate(exam.date))}
          {let isNext = $derived(upcoming?.exam === exam)}
          {let isPast = $derived(days !== null && days < 0)}
          <div class={{ card: true, 'exam-row': true, 'is-next': isNext, 'is-past': isPast }}>
            <div class="exam-index">{exam.index ?? i + 1}</div>

            {#if parts}
              <div class="exam-date">
                <div class="exam-day">{parts.day}</div>
                <div class="exam-month">{parts.month}</div>
                <div class="exam-weekday">{parts.weekday}</div>
              </div>
            {:else}
              <div class="exam-date exam-date-text">
                <Icon name="calendar" size={18} />
                <span>{fmtText(exam.dayLabel)}</span>
              </div>
            {/if}

            <div class="exam-main">
              <div class="exam-name">{fmtText(exam.courseName)}</div>
              <div class="exam-sub">
                {#if exam.courseCode}
                  <span class="exam-code">{exam.courseCode}</span>
                {/if}
                {#if parts}
                  <span class="muted small">{parts.full}</span>
                {:else if exam.dayLabel}
                  <span class="muted small">{exam.dayLabel}</span>
                {/if}
              </div>
            </div>

            <div class="exam-side">
              {#if isNext}
                <span class="chip chip-accent"><Icon name="sparkles" size={12} /> التالي</span>
              {/if}
              {#if days !== null}
                <span class="chip {countdownClass(exam)}">{daysLabel(exam)}</span>
              {:else if exam.dayLabel}
                <span class="chip">{exam.dayLabel}</span>
              {/if}
            </div>
          </div>
        {/each}
      </div>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .ex-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .ex-warnings {
    border-color: color-mix(in srgb, var(--warn) 35%, var(--border));
    background: var(--warn-soft);
  }
  .ex-warnings .card-title {
    color: var(--warn);
    margin-bottom: 6px;
  }
  .ex-warnings ul {
    margin: 0;
    padding-inline-start: 20px;
    color: var(--text);
    font-size: 13.5px;
    line-height: 1.9;
  }

  .next-card {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 22px 26px;
    border-radius: 20px;
    overflow: hidden;
    color: var(--hero-text);
    background: var(--hero-bg);
    border: 1px solid var(--hero-border);
    box-shadow: var(--hero-shadow);
  }
  .next-info {
    min-width: 0;
  }
  .next-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--hero-accent);
  }
  .next-course {
    margin-top: 6px;
    font-size: 24px;
    font-weight: 800;
    line-height: 1.45;
    overflow-wrap: anywhere;
    color: var(--hero-text);
  }
  .next-sub {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
    font-size: 13.5px;
    color: var(--hero-muted);
  }
  .next-code {
    padding: 1px 9px;
    border-radius: 999px;
    background: var(--hero-chip-bg);
    border: 1px solid var(--hero-chip-border);
    color: var(--hero-chip-text);
    font-size: 12px;
    font-weight: 600;
    direction: ltr;
  }
  .next-side {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 14px 20px;
    border-radius: 16px;
    background: var(--hero-panel-bg);
    border: 1px solid var(--hero-panel-border);
  }
  .next-date {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  .next-day {
    font-size: 40px;
    font-weight: 800;
    line-height: 1;
    color: var(--hero-accent);
    font-variant-numeric: tabular-nums;
  }
  .next-month {
    font-size: 14px;
    font-weight: 700;
    color: var(--hero-text);
  }
  .next-weekday {
    font-size: 12.5px;
    color: var(--hero-muted);
  }
  .next-count {
    padding: 2px 12px;
    border-radius: 999px;
    background: var(--hero-chip-bg);
    border: 1px solid var(--hero-chip-border);
    color: var(--hero-accent);
    font-size: 12.5px;
    font-weight: 700;
  }
  .next-count.is-soon {
    background: var(--btn-accent);
    border-color: transparent;
    color: #fff;
  }

  .exam-tools {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 12px;
  }
  .exam-filters {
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
  .exam-search {
    position: relative;
    flex: 0 1 260px;
    min-width: 170px;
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

  .exam-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .exam-row {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 18px;
    transition:
      border-color 0.15s ease,
      transform 0.15s ease;
  }
  .exam-row.is-next {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }
  .exam-row.is-past {
    opacity: 0.62;
  }
  .exam-index {
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--bg-soft);
    color: var(--text-muted);
    font-size: 12.5px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .exam-date {
    flex: none;
    width: 82px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 8px 6px;
    border-radius: 13px;
    background: var(--bg-soft);
    line-height: 1.3;
    text-align: center;
  }
  .exam-date-text {
    gap: 4px;
    color: var(--text-muted);
    font-size: 12px;
    padding: 10px 8px;
  }
  .exam-day {
    font-size: 22px;
    font-weight: 800;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
  }
  .exam-month {
    font-size: 12px;
    font-weight: 700;
    color: var(--text);
  }
  .exam-weekday {
    font-size: 11px;
    color: var(--text-faint);
  }
  .exam-main {
    flex: 1;
    min-width: 0;
  }
  .exam-name {
    font-size: 15px;
    font-weight: 700;
    line-height: 1.55;
    overflow-wrap: anywhere;
  }
  .exam-sub {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 3px;
  }
  .exam-code {
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--bg-soft);
    color: var(--text-muted);
    font-size: 11.5px;
    font-weight: 600;
    direction: ltr;
  }
  .exam-side {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  @media (max-width: 820px) {
    .exam-row {
      flex-wrap: wrap;
    }
    .exam-side {
      width: 100%;
      justify-content: flex-start;
      padding-inline-start: 46px;
    }
    .next-card {
      flex-direction: column;
      align-items: flex-start;
    }
    .next-side {
      flex-direction: row;
      gap: 12px;
      padding: 10px 14px;
    }
  }
</style>
