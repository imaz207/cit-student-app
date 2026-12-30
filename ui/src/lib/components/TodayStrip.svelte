<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../stores/app.svelte';
  import { countdownAr, fmtNum, formatPortalDate } from '../format';
  import Icon from './Icon.svelte';

  const briefing = $derived(app.briefing);
  const lecture = $derived(briefing?.nextLecture ?? null);
  const exam = $derived(briefing?.nextExam ?? null);
  const absence = $derived(briefing?.absence ?? null);
  const hasItems = $derived(!!lecture || !!exam || !!absence);

  onMount(() => {
    const timer = window.setInterval(() => void app.refreshBriefing(), 60_000);
    return () => window.clearInterval(timer);
  });

  function lectureWhen(): string {
    if (!lecture) return '';
    if (lecture.state === 'ongoing') {
      return lecture.minutes <= 0 ? 'تنتهي الآن' : `تنتهي بعد ${lecture.minutes} دقيقة`;
    }
    if (lecture.minutes <= 0) return 'تبدأ الآن';
    if (lecture.minutes === 1) return 'تبدأ بعد دقيقة';
    if (lecture.minutes === 2) return 'تبدأ بعد دقيقتين';
    return lecture.minutes <= 10 ? `تبدأ بعد ${lecture.minutes} دقائق` : `تبدأ بعد ${lecture.minutes} دقيقة`;
  }
</script>

{#if briefing}
  <section class="today" aria-label="ملخص اليوم">
    <div class="today-head">
      <span class="today-badge"><Icon name="clock" size={15} /> {briefing.weekday}</span>
      <span class="today-kicker">ملخص اليوم</span>
    </div>

    {#if hasItems}
      <div class="today-items">
        {#if lecture}
          <button type="button" class="today-item" onclick={() => app.go('timetable')} title="عرض جدول المحاضرات">
            <span class={{ 'ti-icon': true, 'is-live': lecture.state === 'ongoing' }}>
              <Icon name="clock" size={18} />
            </span>
            <span class="ti-body">
              <span class="ti-label">
                {lecture.state === 'ongoing' ? 'محاضرة جارية' : 'المحاضرة القادمة'}
                {#if lecture.kind}<span class="ti-tag">{lecture.kind}</span>{/if}
              </span>
              <span class="ti-title">{lecture.course}</span>
              <span class="ti-sub">
                <span class="ltr">{lecture.startTime} – {lecture.endTime}</span>
                {#if lecture.location} · {lecture.location}{/if}
                · {lectureWhen()}
              </span>
            </span>
          </button>
        {/if}

        {#if exam}
          <button type="button" class="today-item" onclick={() => app.go('exams')} title="عرض جدول الامتحانات">
            <span class="ti-icon ti-exam"><Icon name="exam" size={18} /></span>
            <span class="ti-body">
              <span class="ti-label">أقرب امتحان</span>
              <span class="ti-title">{exam.courseName || exam.courseCode}</span>
              <span class="ti-sub">
                {formatPortalDate(exam.dateText)} · <b class="ti-when">{countdownAr(exam.daysLeft)}</b>
              </span>
            </span>
          </button>
        {/if}

        {#if absence}
          <button type="button" class="today-item" onclick={() => app.go('courses')} title="عرض المقررات والحضور">
            <span
              class={{
                'ti-icon': true,
                'ti-danger': absence.level === 'deprived',
                'ti-warn': absence.level === 'near',
              }}
            >
              <Icon name="alert" size={18} />
            </span>
            <span class="ti-body">
              <span class="ti-label">
                {absence.level === 'deprived' ? 'حرمان في مقرر' : 'قريب من حد الحرمان'}
              </span>
              <span class="ti-title">{absence.course}</span>
              <span class="ti-sub">
                نسبة الغياب <b class="num">{fmtNum(absence.percent)}%</b> · الحد {fmtNum(absence.threshold)}%
              </span>
            </span>
          </button>
        {/if}
      </div>
    {:else}
      <div class="today-empty">
        <Icon name="check" size={16} />
        <span>لا محاضرات أو امتحانات قادمة اليوم.</span>
      </div>
    {/if}
  </section>
{/if}

<style>
  .today {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 18px;
    border-radius: var(--radius);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
  }
  .today-head {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .today-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 12px;
    font-weight: 700;
    line-height: 1.7;
  }
  .today-kicker {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .today-items {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 8px;
  }
  .today-item {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid transparent;
    border-radius: 13px;
    background: var(--bg-soft);
    text-align: start;
    color: var(--text);
    transition:
      border-color 0.15s ease,
      background-color 0.15s ease;
    min-width: 0;
  }
  .today-item:hover {
    border-color: color-mix(in srgb, var(--accent) 40%, transparent);
    background: var(--bg-hover);
  }
  .ti-icon {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .ti-icon.is-live {
    background: var(--accent);
    color: #fff;
  }
  .ti-icon.ti-exam {
    background: var(--info-soft);
    color: var(--info);
  }
  .ti-icon.ti-danger {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .ti-icon.ti-warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .ti-body {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    line-height: 1.55;
  }
  .ti-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 700;
    color: var(--text-muted);
  }
  .ti-tag {
    padding: 0 6px;
    border-radius: 999px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text-muted);
    font-size: 10px;
    font-weight: 600;
  }
  .ti-title {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .ti-sub {
    font-size: 11.5px;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .ti-sub .num {
    color: var(--text);
  }
  .ti-when {
    color: var(--accent);
    font-weight: 700;
  }
  .today-empty {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 2px;
    font-size: 13px;
    color: var(--text-muted);
  }
  .today-empty :global(.icon) {
    color: var(--success);
  }
  @media (max-width: 899px) {
    .today {
      padding: 12px 14px;
      gap: 8px;
    }
    .today-items {
      grid-template-columns: 1fr;
      gap: 7px;
    }
    .today-item {
      padding: 10px;
    }
    .ti-title {
      font-size: 14px;
    }
    .ti-sub {
      font-size: 12px;
    }
  }
</style>
